use std::collections::HashMap;

use gpui_kit::component::tree::{TreeItem, TreeState};
use gpui_kit::*;

use super::actions::{CloneEnv, CopyEnv, DeleteEnv};
use super::environment::Environment;
use crate::fs;
use crate::fs::request::KeyValue;

pub enum EnvPanelEvent {
    EnvActivated { name: String },
    EnvDeleted { name: String },
}

impl EventEmitter<EnvPanelEvent> for EnvPanel {}

pub struct EnvPanel {
    envs: Vec<String>,
    counts: HashMap<String, usize>,
    shared: usize,
    active: String,
    context_target: Option<String>,
    focus_handle: FocusHandle,
    tree: Entity<TreeState>,
}

impl EnvPanel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let envs = Self::read_env_names();
        let items: Vec<TreeItem> = envs
            .iter()
            .map(|name| TreeItem::new(name.clone(), name.clone()))
            .collect();
        let tree = cx.new(|cx| TreeState::new(cx).items(items));

        Self {
            envs,
            counts: Self::read_variable_counts(),
            shared: fs::env::read_shared().len(),
            active: fs::env::read_active(),
            context_target: None,
            focus_handle: cx.focus_handle(),
            tree,
        }
    }

    pub fn read_env_names() -> Vec<String> {
        let content = fs::env::read_environments();
        let envs: Vec<Environment> = serde_json::from_str(&content).unwrap_or_default();
        envs.into_iter().map(|e| e.name).collect()
    }

    fn read_variable_counts() -> HashMap<String, usize> {
        let content = fs::env::read_environments();
        let envs: Vec<Environment> = serde_json::from_str(&content).unwrap_or_default();
        envs.into_iter()
            .map(|env| (env.name, env.variables.len()))
            .collect()
    }

    pub fn shared_count(&self) -> usize {
        self.shared
    }

    pub fn open_shared(&mut self, cx: &mut Context<Self>) {
        cx.emit(EnvPanelEvent::EnvActivated {
            name: crate::fs::variable::ALL_ENVIRONMENTS.to_string(),
        });
    }

    pub fn variable_count(&self, name: &str) -> usize {
        self.counts.get(name).copied().unwrap_or_default()
    }

    pub fn active_env(&self) -> &str {
        &self.active
    }

    pub fn env_names(&self, _cx: &App) -> Vec<String> {
        self.envs.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.envs.is_empty()
    }

    pub fn tree_state(&self) -> Entity<TreeState> {
        self.tree.clone()
    }

    pub fn focus(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    pub fn select_row(&mut self, row: usize, name: String, cx: &mut Context<Self>) {
        self.context_target = Some(name);
        self.tree.update(cx, |tree, cx| tree.set_selected_index(Some(row), cx));
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.envs = Self::read_env_names();
        self.counts = Self::read_variable_counts();
        self.shared = fs::env::read_shared().len();
        self.active = fs::env::read_active();
        let items: Vec<TreeItem> = self
            .envs
            .iter()
            .map(|name| TreeItem::new(name.clone(), name.clone()))
            .collect();
        self.tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
        });
        cx.notify();
    }

    fn read_env_from_disk(&self, name: &str) -> Vec<KeyValue> {
        let content = fs::env::read_environments();
        let envs: Vec<Environment> = serde_json::from_str(&content).unwrap_or_default();
        envs.into_iter()
            .find(|e| e.name == name)
            .map(|e| e.variables)
            .unwrap_or_default()
    }

    pub fn handle_copy_env(&mut self, _: &CopyEnv, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.context_target.take() {
            let vars = self.read_env_from_disk(&name);
            let json = serde_json::to_string_pretty(&vars).unwrap_or_default();
            cx.write_to_clipboard(ClipboardItem::new_string(json));
        }
    }

    pub fn handle_clone_env(&mut self, _: &CloneEnv, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.context_target.take() else {
            return;
        };
        let taken = fs::env::names();
        let copy = crate::import::write::unique_name(&format!("{name} copy"), |candidate| {
            taken.iter().any(|kept| kept == candidate)
        });
        if super::save_report::saved(fs::variables::clone(&name, &copy), cx) {
            self.refresh(cx);
            cx.emit(EnvPanelEvent::EnvActivated { name: copy });
        }
    }

    pub fn handle_delete_env(&mut self, _: &DeleteEnv, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.context_target.take() {
            if super::save_report::saved(fs::variables::delete(&name), cx) {
                cx.emit(EnvPanelEvent::EnvDeleted { name: name.clone() });
            }
            self.refresh(cx);
        }
    }
}

