use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::Utc;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::list::ListState;
use gpui_kit::*;
use gpui_kit::{FollowMode, ListAlignment, ListOffset, ListState as EntryList};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

use super::approval::Concern;
use super::ask::Approval;
use super::bridge;
use super::catalog::Agent;
use super::connection::{Connection, Fault, Incoming};
use super::attachment::Attachment;
use super::composing::Suggestions;
use super::message::Message;
use super::picker::ChoiceList;
use super::preview::FactKind;
use super::redact::mask;
use super::report;
use super::history::{PastThread, UNTITLED};
use super::login::Login;
use super::session::{self, Host, Identity, Opened, Running, Started};
use super::setup::Trouble;
use super::store::{self, AgentStore, Setup};
use super::process::AgentProcess;
use super::thread::{Entry, Thread};
use super::thread_index::ThreadIndex;
use super::title_edit::TitleEdit;
use super::account::Account;
use super::titles::Titles;
use super::hidden::HiddenThreads;
use super::wire::{ChoiceKind, Permission, Update};
use crate::env::Environments;
use crate::file_panel::FilePanel;
use crate::fs;
use crate::http::HttpClient;
use crate::playground::RequestPlayground;
use crate::settings::{AgentServer, AppSettings};
use crate::tab_manager::TabManager;
use crate::toast::{ToastRoot, ToastVariant};

const AGENT_FOLDER: &str = ".agent";
const TITLES_FILE: &str = "titles.json";
const HIDDEN_FILE: &str = "hidden.json";
const THREADS_FILE: &str = "threads.json";
const NO_THREADS: &str = "No threads yet";
const DRAWN_BEYOND_VIEW: Pixels = px(1024.);
const COPIED_FOR: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(120);

pub(super) enum Link {
    Idle,
    Starting,
    Ready(Running),
    Failed,
}

pub(super) enum Conversation {
    Absent,
    Creating,
    Loading(String),
    Open(String),
}

pub enum AgentPanelEvent {
    NeedsAnswer,
    ToggleZoom,
}

pub struct OpenPicker {
    pub option: String,
    pub list: Entity<ListState<ChoiceList>>,
}

pub struct AgentPanel {
    pub(super) agent: Agent,
    pub(super) store: Entity<AgentStore>,
    pub(super) setup: Setup,
    pub(super) was_added: bool,
    pub(super) trouble: Option<Trouble>,
    pub(super) logins: Vec<Login>,
    pub(super) account: Option<Account>,
    pub(super) logging_in: Option<Task<()>>,
    pub(super) keeps_threads: bool,
    pub(super) tab_manager: Entity<TabManager>,
    pub(super) file_panel: Entity<FilePanel>,
    environments: Entity<Environments>,
    pub(super) composer: Entity<TextareaState>,
    entry_list: EntryList,
    pub(super) link: Link,
    pub(super) conversation: Conversation,
    opening: Option<Task<()>>,
    left: HashSet<String>,
    index: ThreadIndex,
    threads_notice: SharedString,
    threads_revision: usize,
    watching_threads: bool,
    deleted: HashSet<String>,
    hidden: HiddenThreads,
    titles: Titles,
    title_edit: Option<TitleEdit>,
    pub(super) thread: Thread,
    queued: Vec<Message>,
    pub(super) unsent: Option<Message>,
    awaiting_reply: bool,
    composer_expanded: bool,
    raw_input_open: bool,
    approval_folded: bool,
    open_facts: HashSet<FactKind>,
    picker: Option<OpenPicker>,
    pub(super) suggestions: Option<Suggestions>,
    pub(super) browsing_workspace: bool,
    pub(super) attached: HashMap<SharedString, Attachment>,
    pub(super) attachment_count: usize,
    copied: Option<usize>,
    copied_timer: Option<Task<()>>,
    queue_collapsed: bool,
    zoomed: bool,
    approvals: VecDeque<Approval>,
    allowed: HashSet<Concern>,
    expanded: HashMap<usize, bool>,
    follow_next: bool,
    following: bool,
    target: Option<usize>,
    sending: Option<WeakEntity<RequestPlayground>>,
    turn: usize,
    turn_started: Option<Instant>,
    pub(super) tasks: Vec<Task<()>>,
    ticker: Option<Task<()>>,
    frame: usize,
}

impl EventEmitter<AgentPanelEvent> for AgentPanel {}

impl Focusable for AgentPanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.title_edit {
            Some(edit) => edit.input().focus_handle(cx),
            None => self.composer.focus_handle(cx),
        }
    }
}

impl AgentPanel {
    pub fn new(
        tab_manager: Entity<TabManager>,
        file_panel: Entity<FilePanel>,
        environments: Entity<Environments>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = AgentStore::global(cx);
        let id = store::remembered_agent(cx);
        let agent = store.read(cx).agent(&id, cx);
        let setup = store.read(cx).setup(&id, cx);
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 12)
                .submit_on_enter(true)
                .placeholder(invitation(&agent))
        });
        cx.observe_in(&store, window, |this, _, window, cx| {
            this.refresh_setup(window, cx);
        })
        .detach();
        cx.subscribe_in(&composer, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => this.submit(window, cx),
            InputEvent::Change => this.refresh_suggestions(cx),
            InputEvent::Blur => this.dismiss_suggestions(cx),
            _ => {}
        })
        .detach();
        cx.observe(&tab_manager, |this, tabs, cx| {
            let shown = tabs.read(cx).shown_request_id(cx);
            if this.target.is_some() && shown != this.target {
                this.stop_following(cx);
            }
        })
        .detach();
        Self {
            was_added: store::is_added(&id, cx),
            agent,
            store,
            setup,
            trouble: None,
            logins: Vec::new(),
            account: None,
            logging_in: None,
            keeps_threads: false,
            tab_manager,
            file_panel,
            environments,
            composer,
            entry_list: following(EntryList::new(1, ListAlignment::Top, DRAWN_BEYOND_VIEW)),
            link: Link::Idle,
            conversation: Conversation::Absent,
            opening: None,
            left: HashSet::new(),
            index: ThreadIndex::load(shared_folder().join(THREADS_FILE), workspace_exists),
            threads_notice: "Loading threads…".into(),
            threads_revision: 0,
            watching_threads: false,
            deleted: HashSet::new(),
            hidden: HiddenThreads::load(shared_folder().join(HIDDEN_FILE)),
            titles: Titles::load(shared_folder().join(TITLES_FILE)),
            title_edit: None,
            thread: Thread::default(),
            queued: Vec::new(),
            unsent: None,
            awaiting_reply: false,
            composer_expanded: false,
            raw_input_open: false,
            approval_folded: false,
            open_facts: HashSet::new(),
            picker: None,
            suggestions: None,
            browsing_workspace: false,
            attached: HashMap::new(),
            attachment_count: 0,
            copied: None,
            copied_timer: None,
            queue_collapsed: false,
            zoomed: false,
            approvals: VecDeque::new(),
            allowed: HashSet::new(),
            expanded: HashMap::new(),
            follow_next: true,
            following: false,
            target: None,
            sending: None,
            turn: 0,
            turn_started: None,
            tasks: Vec::new(),
            ticker: None,
            frame: 0,
        }
    }

    pub fn agent(&self) -> &Agent {
        &self.agent
    }

    pub fn tab_manager(&self) -> &Entity<TabManager> {
        &self.tab_manager
    }

    pub fn file_panel(&self) -> &Entity<FilePanel> {
        &self.file_panel
    }

    pub fn environments(&self) -> &Entity<Environments> {
        &self.environments
    }

    pub fn composer(&self) -> &Entity<TextareaState> {
        &self.composer
    }

    pub fn entry_list(&self) -> &EntryList {
        let listed = self.entry_list.item_count();
        let count = self.thread.entries.len() + 1;
        match self.thread.take_changed() {
            Some(from) => {
                let from = from.min(listed - 1);
                self.entry_list.splice(from..listed, count - from);
            }
            None => self.entry_list.remeasure_items(count - 1..count),
        }
        &self.entry_list
    }

    fn follow_end(&self) {
        self.entry_list.set_follow_mode(FollowMode::Tail);
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    pub fn queued(&self) -> &[Message] {
        &self.queued
    }

    pub fn frame(&self) -> usize {
        self.frame
    }

    pub fn picker(&self) -> Option<&OpenPicker> {
        self.picker.as_ref()
    }

    pub fn is_composer_expanded(&self) -> bool {
        self.composer_expanded
    }

    pub fn toggle_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer_expanded = !self.composer_expanded;
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn is_zoomed(&self) -> bool {
        self.zoomed
    }

    pub fn toggle_zoom(&mut self, cx: &mut Context<Self>) {
        self.zoomed = !self.zoomed;
        cx.emit(AgentPanelEvent::ToggleZoom);
        cx.notify();
    }

    pub fn is_raw_input_open(&self) -> bool {
        self.raw_input_open
    }

    pub fn toggle_raw_input(&mut self, cx: &mut Context<Self>) {
        self.raw_input_open = !self.raw_input_open;
        cx.notify();
    }

    pub fn is_approval_folded(&self) -> bool {
        self.approval_folded
    }

    pub fn toggle_approval(&mut self, cx: &mut Context<Self>) {
        self.approval_folded = !self.approval_folded;
        cx.notify();
    }

    pub fn is_fact_open(&self, kind: FactKind) -> bool {
        self.open_facts.contains(&kind)
    }

    pub fn toggle_fact(&mut self, kind: FactKind, cx: &mut Context<Self>) {
        if !self.open_facts.remove(&kind) {
            self.open_facts.insert(kind);
        }
        cx.notify();
    }

    pub fn is_queue_collapsed(&self) -> bool {
        self.queue_collapsed
    }

    pub fn toggle_queue(&mut self, cx: &mut Context<Self>) {
        self.queue_collapsed = !self.queue_collapsed;
        cx.notify();
    }

    pub fn was_copied(&self, entry: usize) -> bool {
        self.copied == Some(entry)
    }

    pub fn copy_reply(&mut self, entry: usize, cx: &mut Context<Self>) {
        let reply = self.thread.reply_text(entry);
        cx.write_to_clipboard(ClipboardItem::new_string(reply));
        self.copied = Some(entry);
        self.copied_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn scroll_to_entry(&mut self, entry: usize, cx: &mut Context<Self>) {
        self.entry_list.scroll_to(ListOffset {
            item_ix: entry,
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    pub fn scroll_to_top(&mut self, cx: &mut Context<Self>) {
        self.entry_list.scroll_to(ListOffset::default());
        cx.notify();
    }

    pub fn open_picker(&mut self, option: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(option) = self.thread.config.iter().find(|known| known.id == option) else {
            return;
        };
        let choices = ChoiceList::new(cx.weak_entity(), option, cx);
        let selected = choices.selected();
        let id = option.id.clone();
        let list = cx.new(|cx| {
            let mut list = ListState::new(choices, window, cx).searchable(true);
            list.set_selected_index(selected, window, cx);
            list
        });
        let opened = list.clone();
        window.on_next_frame(move |window, cx| {
            opened.update(cx, |list, cx| list.focus(window, cx));
        });
        self.picker = Some(OpenPicker { option: id, list });
        cx.notify();
    }

    pub fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.take().is_some() {
            self.focus_composer(window, cx);
            cx.notify();
        }
    }

    pub fn focus_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    pub fn approval(&self) -> Option<&Approval> {
        self.approvals.front()
    }

    pub fn allowed(&self) -> &HashSet<Concern> {
        &self.allowed
    }

    pub fn allow(&mut self, concerns: Vec<Concern>) {
        self.allowed.extend(concerns);
    }

    pub fn target(&self) -> Option<usize> {
        self.target
    }

    pub fn is_working(&self) -> bool {
        self.thread.working
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.conversation, Conversation::Loading(_))
    }

    pub fn current_thread(&self) -> Option<&str> {
        match &self.conversation {
            Conversation::Open(id) | Conversation::Loading(id) => Some(id),
            _ => None,
        }
    }

    pub fn title(&self) -> Option<String> {
        self.current_thread()
            .and_then(|id| self.titles.of(id))
            .map(str::to_string)
            .or_else(|| self.thread.title.clone())
    }

    pub fn title_edit(&self) -> Option<&TitleEdit> {
        self.title_edit.as_ref()
    }

    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Some(title)) = (self.current_thread().map(str::to_string), self.title())
        else {
            return;
        };
        self.title_edit = Some(TitleEdit::begin(id, title, Self::finish_title, window, cx));
        cx.notify();
    }

    pub fn finish_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.title_edit.take() else {
            return;
        };
        if edit.has_focus(window, cx) {
            self.focus_composer(window, cx);
        }
        if let Some(title) = edit.title(cx) {
            self.rename_thread(edit.thread(), &title, cx);
        }
        cx.notify();
    }

    pub fn abandon_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title_edit = None;
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn rename_thread(&mut self, id: &str, title: &str, cx: &mut Context<Self>) {
        if let Err(err) = self.titles.give(id, title) {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not save the title".into(),
                err.to_string().into(),
            );
        }
        let _ = self.index.rename(id, title);
        self.notify_threads(self.threads_notice.clone(), cx);
    }

    pub fn delete_thread(&mut self, thread: PastThread, cx: &mut Context<Self>) {
        let launch = store::deleting_launch(&thread.agent, cx);
        let id = thread.id.clone();
        if self.current_thread() == Some(id.as_str()) {
            self.set_aside_thread(cx);
        }
        self.deleted.insert(id.clone());
        let _ = self.index.remove(&id);
        self.notify_threads(NO_THREADS, cx);
        let Some(launch) = launch else {
            self.hide_thread(&id, cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            let runtime = HttpClient::runtime().handle();
            let deleted = AgentProcess::delete_thread(runtime, launch, id.clone()).await;
            let _ = this.update(cx, |this, cx| match deleted {
                Ok(()) => {
                    let _ = this.titles.forget(&id);
                }
                Err(reason) => {
                    this.deleted.remove(&id);
                    let _ = this.index.touch(thread, true);
                    this.notify_threads(NO_THREADS, cx);
                    ToastRoot::show_detail(
                        cx,
                        ToastVariant::Error,
                        "Could not delete the thread".into(),
                        reason.into(),
                    );
                }
            });
        })
        .detach();
    }

    fn hide_thread(&mut self, id: &str, cx: &mut Context<Self>) {
        let _ = self.titles.forget(id);
        if let Err(err) = self.hidden.hide(id) {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not remember the removed thread".into(),
                err.to_string().into(),
            );
        }
    }

    pub fn past_threads(&self) -> &[PastThread] {
        self.index.threads()
    }

    pub fn threads_notice(&self) -> SharedString {
        self.threads_notice.clone()
    }

    pub fn threads_revision(&self) -> usize {
        self.threads_revision
    }

    pub fn is_winding_down(&self) -> bool {
        self.awaiting_reply && (self.unsent.is_some() || !self.is_working())
    }

    pub fn elapsed(&self) -> Duration {
        self.turn_started
            .map(|started| started.elapsed())
            .unwrap_or_default()
    }

    pub fn is_following(&self) -> bool {
        self.following
    }

    pub fn will_follow(&self) -> bool {
        if self.is_working() {
            self.following
        } else {
            self.follow_next
        }
    }

    pub fn is_expanded(&self, entry: usize) -> bool {
        let streaming = self.is_working()
            && entry + 1 == self.thread.entries.len()
            && matches!(self.thread.entries.get(entry), Some(Entry::Thought(_)));
        self.expanded.get(&entry).copied().unwrap_or(streaming)
    }

    pub fn toggle_expanded(&mut self, entry: usize, cx: &mut Context<Self>) {
        self.entry_list.pause_following_tail();
        self.expanded.insert(entry, !self.is_expanded(entry));
        self.entry_list.remeasure_items(entry..entry + 1);
        cx.notify();
    }

    pub fn toggle_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let follow = !self.will_follow();
        self.follow_next = follow;
        if self.is_working() {
            self.following = follow;
            if let Some(target) = self.target {
                self.aim(target, window, cx);
            }
        }
        cx.notify();
    }

    pub fn stop_following(&mut self, cx: &mut Context<Self>) {
        if self.following {
            self.following = false;
            cx.notify();
        }
    }

    pub fn aim(&mut self, target: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.target = Some(target);
        if self.following && self.tab_manager.read(cx).active_request_id(cx) != Some(target) {
            self.tab_manager.update(cx, |tabs, cx| {
                tabs.reveal_request(target, window, cx);
            });
        }
    }

    pub fn ask(&mut self, approval: Approval, cx: &mut Context<Self>) {
        self.follow_end();
        self.approvals.push_back(approval);
        cx.emit(AgentPanelEvent::NeedsAnswer);
        cx.notify();
    }

    pub fn answer(&mut self, choice: String, cx: &mut Context<Self>) {
        if let Some(approval) = self.approvals.pop_front() {
            approval.answer(choice);
        }
        self.raw_input_open = false;
        self.follow_end();
        cx.notify();
    }

    pub fn decide(&mut self, kind: ChoiceKind, cx: &mut Context<Self>) {
        let choice = self
            .approval()
            .and_then(|approval| approval.choice_of(kind))
            .map(|choice| choice.id.clone());
        if let Some(choice) = choice {
            self.answer(choice, cx);
        }
    }

    pub fn send(
        &mut self,
        playground: &Entity<RequestPlayground>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<()> {
        self.sending = Some(playground.downgrade());
        playground.update(cx, |playground, cx| playground.send_and_settle(window, cx))
    }

    pub fn sent(&mut self) {
        self.sending = None;
    }

    pub fn new_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_unused = matches!(self.conversation, Conversation::Open(_))
            && matches!(self.link, Link::Ready(_))
            && self.thread.is_empty();
        if !is_unused {
            self.set_aside_thread(cx);
            self.conversation = Conversation::Creating;
            self.advance(window, cx);
        }
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn leave_workspace(&mut self, cx: &mut Context<Self>) {
        self.set_aside_thread(cx);
        self.disconnect();
        cx.notify();
    }

    pub(super) fn disconnect(&mut self) {
        self.link = Link::Idle;
        self.tasks.clear();
        self.awaiting_reply = false;
    }

    fn set_aside_thread(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        self.trouble = None;
        self.logging_in = None;
        self.clear_marks(cx);
        self.opening = None;
        if let Conversation::Open(id) | Conversation::Loading(id) =
            std::mem::replace(&mut self.conversation, Conversation::Absent)
        {
            self.left.insert(id);
        }
        self.thread = Thread::default();
        self.title_edit = None;
        self.queued.clear();
        self.allowed.clear();
        self.expanded.clear();
        self.copied = None;
        self.target = None;
        self.follow_end();
    }

    pub fn watch_threads(&mut self, watch: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.watching_threads = watch;
        let can_start = self.setup == Setup::Ready && self.trouble.is_none();
        if watch && can_start && matches!(self.link, Link::Idle | Link::Failed) {
            self.start(window, cx);
        }
        if watch && !can_start {
            self.notify_threads(NO_THREADS, cx);
        }
        self.refresh_threads(cx);
    }

    fn refresh_threads(&mut self, cx: &mut Context<Self>) {
        let (Link::Ready(running), true) = (&self.link, self.watching_threads) else {
            return;
        };
        if !self.keeps_threads {
            self.notify_threads(NO_THREADS, cx);
            return;
        }
        let agent = self.agent.id.clone();
        let found = running.host.clone().past_threads(shared_folder());
        self.tasks.push(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(mut threads) => {
                        threads.retain(|thread| {
                            thread.workspace.as_deref().is_none_or(workspace_exists)
                                && !this.deleted.contains(&thread.id)
                                && !this.hidden.contains(&thread.id)
                        });
                        this.settle_titles(&mut threads);
                        let open = this.current_thread().map(str::to_string);
                        let _ = this.index.absorb(&agent, threads, open.as_deref());
                        this.notify_threads(NO_THREADS, cx);
                    }
                    Err(fault) => this.notify_threads(fault.reason().to_string(), cx),
                }
            });
        }));
    }

    fn settle_titles(&mut self, threads: &mut [PastThread]) {
        let current = self.current_thread().map(str::to_string);
        for thread in threads {
            let is_current = current.as_ref() == Some(&thread.id);
            if let Some(title) = self.titles.of(&thread.id) {
                thread.title = title.to_string();
            } else if is_current && thread.title == UNTITLED {
                thread.title = self.title().unwrap_or_else(|| UNTITLED.into());
            } else if let Some(title) = self.index.title_of(&thread.id).filter(|_| thread.title == UNTITLED) {
                thread.title = title.to_string();
            } else if is_current {
                self.thread.title = Some(thread.title.clone());
            }
        }
    }

    fn notify_threads(&mut self, notice: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.threads_notice = notice.into();
        self.threads_revision += 1;
        cx.notify();
    }

    fn list_current_thread(&mut self, cx: &mut Context<Self>) {
        let (Some(id), Some(title)) =
            (self.current_thread().map(str::to_string), self.title())
        else {
            return;
        };
        let thread = PastThread {
            id,
            agent: self.agent.id.to_string(),
            title,
            workspace: fs::workspace::read().map(|(name, _)| name),
            updated: Some(Utc::now()),
        };
        let _ = self.index.touch(thread, self.keeps_threads);
        self.notify_threads(self.threads_notice.clone(), cx);
    }

    pub fn reopen(&mut self, past: PastThread, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_thread() != Some(past.id.as_str()) {
            if self.agent.id.as_ref() != past.agent {
                self.switch_agent(&past.agent, window, cx);
            }
            self.set_aside_thread(cx);
            self.left.remove(&past.id);
            self.thread = Thread::named(past.title);
            self.conversation = Conversation::Loading(past.id);
            self.advance(window, cx);
        }
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_loading() {
            return;
        }
        let message = self.take_draft(window, cx);
        if message.is_empty() {
            if !self.queued.is_empty() {
                self.send_queued_now(0, window, cx);
            }
            return;
        }
        self.composer_expanded = false;
        if self.is_working() {
            self.queued.push(message);
            cx.notify();
        } else {
            self.begin(message, window, cx);
        }
    }

    pub fn send_queued_now(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.queued.len() {
            let message = self.queued.remove(ix);
            self.stop(cx);
            self.begin(message, window, cx);
        }
    }

    pub fn edit_queued(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.queued.len() {
            let queued = self.queued.remove(ix);
            self.give_back(queued, window, cx);
            self.focus_composer(window, cx);
        }
    }

    pub fn remove_queued(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.queued.len() {
            self.queued.remove(ix);
            cx.notify();
        }
    }

    pub fn clear_queued(&mut self, cx: &mut Context<Self>) {
        self.queued.clear();
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.approvals.clear();
        if let Some(sending) = self.sending.take().and_then(|sending| sending.upgrade()) {
            sending.update(cx, |playground, cx| {
                playground.cancel_pending();
                cx.notify();
            });
        }
        if self.is_working() {
            let was_sent = self.unsent.take().is_none();
            if let (Some((host, session)), true) = (self.open_session(), was_sent) {
                host.cancel(session);
            }
            self.finish_turn(Ok(()), cx);
        }
        cx.notify();
    }

    fn open_session(&self) -> Option<(&Host, &str)> {
        match (&self.link, &self.conversation) {
            (Link::Ready(running), Conversation::Open(id)) => Some((&running.host, id)),
            _ => None,
        }
    }

    pub fn choose(&mut self, option: String, value: String, cx: &mut Context<Self>) {
        let Some((host, session)) = self.open_session() else {
            return;
        };
        let session = session.to_string();
        let chosen = session::choose(host.connection.clone(), session.clone(), option, value);
        self.tasks.push(cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update(cx, |this, cx| {
                if !this.shows(&session) {
                    return;
                }
                match chosen {
                    Ok(config) => {
                        this.thread.apply(Update::Config(config));
                        this.remember_options(cx);
                    }
                    Err(fault) => this.thread.note_failure(fault.reason().to_string()),
                }
                cx.notify();
            });
        }));
    }

    fn shows(&self, session: &str) -> bool {
        match &self.conversation {
            Conversation::Open(id) | Conversation::Loading(id) => id == session,
            Conversation::Creating => !self.left.contains(session),
            Conversation::Absent => false,
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(launch) = store::locate(&self.agent.id, cx) else {
            self.wait_for_setup(window, cx);
            return;
        };
        self.link = Link::Starting;
        self.awaiting_reply = false;
        self.tasks.clear();
        let agent = Identity {
            id: self.agent.id.to_string(),
            name: self.agent.name.to_string(),
        };
        let folder = agent_folder();
        self.tasks.push(cx.spawn_in(window, async move |this, cx| {
            let runtime = HttpClient::runtime().handle();
            let started = Running::start(runtime, agent, &launch, &folder).await;
            let _ = this.update_in(cx, |this, window, cx| {
                match started {
                    Ok(started) => this.connected(started, window, cx),
                    Err(fault) => {
                        this.link = Link::Failed;
                        this.could_not_open(fault, window, cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    fn connected(&mut self, started: Started, window: &mut Window, cx: &mut Context<Self>) {
        let Started {
            running,
            incoming,
            invocations,
        } = started;
        let connection = running.host.connection.clone();
        self.logins = store::logins(&self.agent.id, &running.logins, cx);
        self.keeps_threads = running.host.keeps_threads;
        self.link = Link::Ready(running);
        self.tasks.push(cx.spawn_in(window, async move |this, cx| {
            listen(this, connection, incoming, cx).await;
        }));
        self.tasks.push(cx.spawn_in(window, async move |this, cx| {
            bridge::serve(this, invocations, cx).await;
        }));
        self.refresh_threads(cx);
        self.refresh_account(cx);
        self.advance(window, cx);
    }

    pub(super) fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host = match &self.link {
            Link::Ready(running) => running.host.clone(),
            Link::Starting => return,
            Link::Idle | Link::Failed => {
                self.start(window, cx);
                return;
            }
        };
        match &self.conversation {
            Conversation::Creating => {
                let defaults = AppSettings::global(cx)
                    .agent_servers
                    .get(self.agent.id.as_ref())
                    .map(AgentServer::default_options)
                    .cloned()
                    .unwrap_or_default();
                self.open_with(host.create(defaults), window, cx);
            }
            Conversation::Loading(id) => self.open_with(host.load(id.clone()), window, cx),
            Conversation::Absent | Conversation::Open(_) => {}
        }
    }

    fn open_with(
        &mut self,
        opening: impl Future<Output = Result<Opened, Fault>> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let opened = opening.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match opened {
                    Ok(opened) => this.opened(opened, window, cx),
                    Err(fault) => this.could_not_open(fault, window, cx),
                }
                cx.notify();
            });
        }));
    }

    fn opened(&mut self, opened: Opened, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_loading() {
            self.thread.end_turn();
        } else {
            self.thread.introduced = false;
        }
        self.thread.config = opened.config;
        self.conversation = Conversation::Open(opened.session);
        self.dispatch(window, cx);
    }

    fn could_not_open(&mut self, fault: Fault, window: &mut Window, cx: &mut Context<Self>) {
        self.notify_threads(fault.reason().to_string(), cx);
        let reload = match std::mem::replace(&mut self.conversation, Conversation::Absent) {
            Conversation::Absent => return,
            Conversation::Loading(id) => {
                self.thread = self.thread.title.take().map(Thread::named).unwrap_or_default();
                Some(id)
            }
            Conversation::Creating | Conversation::Open(_) => None,
        };
        if matches!(fault, Fault::Other(_)) && reload.is_none() {
            self.link = Link::Failed;
        }
        self.trouble = Some(Trouble::new(fault, reload));
        self.take_back_unsent(window, cx);
    }

    pub(super) fn take_back_unsent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(unsent) = self.unsent.take() {
            self.thread.take_back_prompt();
            self.finish_turn(Ok(()), cx);
            self.give_back(unsent, window, cx);
        }
    }

    fn begin(&mut self, message: Message, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_marks(cx);
        self.trouble = None;
        self.thread.begin_turn(message.clone());
        self.unsent = Some(message);
        self.turn += 1;
        self.turn_started = Some(Instant::now());
        self.following = self.follow_next;
        self.target = None;
        self.follow_end();
        self.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let ticked = this.update(cx, |this, cx| {
                    this.frame = this.frame.wrapping_add(1);
                    cx.notify();
                });
                if ticked.is_err() {
                    return;
                }
            }
        }));
        if matches!(self.conversation, Conversation::Absent) {
            self.conversation = Conversation::Creating;
            self.advance(window, cx);
        }
        self.dispatch(window, cx);
        cx.notify();
    }

    fn dispatch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((host, session)) = self.open_session() else {
            return;
        };
        if self.awaiting_reply {
            return;
        }
        let (connection, session) = (host.connection.clone(), session.to_string());
        let Some(message) = self.unsent.take() else {
            return;
        };
        let introduce = !self.thread.introduced && !message.text.starts_with('/');
        self.thread.introduced |= introduce;
        self.awaiting_reply = true;
        self.list_current_thread(cx);
        let masks = report::variable_masks(&crate::fs::variables::current());
        let blocks =
            cx.background_spawn(async move { message.blocks(|text| mask(text, &masks)) });
        let turn = self.turn;
        self.tasks.push(cx.spawn_in(window, async move |this, cx| {
            let blocks = blocks.await;
            let readable = blocks.is_ok();
            let wanted = this
                .update(cx, |this, _| this.turn == turn && this.is_working())
                .unwrap_or(false);
            let reply = match blocks {
                Ok(blocks) if wanted => {
                    session::prompt(connection, session.clone(), blocks, introduce).await
                }
                Ok(_) => Ok(()),
                Err(reason) => Err(Fault::Other(reason)),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.awaiting_reply = false;
                if introduce && !(readable && wanted) && this.shows(&session) {
                    this.thread.introduced = false;
                }
                if this.turn == turn && this.is_working() {
                    this.finish_turn(reply, cx);
                    if !this.queued.is_empty() {
                        let next = this.queued.remove(0);
                        this.begin(next, window, cx);
                    }
                } else {
                    this.dispatch(window, cx);
                }
            });
        }));
    }

    fn finish_turn(&mut self, reply: Result<(), Fault>, cx: &mut Context<Self>) {
        match reply {
            Ok(()) => self.thread.end_turn(),
            Err(fault) => {
                self.thread.fail(fault.reason().to_string());
                if matches!(fault, Fault::LoggedOut(_)) {
                    self.trouble = Some(Trouble::new(fault, None));
                }
            }
        }
        self.approvals.clear();
        self.raw_input_open = false;
        self.following = false;
        self.sending = None;
        self.ticker = None;
        self.refresh_threads(cx);
        cx.notify();
    }

    fn clear_marks(&mut self, cx: &mut Context<Self>) {
        for (_, playground) in self.tab_manager.read(cx).open_requests() {
            playground.update(cx, |playground, cx| {
                playground.agent_mark_mut().clear();
                cx.notify();
            });
        }
    }

    fn receive(
        &mut self,
        incoming: Incoming,
        connection: &Connection,
        cx: &mut Context<Self>,
    ) {
        match incoming {
            Incoming::Update { session, update } if self.shows(&session) => {
                if self.is_loading() {
                    let is_prompt = matches!(update, Update::Prompt { .. });
                    self.thread.replay(update);
                    if is_prompt {
                        let known = self.saved_attachments(cx);
                        self.thread.recognise_mentions(&known);
                    }
                } else if !(self.is_winding_down() && update.is_content()) {
                    self.thread.apply(update);
                }
            }
            Incoming::Update { .. } => return,
            Incoming::Permission {
                session,
                id,
                request,
            } => {
                let is_shown = self.shows(&session);
                let allow_once = request
                    .choices
                    .iter()
                    .find(|choice| choice.kind == ChoiceKind::AllowOnce)
                    .filter(|_| self.thread.asks_for_own_tool(&request));
                if let (Some(choice), true) = (allow_once, is_shown) {
                    let outcome = json!({"outcome": "selected", "optionId": choice.id});
                    connection.respond(id, json!({"outcome": outcome}));
                } else if is_shown {
                    self.ask_for_agent(id, request, connection.clone(), cx);
                } else {
                    connection.respond(id, json!({"outcome": {"outcome": "cancelled"}}));
                }
            }
            Incoming::Account(account) => self.account = account,
            Incoming::Closed => {
                self.link = Link::Failed;
                self.awaiting_reply = false;
                let was_open = matches!(self.conversation, Conversation::Open(_));
                if was_open {
                    self.conversation = Conversation::Absent;
                    let name = &self.agent.name;
                    let reason = format!("{name} stopped. Send a message to start it again.");
                    self.finish_turn(Err(reason.into()), cx);
                }
            }
        }
        cx.notify();
    }

    fn ask_for_agent(
        &mut self,
        id: Value,
        request: Permission,
        connection: Connection,
        cx: &mut Context<Self>,
    ) {
        let (approval, answer) = Approval::for_agent(request);
        self.ask(approval, cx);
        self.tasks.push(cx.spawn(async move |_, _| {
            let outcome = match answer.await {
                Ok(choice) => json!({"outcome": "selected", "optionId": choice}),
                Err(_) => json!({"outcome": "cancelled"}),
            };
            connection.respond(id, json!({"outcome": outcome}));
        }));
    }
}

pub(super) fn invitation(agent: &Agent) -> String {
    format!(
        "Message {} — @ to include context,\n/ for commands",
        agent.name
    )
}

fn agent_folder() -> PathBuf {
    match fs::workspace::read() {
        Some((workspace, _)) => shared_folder().join(workspace),
        None => shared_folder(),
    }
}

fn shared_folder() -> PathBuf {
    fs::workspace::config_dir().join(AGENT_FOLDER)
}

fn workspace_exists(workspace: &str) -> bool {
    fs::workspace::config_dir().join(workspace).is_dir()
}

async fn listen(
    panel: WeakEntity<AgentPanel>,
    connection: Connection,
    mut incoming: mpsc::UnboundedReceiver<Incoming>,
    cx: &mut AsyncWindowContext,
) {
    while let Some(message) = incoming.recv().await {
        let received = panel.update_in(cx, |panel, _, cx| {
            panel.receive(message, &connection, cx);
        });
        if received.is_err() {
            return;
        }
    }
}

fn following(list: EntryList) -> EntryList {
    list.set_follow_mode(FollowMode::Tail);
    list
}
