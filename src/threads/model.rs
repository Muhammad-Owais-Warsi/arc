use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::list::ListState;
use gpui_kit::*;

use super::list::{Activity, Scope, ThreadList};
use crate::agent::{AgentPanel, AgentStore, PastThread, TitleEdit, can_delete};

pub const NO_WORKSPACE: &str = "No workspace";

pub enum ThreadsEvent {
    OpenThread(PastThread),
    NewThread,
    ChooseWorkspace,
    Close,
}

pub struct ThreadsSidebar {
    agent: Entity<AgentPanel>,
    search: Entity<InputState>,
    list: Entity<ListState<ThreadList>>,
    scope: Scope,
    workspace: Option<String>,
    is_open: bool,
    shown_revision: Option<usize>,
    title_edit: Option<TitleEdit>,
}

impl EventEmitter<ThreadsEvent> for ThreadsSidebar {}

impl ThreadsSidebar {
    pub fn new(agent: Entity<AgentPanel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(Scope::Workspace.placeholder())
        });
        let threads = ThreadList::new(cx.weak_entity(), AgentStore::global(cx));
        let list = cx.new(|cx| ListState::new(threads, window, cx));
        cx.subscribe_in(&search, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.arrange(window, cx);
            }
        })
        .detach();
        cx.observe_in(&agent, window, |this, _, window, cx| this.sync(window, cx))
            .detach();
        Self {
            agent,
            search,
            list,
            scope: Scope::Workspace,
            workspace: None,
            is_open: false,
            shown_revision: None,
            title_edit: None,
        }
    }

    pub fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    pub fn list(&self) -> &Entity<ListState<ThreadList>> {
        &self.list
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn workspace(&self) -> Option<&str> {
        self.workspace.as_deref()
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = open;
        self.agent
            .update(cx, |agent, cx| agent.watch_threads(open, window, cx));
        if open {
            self.arrange(window, cx);
            self.search
                .update(cx, |search, cx| search.focus(window, cx));
        }
        cx.notify();
    }

    pub fn enter_workspace(
        &mut self,
        workspace: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace = Some(workspace);
        self.arrange(window, cx);
    }

    pub fn toggle_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = match self.scope {
            Scope::Workspace => Scope::Everywhere,
            Scope::Everywhere => Scope::Workspace,
        };
        self.clear_search(window, cx);
        let placeholder = self.scope.placeholder();
        self.search.update(cx, |search, cx| {
            search.set_placeholder(placeholder, window, cx);
            search.focus(window, cx);
        });
    }

    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search.read(cx).value().is_empty() {
            self.clear_search(window, cx);
        } else if self.scope == Scope::Everywhere {
            self.toggle_scope(window, cx);
        }
    }

    pub fn step(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            list.delegate_mut().ignore_mouse();
            if let Some(next) = list.delegate().neighbour(step) {
                list.set_selected_index(Some(next), window, cx);
                list.scroll_to_item(next, ScrollStrategy::Nearest, window, cx);
            }
        });
    }

    pub fn open_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.list.read(cx).delegate().chosen().cloned();
        if let Some(thread) = chosen {
            self.list
                .update(cx, |list, cx| list.set_selected_index(None, window, cx));
            cx.emit(ThreadsEvent::OpenThread(thread));
        }
    }

    pub fn is_editing_title(&self) -> bool {
        self.title_edit.is_some()
    }

    pub fn edit_title(&mut self, thread: &PastThread, window: &mut Window, cx: &mut Context<Self>) {
        let edit = TitleEdit::begin(
            thread.id.clone(),
            thread.title.clone(),
            Self::finish_title,
            window,
            cx,
        );
        let renaming = Some((thread.id.clone(), edit.input().clone()));
        self.title_edit = Some(edit);
        self.show_renaming(renaming, cx);
    }

    pub fn finish_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.title_edit.take() else {
            return;
        };
        if edit.has_focus(window, cx) {
            self.search
                .update(cx, |search, cx| search.focus(window, cx));
        }
        self.show_renaming(None, cx);
        if let Some(title) = edit.title(cx) {
            self.agent
                .update(cx, |agent, cx| agent.rename_thread(edit.thread(), &title, cx));
        }
    }

    pub fn abandon_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title_edit = None;
        self.show_renaming(None, cx);
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    fn show_renaming(
        &mut self,
        renaming: Option<(String, Entity<InputState>)>,
        cx: &mut Context<Self>,
    ) {
        self.list.update(cx, |list, cx| {
            list.delegate_mut().set_renaming(renaming);
            cx.notify();
        });
    }

    pub fn delete_pointed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_typing = self.is_editing_title() || !self.search.read(cx).value().is_empty();
        let pointed = self.list.read(cx).delegate().pointed().cloned();
        match pointed {
            Some(thread) if !is_typing => self.confirm_delete(thread, window, cx),
            _ => cx.propagate(),
        }
    }

    pub fn confirm_delete(
        &mut self,
        thread: PastThread,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let agent = self.agent.clone();
        let store = AgentStore::global(cx);
        let keeper = store.read(cx).agent(&thread.agent, cx).name;
        let title = &thread.title;
        let consequence = if can_delete(&thread.agent, cx) {
            format!("“{title}” will be permanently deleted from {keeper}. This can't be undone.")
        } else {
            format!("“{title}” will be removed from Arc for good. {keeper} keeps its own copy, because it has no way to delete one.")
        };
        crate::ui::confirm(
            window,
            cx,
            "Delete this thread?",
            consequence,
            "Delete Thread",
            move |_, cx| {
                agent.update(cx, |agent, cx| agent.delete_thread(thread.clone(), cx));
            },
        );
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.arrange(window, cx);
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open {
            return;
        }
        if self.shown_revision != Some(self.agent.read(cx).threads_revision()) {
            self.arrange(window, cx);
            return;
        }
        let activity = self.activity(cx);
        self.list.update(cx, |list, cx| {
            list.delegate_mut().set_activity(activity);
            cx.notify();
        });
    }

    fn activity(&self, cx: &App) -> Activity {
        let agent = self.agent.read(cx);
        Activity {
            current: agent.current_thread().map(str::to_string),
            working: agent.is_working(),
            frame: agent.frame(),
        }
    }

    fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let activity = self.activity(cx);
        let needle = self.search.read(cx).value().trim().to_lowercase();
        let agent = self.agent.read(cx);
        let in_scope: Vec<&PastThread> = agent
            .past_threads()
            .iter()
            .filter(|thread| {
                self.scope == Scope::Everywhere
                    || thread.workspace.as_deref() == self.workspace()
            })
            .collect();
        let notice = if in_scope.is_empty() {
            agent.threads_notice()
        } else {
            "No matches".into()
        };
        let threads: Vec<PastThread> = in_scope
            .into_iter()
            .filter(|thread| thread.title.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        self.shown_revision = Some(agent.threads_revision());
        let scope = self.scope;
        self.list.update(cx, |list, cx| {
            let chosen = list.delegate().chosen().map(|thread| thread.id.clone());
            list.delegate_mut().show(scope, threads, notice);
            list.delegate_mut().set_activity(activity);
            let kept = chosen.and_then(|id| list.delegate().position(&id));
            let selected = if needle.is_empty() {
                kept
            } else {
                list.set_selected_index(None, window, cx);
                list.delegate().neighbour(0)
            };
            list.set_selected_index(selected, window, cx);
            cx.notify();
        });
        cx.notify();
    }
}
