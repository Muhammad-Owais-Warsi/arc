use super::actions::{
    CopyPath, CopyRelativePath, OpenWithSystem, RevealInFileManager, CreateFile, CreateFolder, DeleteItem, RenameItem,
    FolderSettings, StressTestPlayground, TrashItem,
};
use super::moving::{self, Refusal};
use super::order::natural;
use crate::actions::arc::{CopyAsCode, CopyAsCurl};
use crate::fs;
use crate::git::{self, GitStatus};
use crate::id::next_id;
use gpui_kit::*;

use gpui_kit::component::input::{Escape, InputEvent, InputState};
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState};

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use walkdir::WalkDir;

const GIT_RECHECK: Duration = Duration::from_secs(3);

#[derive(Clone)]
pub struct DirTree {
    pub root_ids: Vec<usize>,
    pub nodes: HashMap<usize, Node>,
}

#[derive(Clone, Debug)]
pub enum FilePanelEvent {
    Import(Vec<PathBuf>),
    CopyAsCurl {
        path: String,
    },
    FileActivated {
        node_id: usize,
        name: String,
        path: String,
        method: String,
    },
    FileRenamed {
        node_id: usize,
        new_name: String,
        new_path: String,
    },
    FileDeleted {
        node_id: usize,
        path: String,
        is_file: bool,
    },
    FileTrashed {
        node_id: usize,
        path: String,
    },
    FolderSettings {
        path: String,
        name: String,
    },
    Relocated {
        from: PathBuf,
        to: PathBuf,
    },
    StressTestPlayground {
        path: String,
        node_name: String,
    },
    CopyAsCode {
        node_id: usize,
        path: String,
    },
}

#[derive(Clone)]
pub struct Node {
    pub id: usize,
    pub path: String,
    pub name: String,
    pub method: String,
    pub children: Vec<usize>,
    pub is_file: bool,
}

enum PendingAction {
    CreateFile {
        parent_id: usize,
        input: Entity<InputState>,
    },
    CreateFolder {
        parent_id: usize,
        input: Entity<InputState>,
    },
    Rename {
        node_id: usize,
        input: Entity<InputState>,
    },
}

pub struct FilePanel {
    name: String,
    path: String,
    nodes: Rc<HashMap<usize, Node>>,
    root_id: Vec<usize>,
    active_node_id: Option<usize>,
    pending_action: Option<PendingAction>,
    pending_error: Option<String>,
    focus: FocusHandle,
    tree: Entity<TreeState>,
    expanded: HashSet<String>,
    drop_target: Option<usize>,
    claimed_at: Option<Point<Pixels>>,
    opening: Option<Task<()>>,
    git: Rc<GitStatus>,
    git_reading: Option<Task<()>>,
    _git_watch: Task<()>,
    _git_on_focus: Subscription,
}

/// Owned clone of the bits `view.rs` needs to render a frame.
pub struct PanelSnapshot {
    pub workspace_name: String,
    pub nodes: Rc<HashMap<usize, Node>>,
    pub root_id: Option<usize>,
    pub focus: FocusHandle,
    pub pending_new: Option<Entity<InputState>>,
    pub pending_rename: Option<(usize, Entity<InputState>)>,
    pub pending_error: Option<String>,
    pub git: Rc<GitStatus>,
}

impl EventEmitter<FilePanelEvent> for FilePanel {}

impl FilePanel {
    pub fn snapshot(&self) -> PanelSnapshot {
        let pending_new = match &self.pending_action {
            Some(PendingAction::CreateFile { input, .. })
            | Some(PendingAction::CreateFolder { input, .. }) => Some(input.clone()),
            _ => None,
        };
        let pending_rename = match &self.pending_action {
            Some(PendingAction::Rename { node_id, input }) => Some((*node_id, input.clone())),
            _ => None,
        };
        PanelSnapshot {
            workspace_name: self.name.clone(),
            nodes: self.nodes.clone(),
            root_id: self.root_id.first().copied(),
            focus: self.focus.clone(),
            pending_new,
            pending_rename,
            pending_error: self.pending_error.clone(),
            git: self.git.clone(),
        }
    }

    pub fn tree_state(&self) -> Entity<TreeState> {
        self.tree.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn select_row(&mut self, row: usize, node_id: usize, cx: &mut Context<Self>) {
        self.active_node_id = Some(node_id);
        self.tree.update(cx, |tree, cx| tree.set_selected_index(Some(row), cx));
        cx.notify();
    }

    pub fn click_node(&mut self, node_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.active_node_id = Some(node_id);
        if let Some(node) = self.nodes.get(&node_id) {
            if node.is_file {
                cx.emit(FilePanelEvent::FileActivated {
                    node_id,
                    name: node.name.clone(),
                    path: node.path.clone(),
                    method: node.method.clone(),
                });
            }
        }
        cx.notify();
    }
}

impl FilePanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        cx.subscribe_in(
            &tree,
            window,
            |this: &mut Self, _, event, _, _| match event {
                TreeEvent::Expanded(id) => {
                    this.expanded.insert(id.to_string());
                }
                TreeEvent::Collapsed(id) => {
                    this.expanded.remove(id.as_ref());
                }
            },
        )
        .detach();
        let git_watch = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(GIT_RECHECK).await;
            let checked = this.update_in(cx, |this, window, cx| {
                if window.is_window_active() {
                    this.read_git_status(cx);
                }
            });
            if checked.is_err() {
                break;
            }
        });
        let git_on_focus = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.read_git_status(cx);
            }
        });
        Self {
            name: String::new(),
            path: String::new(),
            nodes: Rc::new(HashMap::new()),
            root_id: Vec::new(),
            active_node_id: None,
            pending_action: None,
            pending_error: None,
            focus: cx.focus_handle(),
            tree,
            expanded: HashSet::new(),
            drop_target: None,
            claimed_at: None,
            opening: None,
            git: Rc::new(GitStatus::default()),
            git_reading: None,
            _git_watch: git_watch,
            _git_on_focus: git_on_focus,
        }
    }

    fn read_git_status(&mut self, cx: &mut Context<Self>) {
        if self.path.is_empty() || self.git_reading.is_some() {
            return;
        }
        let folder = PathBuf::from(&self.path);
        let reading = cx.background_spawn(async move { git::repo::read_status(&folder) });
        self.git_reading = Some(cx.spawn(async move |this, cx| {
            let status = reading.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.git_reading = None;
                if *this.git != status {
                    this.git = Rc::new(status);
                    cx.notify();
                }
            });
        }));
    }

    pub fn set_tree(&mut self, name: String, path: String, tree: DirTree, cx: &mut Context<Self>) {
        let mut nodes = tree.nodes;
        let root_id = next_id();
        nodes.insert(
            root_id,
            Node {
                id: root_id,
                path: path.clone(),
                name: name.clone(),
                method: String::new(),
                is_file: false,
                children: tree.root_ids,
            },
        );
        self.name = name;
        self.path = path;
        self.nodes = Rc::new(nodes);
        self.root_id = vec![root_id];
        self.pending_action = None;
        self.pending_error = None;
        self.expanded.clear();
        self.expanded.insert(root_id.to_string());

        self.rebuild_tree(cx);
        cx.notify();
    }

    /// Rebuild kit tree items from the node map, restoring expansion.
    fn rebuild_tree(&mut self, cx: &mut Context<Self>) {
        let items: Vec<TreeItem> = self
            .root_id
            .clone()
            .into_iter()
            .filter_map(|id| self.build_tree_item(id))
            .collect();
        self.tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
        });
        self.read_git_status(cx);
    }

    fn build_tree_item(&self, node_id: usize) -> Option<TreeItem> {
        let node = self.nodes.get(&node_id)?;
        let mut item = TreeItem::new(node_id.to_string(), node.name.clone());
        if !node.children.is_empty() || self.pending_parent_is(node_id) {
            let mut children: Vec<TreeItem> = node
                .children
                .iter()
                .filter_map(|id| self.build_tree_item(*id))
                .collect();
            if self.pending_parent_is(node_id) {
                children.insert(0, TreeItem::new("pending:new", ""));
            }
            item = item.children(children);
        }
        if self.expanded.contains(&node_id.to_string()) {
            item = item.expanded(true);
        }
        Some(item)
    }

    fn pending_parent_is(&self, node_id: usize) -> bool {
        matches!(
            &self.pending_action,
            Some(PendingAction::CreateFile { parent_id, .. })
            | Some(PendingAction::CreateFolder { parent_id, .. })
                if *parent_id == node_id
        )
    }

    pub fn list_workspace_dirs() -> Vec<(String, PathBuf)> {
        let projects_dir = fs::workspace::config_dir();

        let mut dirs: Vec<(String, PathBuf)> = WalkDir::new(&projects_dir)
            .max_depth(1)
            .min_depth(1)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry.file_type().is_dir() && !entry.file_name().to_string_lossy().starts_with('.')
            })
            .map(|entry| {
                (
                    entry.file_name().to_string_lossy().to_string(),
                    entry.path().to_path_buf(),
                )
            })
            .collect();

        dirs.sort_by(|a, b| natural(&a.0, &b.0));
        dirs
    }

    pub fn read_dir_to_nodes(active_dir_path: &Path) -> DirTree {
        let mut nodes = HashMap::new();
        let mut root_ids = Vec::new();
        let mut path_to_id = HashMap::new();

        for entry in WalkDir::new(active_dir_path)
            .max_depth(8)
            .sort_by(|a, b| natural(&shown_name(a.file_name()), &shown_name(b.file_name())))
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                let hidden = name.starts_with('.') || (e.file_type().is_dir() && matches!(name.as_ref(), "target" | "node_modules" | "dist"));
                e.depth() == 0 || !hidden
            })
            .filter_map(Result::ok)
            .filter(|entry| entry.path() != active_dir_path)
        {
            let path = entry.path();

            let id = next_id();
            let name = entry.file_name().to_string_lossy().to_string();
            let clean_name = name.strip_suffix(".json").unwrap_or(&name);

            let node = Node {
                id,
                path: path.to_string_lossy().to_string(),
                name: clean_name.to_string(),
                method: if entry.file_type().is_file() {
                    fs::request::read_method(path)
                } else {
                    String::new()
                },
                is_file: entry.file_type().is_file(),
                children: vec![],
            };

            path_to_id.insert(path.to_path_buf(), id);
            nodes.insert(id, node);

            if let Some(parent) = path.parent() {
                if let Some(&parent_id) = path_to_id.get(parent) {
                    nodes.get_mut(&parent_id).unwrap().children.push(id);
                } else {
                    root_ids.push(id);
                }
            }
        }

        DirTree { root_ids, nodes }
    }

    pub fn update_node_method(nodes: &mut HashMap<usize, Node>, id: usize, method: &str) -> bool {
        if let Some(node) = nodes.get_mut(&id) {
            node.method = method.to_string();
            return true;
        }
        false
    }

    pub fn open_folder_settings(
        &mut self,
        _: &FolderSettings,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(node) = self.active_node_id.and_then(|id| self.nodes.get(&id)) else {
            return;
        };
        if node.is_file {
            return;
        }
        cx.emit(FilePanelEvent::FolderSettings {
            path: node.path.clone(),
            name: node.name.clone(),
        });
    }

    pub fn activate_stress_test_playground(
        &mut self,
        _: &StressTestPlayground,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };
        cx.emit(FilePanelEvent::StressTestPlayground {
            path: node.path.clone(),
            node_name: node.name.clone(),
        });
    }

    pub fn handle_copy_as_curl(
        &mut self,
        _: &CopyAsCurl,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };
        if !node.is_file {
            return;
        }
        cx.emit(FilePanelEvent::CopyAsCurl {
            path: node.path.clone(),
        });
    }

    pub fn handle_copy_as_code(
        &mut self,
        _: &CopyAsCode,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };
        if !node.is_file {
            return;
        }
        cx.emit(FilePanelEvent::CopyAsCode {
            node_id,
            path: node.path.clone(),
        });
    }

    fn initiate_pending(
        &mut self,
        pending: PendingAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = match &pending {
            PendingAction::CreateFile { input, .. }
            | PendingAction::CreateFolder { input, .. }
            | PendingAction::Rename { input, .. } => input.clone(),
        };

        cx.subscribe_in(
            &input,
            window,
            move |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.confirm_action(window, cx),
                InputEvent::Blur => this.cancel_action(cx),
                _ => {}
            },
        )
        .detach();

        input.update(cx, |i, cx| i.focus(window, cx));
        self.pending_action = Some(pending);
        self.rebuild_tree(cx);
        cx.notify();
        let focus_input = input.clone();
        window.defer(cx, move |window, cx| {
            focus_input.update(cx, |i, cx| i.focus(window, cx));
        });
    }

    pub fn handle_create_file(
        &mut self,
        _: &CreateFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(parent_id) = self
            .folder_target()
            .or_else(|| self.root_id.first().copied())
        else {
            return;
        };
        self.expanded.insert(parent_id.to_string());
        self.pending_error = None;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("file-name"));
        self.initiate_pending(PendingAction::CreateFile { parent_id, input }, window, cx);
    }

    pub fn handle_create_folder(
        &mut self,
        _: &CreateFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(parent_id) = self
            .folder_target()
            .or_else(|| self.root_id.first().copied())
        else {
            return;
        };
        self.expanded.insert(parent_id.to_string());
        self.pending_error = None;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("folder-name"));
        self.initiate_pending(PendingAction::CreateFolder { parent_id, input }, window, cx);
    }

    fn is_naming(&self) -> bool {
        self.pending_action.is_some()
    }

    pub fn abandon_name(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_naming() {
            cx.stop_propagation();
            self.cancel_action(cx);
            window.focus(&self.focus, cx);
        }
    }

    pub fn handle_rename_item(
        &mut self,
        _: &RenameItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_naming() {
            return;
        }
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let current_name = self
            .nodes
            .get(&node_id)
            .map(|n| n.name.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(current_name)
                .placeholder("new name")
        });
        self.pending_error = None;
        self.initiate_pending(PendingAction::Rename { node_id, input }, window, cx);
    }

    pub fn handle_delete_item(
        &mut self,
        _: &DeleteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_naming() {
            return;
        }
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let Some(name) = self.nodes.get(&node_id).map(|n| n.name.clone()) else {
            return;
        };
        let panel = cx.entity().downgrade();
        crate::ui::confirm(
            window,
            cx,
            format!("Are you sure you want to permanently delete “{name}”?"),
            format!("It won't go to the {BIN}. This cannot be undone."),
            "Delete",
            move |_, cx| {
                let _ = panel.update(cx, |panel, cx| panel.delete_node(node_id, cx));
            },
        );
    }

    fn delete_node(&mut self, node_id: usize, cx: &mut Context<Self>) {
        let Some(path) = self.nodes.get(&node_id).map(|n| n.path.clone()) else {
            return;
        };
        let is_file = self.nodes.get(&node_id).map(|n| n.is_file).unwrap_or(false);

        if let Err(err) = fs::request::delete(Path::new(&path)) {
            return removal_failed("Couldn't delete", err, cx);
        }
        self.remove_node_from_tree(node_id);
        self.rebuild_tree(cx);
        cx.emit(FilePanelEvent::FileDeleted {
            node_id,
            path,
            is_file,
        });
        cx.notify();
    }

    pub fn handle_trash_item(
        &mut self,
        _: &TrashItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_naming() {
            return;
        }
        let Some(node_id) = self.active_node_id else {
            return;
        };
        let Some(name) = self.nodes.get(&node_id).map(|n| n.name.clone()) else {
            return;
        };
        let panel = cx.entity().downgrade();
        crate::ui::confirm(
            window,
            cx,
            format!("Do you want to trash “{name}”?"),
            format!("You can restore it from the {BIN}."),
            "Trash",
            move |_, cx| {
                let _ = panel.update(cx, |panel, cx| {
                    if let Err(err) = panel.trash_node(node_id, cx) {
                        removal_failed(&format!("Couldn't move to the {BIN}"), err, cx);
                    }
                });
            },
        );
    }

    pub fn trash_node(&mut self, node_id: usize, cx: &mut Context<Self>) -> std::io::Result<()> {
        let path = self.node_path(node_id)?;
        fs::request::trash(Path::new(&path))?;
        self.remove_node_from_tree(node_id);
        self.rebuild_tree(cx);
        cx.emit(FilePanelEvent::FileTrashed { node_id, path });
        cx.notify();
        Ok(())
    }

    fn insert_child_sorted(nodes: &mut HashMap<usize, Node>, parent_id: usize, child_id: usize) {
        let Some(child_name) = nodes.get(&child_id).map(|node| node.name.clone()) else {
            return;
        };

        let position = nodes
            .get(&parent_id)
            .and_then(|parent| {
                parent.children.iter().position(|&existing_id| {
                    nodes
                        .get(&existing_id)
                        .map(|node| natural(&node.name, &child_name).is_gt())
                        .unwrap_or(false)
                })
            })
            .unwrap_or_else(|| {
                nodes
                    .get(&parent_id)
                    .map(|parent| parent.children.len())
                    .unwrap_or(0)
            });

        if let Some(parent) = nodes.get_mut(&parent_id) {
            parent.children.insert(position, child_id);
        }
    }

    fn node_path(&self, node_id: usize) -> std::io::Result<String> {
        self.nodes
            .get(&node_id)
            .map(|node| node.path.clone())
            .ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }

    pub fn create_file(
        &mut self,
        parent_id: usize,
        name: &str,
        cx: &mut Context<Self>,
    ) -> std::io::Result<usize> {
        let path = fs::request::file(name, &self.node_path(parent_id)?)?;
        Ok(self.add_node(parent_id, name, path, true, cx))
    }

    pub fn include_saved(
        &mut self,
        workspace: &Path,
        name: &str,
        path: String,
        method: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_id.first().copied() else {
            return;
        };
        if Path::new(&self.path) == workspace {
            let id = self.add_node(root, name, path, true, cx);
            self.set_node_method(id, method);
        }
    }

    pub fn include_folder(&mut self, folder: &Path, tree: DirTree, cx: &mut Context<Self>) -> Option<usize> {
        let root = self.root_id.first().copied()?;
        let name = folder.file_name()?.to_string_lossy().into_owned();
        let id = next_id();
        let nodes = Rc::make_mut(&mut self.nodes);
        nodes.extend(tree.nodes);
        nodes.insert(
            id,
            Node {
                id,
                name,
                path: folder.to_string_lossy().into_owned(),
                is_file: false,
                method: String::new(),
                children: tree.root_ids,
            },
        );
        Self::insert_child_sorted(nodes, root, id);
        self.expanded.insert(root.to_string());
        self.expanded.insert(id.to_string());
        self.active_node_id = Some(id);
        self.rebuild_tree(cx);
        cx.notify();
        Some(id)
    }

    pub fn activate_path(&mut self, path: &std::path::Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let wanted = comparable(path);
        let found = self
            .nodes
            .iter()
            .find(|(_, node)| node.is_file && comparable(std::path::Path::new(&node.path)) == wanted)
            .map(|(id, _)| *id);
        if let Some(id) = found {
            self.click_node(id, window, cx);
        }
        found.is_some()
    }

    pub fn workspace_path(&self) -> Option<PathBuf> {
        (!self.path.is_empty()).then(|| PathBuf::from(&self.path))
    }

    pub fn create_folder(
        &mut self,
        parent_id: usize,
        name: &str,
        cx: &mut Context<Self>,
    ) -> std::io::Result<usize> {
        let path = fs::request::folder(name, &self.node_path(parent_id)?)?;
        Ok(self.add_node(parent_id, name, path, false, cx))
    }

    fn add_node(
        &mut self,
        parent_id: usize,
        name: &str,
        path: String,
        is_file: bool,
        cx: &mut Context<Self>,
    ) -> usize {
        let id = next_id();
        let method = if is_file { "GET" } else { "" };
        let nodes = Rc::make_mut(&mut self.nodes);
        nodes.insert(
            id,
            Node {
                id,
                name: name.to_string(),
                path,
                is_file,
                method: method.to_string(),
                children: vec![],
            },
        );
        Self::insert_child_sorted(nodes, parent_id, id);
        self.expanded.insert(parent_id.to_string());
        self.active_node_id = Some(id);
        self.rebuild_tree(cx);
        cx.notify();
        id
    }

    fn confirm_action(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let pending = match self.pending_action.take() {
            Some(pending) => pending,
            None => return,
        };

        match pending {
            PendingAction::CreateFile { parent_id, input } => {
                let name = input.read(cx).value().trim().to_string();
                let name = name.strip_suffix(".json").unwrap_or(&name).to_string();

                if name.is_empty() {
                    self.pending_error = Some("Please enter a name.".to_string());
                    self.pending_action = Some(PendingAction::CreateFile { parent_id, input });
                    self.rebuild_tree(cx);
                    return cx.notify();
                }

                match self.create_file(parent_id, &name, cx) {
                    Ok(_) => self.pending_error = None,
                    Err(err) => {
                        self.pending_error = Some(
                            if err.kind() == std::io::ErrorKind::AlreadyExists {
                                format!(
                                    "File or directory '{name}' already exists at location. Please choose a different name."
                                )
                            } else {
                                format!("Failed to create '{name}': {err}")
                            },
                        );
                        self.pending_action = Some(PendingAction::CreateFile { parent_id, input });
                        cx.notify();
                    }
                }
                self.rebuild_tree(cx);
            }

            PendingAction::CreateFolder { parent_id, input } => {
                let name = input.read(cx).value().trim().to_string();

                if name.is_empty() {
                    self.pending_error = Some("Please enter a name.".to_string());
                    self.pending_action = Some(PendingAction::CreateFolder { parent_id, input });
                    self.rebuild_tree(cx);
                    return cx.notify();
                }

                match self.create_folder(parent_id, &name, cx) {
                    Ok(_) => self.pending_error = None,
                    Err(err) => {
                        self.pending_error = Some(
                            if err.kind() == std::io::ErrorKind::AlreadyExists {
                                format!(
                                    "File or directory '{name}' already exists at location. Please choose a different name."
                                )
                            } else {
                                format!("Failed to create '{name}': {err}")
                            },
                        );
                        self.pending_action =
                            Some(PendingAction::CreateFolder { parent_id, input });
                        cx.notify();
                    }
                }
                self.rebuild_tree(cx);
            }

            PendingAction::Rename { node_id, input } => {
                let typed = input.read(cx).value().trim().to_string();
                if typed.is_empty() {
                    self.rebuild_tree(cx);
                    return cx.notify();
                }
                match self.rename_node(node_id, &typed, cx) {
                    Ok(()) => self.pending_error = None,
                    Err(err) => {
                        let is_file = self.nodes.get(&node_id).is_some_and(|n| n.is_file);
                        let (shown, _) = moving::disk_name(&typed, is_file);
                        self.pending_error = Some(
                            if err.kind() == std::io::ErrorKind::AlreadyExists {
                                format!(
                                    "File or directory '{shown}' already exists at location. Please choose a different name."
                                )
                            } else {
                                format!("Failed to rename: {err}")
                            },
                        );
                        self.pending_action = Some(PendingAction::Rename { node_id, input });
                    }
                }
                self.rebuild_tree(cx);
                cx.notify();
            }
        }
    }

    fn cancel_action(&mut self, cx: &mut Context<Self>) {
        self.pending_action = None;
        self.pending_error = None;
        self.rebuild_tree(cx);
        cx.notify();
    }

    fn remove_node_from_tree(&mut self, node_id: usize) {
        if self.nodes.contains_key(&node_id) {
            let parent_ids: Vec<usize> = self
                .nodes
                .values()
                .filter(|n| n.children.contains(&node_id))
                .map(|n| n.id)
                .collect();
            for parent_id in parent_ids {
                if let Some(parent) = Rc::make_mut(&mut self.nodes).get_mut(&parent_id) {
                    parent.children.retain(|&id| id != node_id);
                }
            }
            Rc::make_mut(&mut self.nodes).remove(&node_id);
        }
    }

    pub fn set_node_method(&mut self, node_id: usize, method: &str) {
        Self::update_node_method(Rc::make_mut(&mut self.nodes), node_id, method);
    }

    /// Mark the opened file (kept for context-menu targeting) and move
    /// tree selection to it, so it carries the selected-row background
    /// (Zed-style) instead of a one-off color.
    pub fn set_active_node(&mut self, node_id: Option<usize>, cx: &mut Context<Self>) {
        self.active_node_id = node_id;
        if let Some(id) = node_id {
            let key: SharedString = id.to_string().into();
            self.tree.update(cx, |tree, cx| {
                if let Some(ix) = tree.index_of(&key) {
                    tree.set_selected_index(Some(ix), cx);
                    tree.reveal_item(&key, gpui::ScrollStrategy::Top, cx);
                }
            });
        }
        cx.notify();
    }

    pub fn handle_copy_path(&mut self, _: &CopyPath, _w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.active_path() {
            cx.write_to_clipboard(ClipboardItem::new_string(path));
        }
    }

    pub fn handle_reveal_in_file_manager(
        &mut self,
        _: &RevealInFileManager,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.active_path() {
            cx.reveal_path(Path::new(&path));
        }
    }

    pub fn handle_open_with_system(&mut self, _: &OpenWithSystem, _w: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.active_path() {
            cx.open_with_system(Path::new(&path));
        }
    }

    fn active_path(&self) -> Option<String> {
        self.active_node_id
            .and_then(|id| self.nodes.get(&id))
            .map(|node| node.path.clone())
    }

    pub fn handle_copy_relative_path(
        &mut self,
        _: &CopyRelativePath,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.active_node_id else { return };
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let rel = Path::new(&node.path)
            .strip_prefix(&self.path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| node.path.clone());
        cx.write_to_clipboard(ClipboardItem::new_string(rel));
    }

    pub fn root(&self) -> Option<usize> {
        self.root_id.first().copied()
    }

    fn parent_of(&self, node_id: usize) -> Option<usize> {
        self.nodes
            .values()
            .find(|node| node.children.contains(&node_id))
            .map(|node| node.id)
    }

    pub fn move_node(
        &mut self,
        node_id: usize,
        folder_id: usize,
        cx: &mut Context<Self>,
    ) -> std::io::Result<bool> {
        if self.root() == Some(node_id) {
            return Err(std::io::Error::other("The workspace folder itself cannot be moved"));
        }
        let folder = match self.nodes.get(&folder_id) {
            Some(folder) if !folder.is_file => PathBuf::from(&folder.path),
            _ => return Err(std::io::Error::other("Requests can only go into a folder")),
        };
        let from = PathBuf::from(self.node_path(node_id)?);
        match moving::refusal(&from, &folder) {
            Some(Refusal::AlreadyThere) => return Ok(false),
            Some(Refusal::IntoItself) => {
                return Err(std::io::Error::other("A folder cannot go inside itself"));
            }
            None => {}
        }
        let to = moving::destination(&from, &folder);
        if to.exists() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        fs::request::rename(&from.to_string_lossy(), &to.to_string_lossy())?;
        self.relocate(node_id, &from, &to, cx);
        self.reparent(node_id, folder_id);
        self.expanded.insert(folder_id.to_string());
        self.active_node_id = Some(node_id);
        self.rebuild_tree(cx);
        cx.notify();
        Ok(true)
    }

    pub fn rename_node(
        &mut self,
        node_id: usize,
        typed: &str,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        if self.root() == Some(node_id) {
            return Err(std::io::Error::other("The workspace folder cannot be renamed here"));
        }
        let is_file = self.nodes.get(&node_id).is_some_and(|node| node.is_file);
        let (shown, on_disk) = moving::disk_name(typed, is_file);
        let from = PathBuf::from(self.node_path(node_id)?);
        let to = moving::renamed_path(&from, &on_disk);
        if to == from {
            return Ok(());
        }
        if to.exists() && !same_entry_ignoring_case(&from, &to) {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        fs::request::rename(&from.to_string_lossy(), &to.to_string_lossy())?;
        if let Some(node) = Rc::make_mut(&mut self.nodes).get_mut(&node_id) {
            node.name = shown;
        }
        self.relocate(node_id, &from, &to, cx);
        if let Some(parent) = self.parent_of(node_id) {
            self.reparent(node_id, parent);
        }
        self.rebuild_tree(cx);
        cx.notify();
        Ok(())
    }

    fn relocate(&mut self, node_id: usize, from: &Path, to: &Path, cx: &mut Context<Self>) {
        cx.emit(FilePanelEvent::Relocated {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        });
        let mut pending = vec![node_id];
        let nodes = Rc::make_mut(&mut self.nodes);
        while let Some(id) = pending.pop() {
            let Some(node) = nodes.get_mut(&id) else {
                continue;
            };
            if let Some(path) = moving::moved_path(Path::new(&node.path), from, to) {
                node.path = path.to_string_lossy().into_owned();
            }
            pending.extend(node.children.iter().copied());
            if node.is_file {
                cx.emit(FilePanelEvent::FileRenamed {
                    node_id: id,
                    new_name: node.name.clone(),
                    new_path: node.path.clone(),
                });
            }
        }
    }

    fn reparent(&mut self, node_id: usize, folder_id: usize) {
        let nodes = Rc::make_mut(&mut self.nodes);
        for node in nodes.values_mut() {
            node.children.retain(|&child| child != node_id);
        }
        Self::insert_child_sorted(nodes, folder_id, node_id);
    }

    pub fn drop_folder_for(&self, node_id: usize) -> Option<usize> {
        match self.nodes.get(&node_id) {
            Some(node) if !node.is_file => Some(node_id),
            Some(_) => self.parent_of(node_id),
            None => None,
        }
    }

    pub fn drop_target(&self) -> Option<usize> {
        self.drop_target
    }

    pub fn aim_drop(
        &mut self,
        hovered: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.claimed_at = Some(at);
        let target = self.drop_folder_for(hovered);
        if self.drop_target == target {
            return;
        }
        self.drop_target = target;
        self.opening = None;
        let closed_folder = target == Some(hovered)
            && !self.expanded.contains(&hovered.to_string());
        if closed_folder {
            self.opening = Some(cx.spawn_in(window, async move |panel, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(500))
                    .await;
                let _ = panel.update(cx, |panel, cx| {
                    if panel.drop_target == Some(hovered) {
                        panel.expanded.insert(hovered.to_string());
                        panel.rebuild_tree(cx);
                        cx.notify();
                    }
                });
            }));
        }
        cx.notify();
    }

    pub fn aim_drop_at_background(
        &mut self,
        at: Point<Pixels>,
        inside: bool,
        cx: &mut Context<Self>,
    ) {
        let target = if !inside {
            None
        } else if self.claimed_at == Some(at) {
            return;
        } else {
            self.root()
        };
        if self.drop_target != target {
            self.drop_target = target;
            self.opening = None;
            cx.notify();
        }
    }

    pub fn drop_onto(&mut self, dragged: usize, onto: Option<usize>, cx: &mut Context<Self>) {
        self.drop_target = None;
        self.claimed_at = None;
        self.opening = None;
        let folder = match onto {
            Some(node) => self.drop_folder_for(node),
            None => self.root(),
        };
        let Some(folder) = folder else {
            return cx.notify();
        };
        let name = self
            .nodes
            .get(&dragged)
            .map(|node| node.name.clone())
            .unwrap_or_default();
        if let Err(err) = self.move_node(dragged, folder, cx) {
            let reason = if err.kind() == std::io::ErrorKind::AlreadyExists {
                format!("\"{name}\" already exists in that folder")
            } else {
                err.to_string()
            };
            crate::toast::ToastRoot::show(cx, crate::toast::ToastVariant::Error, reason.into());
        }
        cx.notify();
    }

    fn folder_target(&self) -> Option<usize> {
        let id = self.active_node_id?;
        match self.nodes.get(&id) {
            Some(n) if !n.is_file => Some(id),
            Some(_) => self
                .nodes
                .values()
                .find(|n| n.children.contains(&id))
                .map(|n| n.id),
            None => None,
        }
    }
}

fn same_entry_ignoring_case(from: &Path, to: &Path) -> bool {
    from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase()
}

#[cfg(windows)]
const BIN: &str = "Recycle Bin";
#[cfg(not(windows))]
const BIN: &str = "Trash";

fn removal_failed(title: &str, err: std::io::Error, cx: &mut App) {
    crate::toast::ToastRoot::show_detail(
        cx,
        crate::toast::ToastVariant::Error,
        title.to_string().into(),
        err.to_string().into(),
    );
}

fn comparable(path: &std::path::Path) -> String {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

fn shown_name(name: &std::ffi::OsStr) -> String {
    let name = name.to_string_lossy();
    name.strip_suffix(".json").unwrap_or(&name).to_string()
}
