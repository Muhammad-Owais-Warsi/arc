use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::command::CommandState;
use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

use super::DiffTarget;
use crate::git::changes::{Changes, Commit, LocalBranch, CommitScope, Section, Sync, Tick, remote_url, tick_of};
use crate::git::hunks::Change;
use crate::git::repo::{Outcome, Repo, Snapshot};
use crate::git::tree::{folder_key, section_key, under};
use crate::toast::root::ToastRoot;
use crate::toast::view::ToastVariant;
use crate::git::askpass;
use crate::git::hosting::Hosting;
use crate::ui::{SecretQuestion, ask_secret, confirm, prepare_picker};

const RECHECK: Duration = Duration::from_secs(3);

type Work = Box<dyn FnOnce(&Repo) -> Outcome + Send>;
type After = Box<dyn FnOnce(&mut GitPanel, &mut Window, &mut Context<GitPanel>)>;

pub enum GitPanelEvent {
    Diff(DiffTarget),
}

pub enum Place {
    NoWorkspace,
    Loading,
    NotARepo,
    Repo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Changes,
    History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerSpot {
    Panel,
    TitleBar,
}

pub struct GitPanel {
    workspace: Option<PathBuf>,
    repo: Option<Repo>,
    changes: Changes,
    branches: Vec<LocalBranch>,
    history: Vec<Commit>,
    has_stash: bool,
    has_remote: bool,
    hosting: Option<Hosting>,
    merged: Vec<String>,
    loaded: bool,
    tab: Tab,
    collapsed: HashSet<String>,
    message: Entity<TextareaState>,
    branch_picker: Entity<CommandState>,
    branch_picker_at: Option<PickerSpot>,
    remote_picker: Entity<CommandState>,
    remote_picker_open: bool,
    amend: bool,
    commit_editor_hidden: bool,
    commit_editor_filled: bool,
    remote: Option<&'static str>,
    pending: usize,
    edits: usize,
    lock: Arc<Mutex<()>>,
    focus: FocusHandle,
    reading: Option<Task<()>>,
    _recheck: Task<()>,
    _on_focus: Subscription,
}

impl EventEmitter<GitPanelEvent> for GitPanel {}

impl GitPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .placeholder("Enter commit message")
        });
        cx.observe(&message, |_, _, cx| cx.notify()).detach();
        let branch_picker = cx.new(|cx| CommandState::new(window, cx));
        cx.observe(&branch_picker, |_, _, cx| cx.notify()).detach();
        let remote_picker = cx.new(|cx| CommandState::new(window, cx));
        cx.observe(&remote_picker, |_, _, cx| cx.notify()).detach();
        let recheck = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(RECHECK).await;
            let checked = this.update_in(cx, |this, window, cx| {
                if window.is_window_active() {
                    this.refresh(cx);
                }
            });
            if checked.is_err() {
                break;
            }
        });
        listen_for_sign_in(window, cx);
        let on_focus = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.refresh(cx);
            }
        });
        Self {
            workspace: None,
            repo: None,
            changes: Changes::default(),
            branches: Vec::new(),
            history: Vec::new(),
            has_stash: false,
            has_remote: false,
            hosting: None,
            merged: Vec::new(),
            loaded: false,
            tab: Tab::Changes,
            collapsed: HashSet::new(),
            message,
            branch_picker,
            branch_picker_at: None,
            remote_picker,
            remote_picker_open: false,
            amend: false,
            commit_editor_hidden: false,
            commit_editor_filled: false,
            remote: None,
            pending: 0,
            edits: 0,
            lock: Arc::new(Mutex::new(())),
            focus: cx.focus_handle(),
            reading: None,
            _recheck: recheck,
            _on_focus: on_focus,
        }
    }

    pub fn set_workspace(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.workspace = Some(path.to_path_buf());
        self.repo = None;
        self.changes = Changes::default();
        self.history.clear();
        self.collapsed.clear();
        self.loaded = false;
        self.reading = None;
        self.refresh(cx);
        cx.notify();
    }

    pub fn place(&self) -> Place {
        match (&self.workspace, &self.repo, self.loaded) {
            (None, _, _) => Place::NoWorkspace,
            (Some(_), _, false) => Place::Loading,
            (Some(_), None, true) => Place::NotARepo,
            (Some(_), Some(_), true) => Place::Repo,
        }
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    pub fn branches(&self) -> &[LocalBranch] {
        &self.branches
    }

    pub fn history(&self) -> &[Commit] {
        &self.history
    }

    pub fn has_stash(&self) -> bool {
        self.has_stash
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn collapsed(&self) -> &HashSet<String> {
        &self.collapsed
    }

    pub fn message(&self) -> &Entity<TextareaState> {
        &self.message
    }

    pub fn amend(&self) -> bool {
        self.amend
    }

    pub fn remote(&self) -> Option<&'static str> {
        self.remote
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    pub fn fold(&mut self, key: String, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        cx.notify();
    }

    pub fn fold_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.fold(section_key(section), cx);
    }

    pub fn fold_folder(&mut self, section: Section, path: &str, cx: &mut Context<Self>) {
        self.fold(folder_key(section, path), cx);
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.workspace.clone() else {
            return;
        };
        if self.reading.is_some() {
            return;
        }
        let edits = self.edits;
        let reading = cx.background_spawn(async move { Repo::open(&folder).and_then(|repo| repo.snapshot().ok()) });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let found = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                if this.pending > 0 {
                    return;
                }
                if this.edits != edits {
                    this.refresh(cx);
                    return;
                }
                this.loaded = true;
                this.apply(found, cx);
            });
        }));
    }

    fn apply(&mut self, found: Option<Snapshot>, cx: &mut Context<Self>) {
        match found {
            Some(snapshot) => {
                self.repo = Some(snapshot.repo);
                self.changes = snapshot.changes;
                self.branches = snapshot.branches;
                self.history = snapshot.history;
                self.has_stash = snapshot.has_stash;
                self.has_remote = snapshot.has_remote;
                self.hosting = snapshot.hosting;
                self.merged = snapshot.merged;
            }
            None => {
                self.repo = None;
                self.changes = Changes::default();
                self.branches.clear();
                self.history.clear();
                self.has_stash = false;
                self.has_remote = false;
                self.hosting = None;
                self.merged.clear();
            }
        }
        cx.notify();
    }

    pub fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let focus = self.changes.entries.get(index).map(|entry| entry.path.clone());
        if focus.is_some() {
            self.show_diff(focus, cx);
        }
    }

    pub fn open_whole_diff(&mut self, cx: &mut Context<Self>) {
        self.show_diff(None, cx);
    }

    fn show_diff(&mut self, focus: Option<String>, cx: &mut Context<Self>) {
        let Some(repo) = &self.repo else {
            return;
        };
        cx.emit(GitPanelEvent::Diff(DiffTarget {
            panel: cx.weak_entity(),
            repo: repo.clone(),
            focus,
        }));
    }

    pub fn generation(&self) -> usize {
        self.edits
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn stage_change(&mut self, change: Change, cx: &mut Context<Self>) {
        self.start("staging", None, Box::new(move |repo| repo.stage_change(&change)), None, cx);
    }

    pub fn unstage_change(&mut self, change: Change, cx: &mut Context<Self>) {
        self.start("unstaging", None, Box::new(move |repo| repo.unstage_change(&change)), None, cx);
    }

    pub fn restore_change(&mut self, change: Change, cx: &mut Context<Self>) {
        self.start("restoring", None, Box::new(move |repo| repo.restore_change(&change)), None, cx);
    }

    pub fn commit_editor_hidden(&self) -> bool {
        self.commit_editor_hidden
    }

    pub fn toggle_commit_editor(&mut self, cx: &mut Context<Self>) {
        self.commit_editor_hidden = !self.commit_editor_hidden;
        self.commit_editor_filled &= !self.commit_editor_hidden;
        cx.notify();
    }

    pub fn commit_editor_filled(&self) -> bool {
        self.commit_editor_filled
    }

    pub fn toggle_commit_editor_fill(&mut self, cx: &mut Context<Self>) {
        self.commit_editor_filled = !self.commit_editor_filled;
        self.commit_editor_hidden &= !self.commit_editor_filled;
        cx.notify();
    }

    pub fn toggle_file(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.changes.entries.get(index) else {
            return;
        };
        let paths = vec![entry.path.clone()];
        match entry.tick() {
            Tick::On => self.unstage(paths, cx),
            Tick::Off | Tick::Mixed => self.stage(paths, cx),
        }
    }

    pub fn group_tick(&self, section: Section, folder: Option<&str>) -> Tick {
        tick_of(under(&self.changes.entries, section, folder))
    }

    pub fn toggle_group(&mut self, section: Section, folder: Option<String>, cx: &mut Context<Self>) {
        let entries: Vec<_> = under(&self.changes.entries, section, folder.as_deref()).collect();
        let paths: Vec<String> = entries.iter().map(|entry| entry.path.clone()).collect();
        match tick_of(entries) {
            Tick::On => self.unstage(paths, cx),
            Tick::Off | Tick::Mixed => self.stage(paths, cx),
        }
    }

    pub fn toggle_all(&mut self, cx: &mut Context<Self>) {
        if self.changes.all_staged() {
            self.unstage_all(cx);
        } else {
            self.stage_all(cx);
        }
    }

    pub fn stage_all(&mut self, cx: &mut Context<Self>) {
        self.changes.entries.iter_mut().for_each(|entry| entry.stage());
        self.local("staging", Box::new(|repo| repo.stage_all()), cx);
    }

    pub fn unstage_all(&mut self, cx: &mut Context<Self>) {
        let unborn = self.changes.branch.unborn;
        self.changes.entries.iter_mut().for_each(|entry| entry.unstage());
        self.local("unstaging", Box::new(move |repo| repo.unstage_all(unborn)), cx);
    }

    fn stage(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.changes
            .entries
            .iter_mut()
            .filter(|entry| paths.contains(&entry.path))
            .for_each(|entry| entry.stage());
        self.local("staging", Box::new(move |repo| repo.stage(&paths)), cx);
    }

    fn unstage(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        let unborn = self.changes.branch.unborn;
        self.changes
            .entries
            .iter_mut()
            .filter(|entry| paths.contains(&entry.path))
            .for_each(|entry| entry.unstage());
        self.local("unstaging", Box::new(move |repo| repo.unstage(&paths, unborn)), cx);
    }

    pub fn stash(&mut self, with_new_files: bool, cx: &mut Context<Self>) {
        self.local("stashing", Box::new(move |repo| repo.stash(with_new_files)), cx);
    }

    pub fn stash_pop(&mut self, cx: &mut Context<Self>) {
        self.local("restoring the stash", Box::new(|repo| repo.stash_pop()), cx);
    }

    pub fn ask_discard_tracked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.weak_entity();
        confirm(
            window,
            cx,
            "Discard all tracked changes?",
            "Every change to tracked files goes back to the last commit. This can't be undone.",
            "Discard",
            move |_, cx| {
                let _ = panel.update(cx, |panel, cx| {
                    panel.local("discarding changes", Box::new(|repo| repo.discard_tracked()), cx)
                });
            },
        );
    }

    pub fn ask_trash_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.changes.in_section(Section::Untracked).map(|entry| entry.path.clone()).collect();
        let count = paths.len();
        let noun = if count == 1 { "file" } else { "files" };
        let panel = cx.weak_entity();
        confirm(
            window,
            cx,
            format!("Move {count} new {noun} to the Recycle Bin?"),
            "Files git doesn't track yet are moved to the Recycle Bin.",
            "Move to Recycle Bin",
            move |_, cx| {
                let paths = paths.clone();
                let _ = panel.update(cx, |panel, cx| {
                    panel.local("trashing new files", Box::new(move |repo| repo.trash(&paths)), cx)
                });
            },
        );
    }

    pub fn uncommit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.history.first().map(|commit| commit.subject.clone()).unwrap_or_default();
        self.local_then(
            "uncommitting",
            Box::new(|repo| repo.uncommit()),
            Box::new(move |this, window, cx| {
                if this.message.read(cx).value().trim().is_empty() {
                    this.message.update(cx, |message, cx| message.set_value(subject, window, cx));
                }
            }),
            window,
            cx,
        );
    }

    pub fn toggle_amend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.amend = !self.amend;
        let text = match (self.amend, &self.repo) {
            (true, Some(repo)) => repo.last_commit_message().unwrap_or_default(),
            _ => String::new(),
        };
        self.message.update(cx, |message, cx| message.set_value(text, window, cx));
        cx.notify();
    }

    pub fn can_commit(&self, cx: &App) -> bool {
        let written = !self.message.read(cx).value().trim().is_empty();
        written && (self.amend || self.changes.commit_scope().is_some())
    }

    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_commit(cx) {
            return;
        }
        let message = self.message.read(cx).value().to_string();
        let scope = self.changes.commit_scope();
        let amend = self.amend;
        self.local_then(
            "committing",
            Box::new(move |repo| repo.commit(&message, scope, amend)),
            Box::new(|this, window, cx| {
                this.amend = false;
                this.message.update(cx, |message, cx| message.set_value("", window, cx));
            }),
            window,
            cx,
        );
    }

    pub fn sync(&mut self, cx: &mut Context<Self>) {
        match self.changes.branch.sync() {
            Some(Sync::Fetch) => self.fetch(cx),
            Some(Sync::Pull(_)) => self.pull(cx),
            Some(Sync::Push(_)) => self.push(cx),
            Some(Sync::Publish) => {
                let Some(branch) = self.changes.branch.name.clone() else {
                    return;
                };
                self.run_remote("Publishing", Box::new(move |repo| repo.publish(&branch)), cx);
            }
            None => {}
        }
    }

    pub fn fetch(&mut self, cx: &mut Context<Self>) {
        self.run_remote("Fetching", Box::new(|repo| repo.fetch()), cx);
    }

    pub fn pull(&mut self, cx: &mut Context<Self>) {
        self.run_remote("Pulling", Box::new(|repo| repo.pull()), cx);
    }

    pub fn pull_rebase(&mut self, cx: &mut Context<Self>) {
        self.run_remote("Pulling", Box::new(|repo| repo.pull_rebase()), cx);
    }

    pub fn push(&mut self, cx: &mut Context<Self>) {
        self.run_remote("Pushing", Box::new(|repo| repo.push()), cx);
    }

    pub fn ask_force_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.weak_entity();
        confirm(
            window,
            cx,
            "Force push?",
            "Your branch replaces the remote one. Git refuses if someone else pushed since your last fetch.",
            "Force Push",
            move |_, cx| {
                let _ = panel.update(cx, |panel, cx| {
                    panel.run_remote("Pushing", Box::new(|repo| repo.force_push()), cx)
                });
            },
        );
    }

    pub fn switch_branch(&mut self, branch: String, cx: &mut Context<Self>) {
        self.local("switching branch", Box::new(move |repo| repo.switch(&branch)), cx);
    }

    pub fn branch_picker(&self) -> &Entity<CommandState> {
        &self.branch_picker
    }

    pub fn branch_name(&self) -> Option<SharedString> {
        self.changes.branch.name.clone().map(SharedString::from)
    }

    pub fn branch_picker_open_at(&self, spot: PickerSpot) -> bool {
        self.branch_picker_at == Some(spot)
    }

    pub fn has_commits(&self) -> bool {
        !self.changes.branch.unborn
    }

    pub fn ask_delete_branch(&mut self, branch: String, window: &mut Window, cx: &mut Context<Self>) {
        self.branch_picker_at = None;
        cx.notify();
        let body = if self.merged.contains(&branch) {
            "Its commits are already on the current branch.".to_string()
        } else {
            "It has commits that aren't on the current branch. They'll be lost.".to_string()
        };
        let panel = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            confirm(window, cx, format!("Delete branch \"{branch}\"?"), body, "Delete Branch", move |_, cx| {
                let branch = branch.clone();
                let _ = panel.update(cx, |panel, cx| {
                    panel.local("deleting the branch", Box::new(move |repo| repo.delete_branch(&branch)), cx)
                });
            });
        });
    }

    pub fn place_branch_picker(&mut self, spot: Option<PickerSpot>, window: &mut Window, cx: &mut Context<Self>) {
        if spot.is_some() {
            let current = self.branches.iter().position(|branch| branch.current);
            prepare_picker(&self.branch_picker, current, window, cx);
        }
        self.branch_picker_at = spot;
        cx.notify();
    }

    pub fn hosting(&self) -> Option<&Hosting> {
        self.hosting.as_ref()
    }

    pub fn has_remote(&self) -> bool {
        self.has_remote
    }

    pub fn remote_picker(&self) -> &Entity<CommandState> {
        &self.remote_picker
    }

    pub fn remote_picker_open(&self) -> bool {
        self.remote_picker_open
    }

    pub fn set_remote_picker_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open {
            prepare_picker(&self.remote_picker, None, window, cx);
        }
        self.remote_picker_open = open;
        cx.notify();
    }

    pub fn publish_to_typed(&mut self, cx: &mut Context<Self>) {
        let typed = self.remote_picker.read(cx).query(cx);
        let (Some(url), Some(branch)) = (remote_url(&typed), self.changes.branch.name.clone()) else {
            return;
        };
        self.remote_picker_open = false;
        self.has_remote = true;
        cx.notify();
        self.run_remote("Publishing", Box::new(move |repo| repo.publish_to(&url, &branch)), cx);
    }

    pub fn pick_branch(&mut self, row: usize, cx: &mut Context<Self>) {
        self.branch_picker_at = None;
        cx.notify();
        if let Some(branch) = self.branches.get(row).cloned() {
            if !branch.current {
                self.switch_branch(branch.name, cx);
            }
            return;
        }
        if !self.has_commits() {
            return;
        }
        let typed = self.branch_picker.read(cx).query(cx);
        let name = branch_name(&typed);
        if !name.is_empty() {
            self.local("creating the branch", Box::new(move |repo| repo.create_branch(&name)), cx);
        }
    }

    pub fn init_repository(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.workspace.clone() else {
            return;
        };
        let working = cx.background_spawn(async move { Repo::init(&folder) });
        cx.spawn(async move |this, cx| {
            let outcome = working.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = outcome {
                    ToastRoot::show_detail(cx, ToastVariant::Error, "Couldn't create the repository".into(), error.into());
                }
                this.refresh(cx);
            });
        })
        .detach();
    }

    fn local(&mut self, doing: &'static str, work: Work, cx: &mut Context<Self>) {
        self.start(doing, None, work, None, cx);
    }

    fn local_then(&mut self, doing: &'static str, work: Work, after: After, window: &mut Window, cx: &mut Context<Self>) {
        self.start(doing, None, work, Some((window.window_handle(), after)), cx);
    }

    fn run_remote(&mut self, label: &'static str, work: Work, cx: &mut Context<Self>) {
        if self.remote.is_some() {
            return;
        }
        self.start(label, Some(label), work, None, cx);
    }

    fn start(
        &mut self,
        doing: &'static str,
        remote: Option<&'static str>,
        work: Work,
        after: Option<(AnyWindowHandle, After)>,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.pending += 1;
        self.edits += 1;
        if remote.is_some() {
            self.remote = remote;
        }
        cx.notify();
        let lock = self.lock.clone();
        let working = cx.background_spawn(async move {
            let _turn = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            work(&repo)
        });
        cx.spawn(async move |this, cx| {
            let outcome = working.await;
            if let (Ok(()), Some((window, after))) = (&outcome, after) {
                let _ = window.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |this, cx| after(this, window, cx));
                });
            }
            let _ = this.update(cx, |this, cx| {
                this.pending -= 1;
                this.edits += 1;
                if remote.is_some() {
                    this.remote = None;
                }
                if let Err(error) = outcome {
                    let title = format!("Git failed while {}", doing.to_lowercase());
                    ToastRoot::show_detail(cx, ToastVariant::Error, title.into(), error.into());
                }
                if this.pending == 0 {
                    this.refresh(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn listen_for_sign_in(window: &mut Window, cx: &mut Context<GitPanel>) {
    let Some(questions) = askpass::listen() else {
        return;
    };
    let questions = Arc::new(Mutex::new(questions));
    cx.spawn_in(window, async move |_, cx| {
        loop {
            let waiting = questions.clone();
            let Some(question) = cx
                .background_spawn(async move { waiting.lock().ok()?.recv().ok() })
                .await
            else {
                return;
            };
            let asked = cx.update(|window, cx| ask_for_git(question, window, cx));
            if asked.is_err() {
                return;
            }
        }
    })
    .detach();
}

fn ask_for_git(question: askpass::Question, window: &mut Window, cx: &mut App) {
    let field = askpass::describe(&question.prompt);
    let title = match &field.place {
        Some(place) => format!("Sign in to {place}"),
        None => "Git needs an answer".to_string(),
    };
    let note = if field.secret {
        "Arc passes this to Git and doesn't keep it."
    } else {
        "Arc passes this to Git."
    };
    ask_secret(
        SecretQuestion {
            title: title.into(),
            label: field.label.into(),
            note: note.into(),
            hidden: field.secret,
        },
        window,
        cx,
        move |answer| question.answer(answer),
    );
}

pub fn branch_name(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn commit_label(scope: Option<CommitScope>, amend: bool) -> &'static str {
    match (amend, scope) {
        (true, _) => "Amend",
        (false, Some(CommitScope::Tracked(_))) => "Commit Tracked",
        _ => "Commit",
    }
}
