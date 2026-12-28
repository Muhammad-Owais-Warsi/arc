use gpui_kit::component::command::CommandState;
use gpui_kit::component::*;
use gpui_kit::*;

use super::app_menu::AppMenu;
use crate::env::{EnvPanel, save_report};
use crate::file_panel::FilePanel;
use crate::fs;
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::prepare_picker;
use crate::git_panel::GitPanel;
use crate::update::Updater;

pub enum TitleBarEvent {
    WorkspaceSwitched { name: String, path: String },
    WorkspaceCreated,
    SwitchRequested(String),
    CreateRequested(String),
    MainWindowClosing,
}

impl EventEmitter<TitleBarEvent> for TitleBarView {}

pub struct TitleBarView {
    workspaces: Vec<(String, String)>,
    selected_workspace: Option<usize>,
    env_panel: Entity<EnvPanel>,
    workspace_palette: Entity<CommandState>,
    env_palette: Entity<CommandState>,
    workspace_palette_open: bool,
    env_palette_open: bool,
    app_menu: Entity<AppMenu>,
    git_panel: Option<Entity<GitPanel>>,
}

impl TitleBarView {
    pub fn new(
        workspace_palette: Entity<CommandState>,
        env_palette: Entity<CommandState>,
        env_panel: Entity<EnvPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        let updater = Updater::global(cx);
        cx.observe(&updater, |_, _, cx| cx.notify()).detach();
        let app_menu = cx.new(|_| AppMenu::default());
        cx.observe(&app_menu, |_, _, cx| cx.notify()).detach();
        cx.observe(&workspace_palette, |_, _, cx| cx.notify()).detach();
        cx.observe(&env_palette, |_, _, cx| cx.notify()).detach();
        Self {
            workspaces: Vec::new(),
            selected_workspace: None,
            env_panel,
            workspace_palette,
            env_palette,
            workspace_palette_open: false,
            env_palette_open: false,
            app_menu,
            git_panel: None,
        }
    }

    pub fn git_panel(&self) -> Option<&Entity<GitPanel>> {
        self.git_panel.as_ref()
    }

    pub fn set_git_panel(&mut self, panel: Entity<GitPanel>, cx: &mut Context<Self>) {
        cx.observe(&panel, |_, _, cx| cx.notify()).detach();
        self.git_panel = Some(panel);
        cx.notify();
    }

    pub fn load_workspaces(&mut self, cx: &mut Context<Self>) {
        self.workspaces = FilePanel::list_workspace_dirs()
            .into_iter()
            .map(|(name, path)| (name, path.to_string_lossy().to_string()))
            .collect();
        self.selected_workspace = None;
        cx.notify();
    }

    pub fn switch_workspace_to(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((name, path)) = self.workspaces.get(ix).cloned() else {
            return;
        };
        if let Err(err) = fs::workspace::save(&name, &path) {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not switch workspace".into(),
                err.to_string().into(),
            );
            return;
        }
        self.selected_workspace = Some(ix);
        self.workspace_palette.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(ix)), window, cx);
        });
        cx.emit(TitleBarEvent::WorkspaceSwitched { name, path });
        cx.notify();
    }

    pub fn switch_workspace_named(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = self.workspaces.iter().position(|(known, _)| known == name) {
            self.switch_workspace_to(ix, window, cx);
        }
    }

    pub fn create_workspace(
        &mut self,
        typed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let name = fs::file_name::clean(typed)?;
        let path = fs::workspace::create(&name).map_err(|err| match err.kind() {
            std::io::ErrorKind::AlreadyExists => format!("\"{name}\" already exists"),
            _ => err.to_string(),
        })?;
        self.workspaces.push((name, path));
        self.switch_workspace_to(self.workspaces.len() - 1, window, cx);
        cx.emit(TitleBarEvent::WorkspaceCreated);
        Ok(())
    }

    pub fn ensure_workspace(
        &mut self,
        fallback: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        if self.workspace().is_none() {
            self.switch_workspace_named(fallback, window, cx);
        }
        if self.workspace().is_none() {
            self.create_workspace(fallback, window, cx)?;
        }
        self.workspace()
            .map(|(_, path)| path)
            .ok_or_else(|| "Could not open a workspace".into())
    }

    pub fn create_workspace_from_picker(&mut self, cx: &mut Context<Self>) {
        let typed = self.workspace_palette.read(cx).query(cx).to_string();
        match fs::file_name::clean(&typed) {
            Ok(name) => {
                self.close_workspace_picker(cx);
                cx.emit(TitleBarEvent::CreateRequested(name));
            }
            Err(problem) => show_add_problem(problem, cx),
        }
    }

    pub fn add_workspace(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(problem) = self.create_workspace(name, window, cx) {
            show_add_problem(problem, cx);
        }
    }

    pub fn pick_workspace(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.close_workspace_picker(cx);
        if let Some((name, _)) = self.workspaces.get(ix) {
            cx.emit(TitleBarEvent::SwitchRequested(name.clone()));
        }
    }

    pub fn create_env_from_picker(&mut self, cx: &mut Context<Self>) {
        let name = self.env_palette.read(cx).query(cx).trim().to_string();
        let taken = self.env_panel.read(cx).env_names(cx).contains(&name);
        if name.is_empty() || taken || fs::env::is_all(&name) {
            return;
        }
        save_report::saved(fs::env::add(&name), cx);
        self.env_panel.update(cx, |panel, cx| panel.refresh(cx));
        cx.notify();
    }

    pub fn workspace(&self) -> Option<(String, String)> {
        self.workspaces.get(self.selected_workspace?).cloned()
    }

    pub fn restore_saved_workspace(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some((name, path)) = fs::workspace::read() {
            if let Some(ix) = self
                .workspaces
                .iter()
                .position(|(n, p)| *n == name && *p == path)
            {
                self.switch_workspace_to(ix, window, cx);
                return true;
            }
        }
        false
    }

    pub fn workspace_name(&self) -> String {
        self.workspace()
            .map(|(name, _)| name)
            .unwrap_or_else(|| "open workspace".to_string())
    }

    pub fn selected_ix(&self) -> Option<usize> {
        self.selected_workspace
    }

    pub fn workspace_list(&self) -> Vec<(String, String)> {
        self.workspaces.clone()
    }

    pub fn env_panel(&self) -> Entity<EnvPanel> {
        self.env_panel.clone()
    }

    pub fn workspace_palette(&self) -> Entity<CommandState> {
        self.workspace_palette.clone()
    }

    pub fn app_menu(&self) -> Entity<AppMenu> {
        self.app_menu.clone()
    }

    pub fn env_palette(&self) -> Entity<CommandState> {
        self.env_palette.clone()
    }

    pub fn workspace_picker_open(&self) -> bool {
        self.workspace_palette_open
    }

    pub fn env_picker_open(&self) -> bool {
        self.env_palette_open
    }

    pub fn set_workspace_picker_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.workspace_palette_open = open;
        cx.notify();
    }

    pub fn set_env_picker_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.env_palette_open = open;
        cx.notify();
    }

    pub fn open_workspace_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        prepare_picker(&self.workspace_palette, self.selected_workspace, window, cx);
        self.set_workspace_picker_open(true, cx);
    }

    pub fn close_workspace_picker(&mut self, cx: &mut Context<Self>) {
        self.workspace_palette_open = false;
        cx.notify();
    }

    pub fn close_env_picker(&mut self, cx: &mut Context<Self>) {
        self.env_palette_open = false;
        cx.notify();
    }
}

fn show_add_problem(problem: String, cx: &mut App) {
    ToastRoot::show_detail(
        cx,
        ToastVariant::Error,
        "Could not add workspace".into(),
        problem.into(),
    );
}
