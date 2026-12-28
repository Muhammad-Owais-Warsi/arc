use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::base::dock::{
    DockEvent, DockLayout, DockPlacement, InsertTarget, NodeId, PanelId,
};
use gpui_kit::*;

use crate::code_gen::CodeScreen;
use crate::dock::shell::DockShell;
use crate::dock::tabs::{EmptyTab, Playground as _};
use crate::env::{EnvPanel, EnvPlayground, EnvPlaygroundEvent};
use crate::fs;
use crate::fs::request::RequestFileContent;
use crate::id::next_id;
use crate::http::HttpRequest;
use crate::playground::{RequestPlayground, RequestPlaygroundEvent};
use crate::file_panel::FilePanel;
use crate::response::ResponsePanel;
use crate::keymap::editor::KeymapEditor;
use crate::keymap::file_screen::{KeymapFileScreen, KeymapText};
use crate::settings::{AppSettings, SettingsFileScreen};
use crate::stress::StressTesting;
use crate::toast::{ToastRoot, ToastVariant};
use crate::update::WhatsNewPage;
use crate::git_panel::{DiffPage, DiffTarget, OpenFile};
use crate::welcome::welcome::WelcomeScreen;

// ---------------------------------------------------------------------------
// TabManager: owns all center-tab state and logic.
//
// Follows Zed's Pane/Dock pattern: a real struct held as Entity<TabManager>
// by ApiClient, with its own impl block. It holds shared Entity<T> handles to
// shell, file_panel, env_panel, response, and welcome — the same objects
// ApiClient references — which is idiomatic GPUI (one underlying object,
// multiple cheap handles), not duplication.
//
// ApiClient holds one field: `tab_manager: Entity<TabManager>`.
// All tab state (request_tabs, env_tabs, welcome_panel, tab_nav) lives here
// and nowhere else.
// ---------------------------------------------------------------------------

struct RequestTabMeta {
    panel: PanelId,
    view: Entity<RequestPlayground>,
}

struct EnvTabMeta {
    panel: PanelId,
    view: Entity<EnvPlayground>,
}

pub struct OpenTab {
    pub label: SharedString,
    pub in_front: bool,
    pub unsaved: bool,
    pub panel: PanelId,
}

enum UnsavedTab {
    Request(Entity<RequestPlayground>),
    Environment(Entity<EnvPlayground>),
    Settings(Entity<SettingsFileScreen>),
    Keymap(Entity<KeymapFileScreen>),
}

impl UnsavedTab {
    fn label(&self, cx: &App) -> SharedString {
        match self {
            Self::Request(view) => view.read(cx).tab_label(cx),
            Self::Environment(view) => view.read(cx).tab_label(cx),
            Self::Settings(view) => view.read(cx).tab_label(cx),
            Self::Keymap(view) => view.read(cx).tab_label(cx),
        }
    }

    fn needs_name(&self, cx: &App) -> bool {
        matches!(self, Self::Request(view) if view.read(cx).path().is_none())
    }

    fn save(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Request(view) => view.update(cx, |request, cx| request.save(window, cx)),
            Self::Environment(view) => view.update(cx, |environment, cx| environment.save(cx)),
            Self::Settings(view) => view.update(cx, |settings, cx| settings.save(cx)),
            Self::Keymap(view) => view.update(cx, |keymap, cx| keymap.save(cx)),
        }
    }
}

struct SettingsFileTab {
    panel: PanelId,
    view: Entity<SettingsFileScreen>,
}

struct FolderTabMeta {
    panel: PanelId,
    view: Entity<crate::folder_page::FolderPage>,
}

struct CodeTabMeta {
    panel: PanelId,
    view: Entity<CodeScreen>,
}

/// Enough to reopen a closed request tab.
struct ClosedTab {
    content: RequestFileContent,
    path: Option<String>,
}

pub enum SavableTab {
    Request(Entity<RequestPlayground>),
    Environment(Entity<EnvPlayground>),
    SettingsFile(Entity<SettingsFileScreen>),
    KeymapFile(Entity<KeymapFileScreen>),
}

pub enum TabManagerEvent {
    NameNeeded(Entity<RequestPlayground>),
}

impl EventEmitter<TabManagerEvent> for TabManager {}

pub struct TabManager {
    // Shared handles — one underlying object, referenced from here and ApiClient.
    shell: Entity<DockShell>,
    file_panel: Entity<FilePanel>,
    env_panel: Entity<EnvPanel>,
    mounted_response: Option<Entity<ResponsePanel>>,
    welcome: Entity<WelcomeScreen>,

    // Tab state owned exclusively by TabManager.
    code_tabs: HashMap<usize, CodeTabMeta>,
    request_tabs: HashMap<usize, RequestTabMeta>,
    env_tabs: Vec<EnvTabMeta>,
    folder_tabs: Vec<FolderTabMeta>,
    welcome_panel: Option<PanelId>,
    settings_file: Option<SettingsFileTab>,
    keymap_file: Option<(PanelId, Entity<KeymapFileScreen>)>,
    default_keymap_panel: Option<PanelId>,
    keymap_editor: Option<(PanelId, Entity<KeymapEditor>)>,
    agent_registry_panel: Option<PanelId>,
    whats_new_panel: Option<PanelId>,
    diff_tab: Option<(PanelId, Entity<DiffPage>)>,
    cookies_panel: Option<PanelId>,
    stress_tests: Vec<WeakEntity<StressTesting>>,
    /// Recently closed request tabs, newest last. Powers ReopenClosedTab.
    /// Request tabs only — env/code/welcome tabs rebuild from disk or state.
    closed_tabs: Vec<ClosedTab>,
    // Browser-like nav history: every tab we open/activate is pushed;
    // back/forward walk the stack, skipping panels closed since.
    tab_nav: Vec<PanelId>,
    tab_nav_ix: usize,
}

impl TabManager {
    pub fn new(
        shell: Entity<DockShell>,
        file_panel: Entity<FilePanel>,
        env_panel: Entity<EnvPanel>,
        welcome: Entity<WelcomeScreen>,
    ) -> Self {
        Self {
            shell,
            file_panel,
            env_panel,
            mounted_response: None,
            welcome,
            code_tabs: HashMap::new(),
            request_tabs: HashMap::new(),
            env_tabs: Vec::new(),
            folder_tabs: Vec::new(),
            welcome_panel: None,
            settings_file: None,
            keymap_file: None,
            default_keymap_panel: None,
            keymap_editor: None,
            agent_registry_panel: None,
            whats_new_panel: None,
            diff_tab: None,
            cookies_panel: None,
            stress_tests: Vec::new(),
            closed_tabs: Vec::new(),
            tab_nav: Vec::new(),
            tab_nav_ix: 0,
        }
    }

    // -----------------------------------------------------------------------
    // Dock helpers
    // -----------------------------------------------------------------------

    fn dock_area(&self, cx: &App) -> Entity<gpui_kit::base::dock::DockArea> {
        self.shell.read(cx).area()
    }

    fn panel_alive(&self, panel: PanelId, cx: &App) -> bool {
        self.dock_area(cx).read(cx).panel(panel).is_some()
    }

    fn activate_dock_panel(&self, panel: PanelId, window: &mut Window, cx: &mut App) {
        // Resolve the panel's CURRENT slot and re-insert there so the strip
        // doesn't reshuffle on activation.
        let area = self.dock_area(cx);
        let slot = area
            .read(cx)
            .layout(DockPlacement::Center)
            .and_then(|tree| {
                let node = tree.find_panel_node(panel)?;
                let tabs = tree.find_node(node)?;
                let ix = match tabs.kind() {
                    gpui_kit::base::dock::PaneRef::Tabs { panels, .. } => {
                        panels.iter().position(|id| *id == panel)
                    }
                    _ => None,
                };
                Some((node, ix))
            });
        if let Some((node, ix)) = slot {
            self.shell.clone().update(cx, |shell, cx| {
                shell.move_panel(
                    panel,
                    InsertTarget::Tabs {
                        node,
                        ix,
                        activate: true,
                    },
                    window,
                    cx,
                );
            });
        }
    }

    fn add_center_panel<P: gpui_kit::base::dock::Panel>(
        &self,
        view: Entity<P>,
        target: Option<NodeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PanelId {
        let pid = PanelId::from(view.entity_id());
        self.shell.clone().update(cx, |shell, cx| {
            shell.add_panel(view, DockPlacement::Center, window, cx);
        });
        if let Some(node) = target {
            self.shell.clone().update(cx, |shell, cx| {
                shell.move_panel(
                    pid,
                    InsertTarget::Tabs {
                        node,
                        ix: None,
                        activate: true,
                    },
                    window,
                    cx,
                );
            });
        }
        pid
    }

    fn remove_center_panel<P: gpui_kit::base::dock::Panel>(
        &self,
        view: Entity<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let area = self.dock_area(cx);
        area.update(cx, |area, cx| {
            area.remove_panel(view, window, cx);
        });
    }

    // -----------------------------------------------------------------------
    // Nav history
    // -----------------------------------------------------------------------

    fn nav_push(&mut self, panel: PanelId) {
        if self.tab_nav.get(self.tab_nav_ix) == Some(&panel) {
            return;
        }
        if self.tab_nav.last() == Some(&panel) {
            self.tab_nav_ix = self.tab_nav.len().saturating_sub(1);
            return;
        }
        self.tab_nav.truncate(self.tab_nav_ix + 1);
        self.tab_nav.push(panel);
        self.tab_nav_ix = self.tab_nav.len().saturating_sub(1);
    }

    fn drop_nav_panel(&mut self, panel: PanelId) {
        self.tab_nav.retain(|pid| *pid != panel);
        self.tab_nav_ix = self.tab_nav_ix.min(self.tab_nav.len().saturating_sub(1));
    }

    pub fn can_go_back(&self, cx: &App) -> bool {
        self.tab_nav[..self.tab_nav_ix.min(self.tab_nav.len())]
            .iter()
            .any(|panel| self.panel_alive(*panel, cx))
    }

    pub fn can_go_forward(&self, cx: &App) -> bool {
        self.tab_nav
            .iter()
            .skip(self.tab_nav_ix + 1)
            .any(|panel| self.panel_alive(*panel, cx))
    }

    pub fn nav_back(&mut self, window: &mut Window, cx: &mut App) {
        while self.tab_nav_ix > 0 {
            self.tab_nav_ix -= 1;
            let pid = self.tab_nav[self.tab_nav_ix];
            if self.panel_alive(pid, cx) {
                self.activate_dock_panel(pid, window, cx);
                return;
            }
        }
    }

    pub fn nav_forward(&mut self, window: &mut Window, cx: &mut App) {
        while self.tab_nav_ix + 1 < self.tab_nav.len() {
            self.tab_nav_ix += 1;
            let pid = self.tab_nav[self.tab_nav_ix];
            if self.panel_alive(pid, cx) {
                self.activate_dock_panel(pid, window, cx);
                return;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Tab open/close
    // -----------------------------------------------------------------------

    pub fn open_request_file(
        &mut self,
        node_id: usize,
        name: String,
        path: String,
        method: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.request_tab(node_id, cx).is_some() {
            self.reveal_request(node_id, window, cx);
            return;
        }
        if let Err(err) = self.mount_request_file(node_id, name.clone(), path, method, window, cx) {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                format!("Could not open {name}").into(),
                err.to_string().into(),
            );
            return;
        }
        self.reveal_request(node_id, window, cx);
        if let Some(playground) = self.request_tab(node_id, cx) {
            playground.update(cx, |pg, cx| pg.focus_url(window, cx));
        }
    }

    pub fn request_tab(&self, node_id: usize, cx: &App) -> Option<Entity<RequestPlayground>> {
        self.request_tabs
            .get(&node_id)
            .filter(|meta| self.panel_alive(meta.panel, cx))
            .map(|meta| meta.view.clone())
    }

    pub fn open_requests(&self) -> Vec<(usize, Entity<RequestPlayground>)> {
        self.request_tabs
            .iter()
            .map(|(id, meta)| (*id, meta.view.clone()))
            .collect()
    }

    fn unsaved_tabs(&self, entering: Option<&Path>, cx: &App) -> Vec<UnsavedTab> {
        let requests = self
            .request_tabs
            .values()
            .filter(|meta| {
                let request = meta.view.read(cx);
                request.is_dirty()
                    && !(saves_on_close(cx) && request.path().is_some())
                    && entering.is_none_or(|workspace| !request.stays_open_in(workspace))
            })
            .map(|meta| UnsavedTab::Request(meta.view.clone()));
        let environments = self
            .env_tabs
            .iter()
            .filter(|meta| meta.view.read(cx).is_dirty())
            .map(|meta| UnsavedTab::Environment(meta.view.clone()));
        let settings = self
            .settings_file
            .iter()
            .filter(|tab| self.panel_alive(tab.panel, cx) && tab.view.read(cx).is_dirty())
            .map(|tab| UnsavedTab::Settings(tab.view.clone()));
        let keymap = self
            .keymap_file
            .iter()
            .filter(|(panel, view)| self.panel_alive(*panel, cx) && view.read(cx).has_unsaved_changes(cx))
            .map(|(_, view)| UnsavedTab::Keymap(view.clone()));
        let mut tabs: Vec<UnsavedTab> = requests.chain(environments).chain(settings).chain(keymap).collect();
        tabs.sort_by_key(|tab| tab.label(cx));
        tabs
    }

    pub fn unsaved_names(&self, entering: Option<&Path>, cx: &App) -> Vec<SharedString> {
        self.unsaved_tabs(entering, cx)
            .iter()
            .map(|tab| tab.label(cx))
            .collect()
    }

    pub fn save_unsaved(
        &mut self,
        entering: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (untitled, named): (Vec<UnsavedTab>, Vec<UnsavedTab>) = self
            .unsaved_tabs(entering, cx)
            .into_iter()
            .partition(|tab| tab.needs_name(cx));
        for tab in named {
            tab.save(window, cx);
        }
        if let Some(UnsavedTab::Request(view)) = untitled.into_iter().next() {
            if let Some(panel) = self
                .request_tabs
                .values()
                .find(|meta| meta.view == view)
                .map(|meta| meta.panel)
            {
                self.activate_dock_panel(panel, window, cx);
            }
            view.update(cx, |request, cx| request.save(window, cx));
            return false;
        }
        self.unsaved_tabs(entering, cx).is_empty()
    }

    pub fn save_before_leaving(&self, cx: &mut App) {
        if !saves_on_close(cx) {
            return;
        }
        for meta in self.request_tabs.values() {
            let request = meta.view.read(cx);
            let content = request.current_content(cx);
            if let Some(path) = request.path().filter(|_| request.is_dirty()) {
                save_closing_request(Path::new(&path), &content, cx);
            }
        }
    }

    pub fn active_request_id(&self, cx: &App) -> Option<usize> {
        let panel = self.active_center_panel(cx)?;
        self.request_tabs
            .iter()
            .find(|(_, meta)| meta.panel == panel)
            .map(|(id, _)| *id)
    }

    pub fn shown_request_id(&self, cx: &App) -> Option<usize> {
        self.active_request_id(cx).or_else(|| {
            let test = self.active_stress_test(cx)?;
            self.request_tabs
                .iter()
                .find(|(_, meta)| {
                    let path = meta.view.read(cx).path();
                    test.read(cx).is_for(Some(&meta.view), path.as_deref())
                })
                .map(|(id, _)| *id)
        })
    }

    pub fn reveal_request(&mut self, node_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.request_tabs.get(&node_id).map(|meta| meta.panel) {
            self.nav_push(panel);
            self.activate_dock_panel(panel, window, cx);
        }
    }

    pub fn mount_request_file(
        &mut self,
        node_id: usize,
        name: String,
        path: String,
        method: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        let request = fs::request::read(Path::new(&path))?;
        if fs::format::is_newer(&request) {
            let version = fs::format::version_of(&request);
            ToastRoot::show_detail(
                cx,
                ToastVariant::Info,
                "Made by a newer Arc".into(),
                fs::format::too_new("request", version).into(),
            );
        }
        let shown = self.active_center_panel(cx);

        let playground = cx.new(|cx| RequestPlayground::new(window, cx));
        if method != "GET" {
            playground.update(cx, |pg, cx| {
                pg.set_method(&method, window, cx);
            });
        }
        playground.update(cx, |pg, cx| pg.set_tab_name(name, cx));
        self.watch_request(&playground, window, cx);
        playground.update(cx, |pg, cx| pg.load(window, cx, &request));
        playground.update(cx, |pg, _| pg.set_path(path.clone()));

        let pid = self.add_center_panel(playground.clone(), None, window, cx);
        self.request_tabs.insert(
            node_id,
            RequestTabMeta {
                panel: pid,
                view: playground,
            },
        );

        if let Some(shown) = shown {
            self.activate_dock_panel(shown, window, cx);
        }
        Ok(())
    }

    pub fn open_untitled_request(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        self.open_untitled_request_in(None, window, cx)
    }

    pub fn open_untitled_request_in(
        &mut self,
        target: Option<NodeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let node_id = next_id();
        let playground = cx.new(|cx| RequestPlayground::new(window, cx));
        playground.update(cx, |pg, cx| pg.set_tab_name("Untitled".to_string(), cx));
        self.watch_request(&playground, window, cx);
        let pid = self.add_center_panel(playground.clone(), target, window, cx);
        self.request_tabs.insert(
            node_id,
            RequestTabMeta {
                panel: pid,
                view: playground,
            },
        );
        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
        if let Some(meta) = self.request_tabs.get(&node_id) {
            meta.view.update(cx, |pg, cx| pg.focus_url(window, cx));
        }
        node_id
    }

    pub fn rename_request_tab(
        &mut self,
        node_id: usize,
        new_name: String,
        new_path: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(meta) = self.request_tabs.get(&node_id) {
            meta.view.update(cx, |pg, cx| {
                pg.rename_file(new_name, new_path, cx);
            });
        }
    }

    pub fn close_request(&mut self, node_id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(meta) = self.request_tabs.remove(&node_id) else {
            return;
        };
        if saves_on_close(cx) {
            let request = meta.view.read(cx);
            let content = request.current_content(cx);
            if let Some(path) = request.path().filter(|_| request.is_dirty()) {
                save_closing_request(Path::new(&path), &content, cx);
            }
        }
        let method = meta.view.read(cx).stored_method(cx);
        self.file_panel
            .update(cx, |pp, _| pp.set_node_method(node_id, &method));
        self.push_closed_tab(meta.view.read(cx).current_content(cx), meta.view.read(cx).path());
        self.drop_nav_panel(meta.panel);
        self.remove_center_panel(meta.view, window, cx);
    }

    /// Remember a closed request so ReopenClosedTab can restore it.
    /// Blank untitled tabs carry nothing worth restoring.
    fn push_closed_tab(&mut self, content: RequestFileContent, path: Option<String>) {
        if path.is_none() && content.url.is_empty() {
            return;
        }
        self.closed_tabs.push(ClosedTab { content, path });
        if self.closed_tabs.len() > 25 {
            self.closed_tabs.remove(0);
        }
    }

    /// Reopen the most recently closed request tab, if any.
    pub fn reopen_closed_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(closed) = self.closed_tabs.pop() else {
            return;
        };
        let node_id = self.open_untitled_request(window, cx);
        let Some(meta) = self.request_tabs.get(&node_id) else {
            return;
        };
        let content = serde_json::to_value(&closed.content).unwrap_or_default();
        let path = closed.path.clone();
        let name = closed.content.name.clone();
        meta.view.update(cx, |pg, cx| {
            pg.load(window, cx, &content);
            if let Some(path) = path {
                pg.set_path(path);
            }
            if !name.is_empty() {
                pg.set_tab_name(name, cx);
            }
        });
        self.match_files(cx);
    }

    /// Center tabs in strip (visual) order, tracked panels only.
    fn center_tabs_in_order(&self, cx: &App) -> Vec<PanelId> {
        let tracked: std::collections::HashSet<PanelId> = self
            .request_tabs
            .values()
            .map(|meta| meta.panel)
            .chain(self.env_tabs.iter().map(|meta| meta.panel))
            .chain(self.code_tabs.values().map(|meta| meta.panel))
            .chain(self.welcome_panel)
            .collect();
        let area = self.dock_area(cx);
        let area = area.read(cx);
        let Some(tree) = area.layout(DockPlacement::Center) else {
            return Vec::new();
        };
        let mut ordered = Vec::new();
        tree.root().walk(&mut |node| {
            if let gpui_kit::base::dock::PaneRef::Tabs { panels, .. } = node.kind() {
                ordered.extend(panels.iter().filter(|p| tracked.contains(p)).copied());
            }
        });
        ordered
    }

    /// The currently displayed center tab, if it is one we track.
    fn active_center_panel(&self, cx: &App) -> Option<PanelId> {
        let area = self.dock_area(cx);
        let area = area.read(cx);
        let tree = area.layout(DockPlacement::Center)?;
        let mut active = None;
        tree.root().walk(&mut |node| {
            if active.is_some() {
                return;
            }
            if let gpui_kit::base::dock::PaneRef::Tabs { panels, active_ix } = node.kind() {
                active = panels.get(active_ix).copied();
            }
        });
        active
    }

    /// Close the active center tab through the same registry route the strip
    /// × button uses, so the close hook runs all TabManager bookkeeping.
    pub fn open_tabs(&self, window: &mut Window, cx: &mut App) -> Vec<OpenTab> {
        let area = self.dock_area(cx);
        let registry = self.shell.read(cx).tab_registry();
        let active = self.active_center_panel(cx);
        let mut panels = Vec::new();
        if let Some(tree) = area.read(cx).layout(DockPlacement::Center) {
            tree.root().walk(&mut |node| {
                if let gpui_kit::base::dock::PaneRef::Tabs { panels: group, .. } = node.kind() {
                    panels.extend(group.iter().copied());
                }
            });
        }
        panels
            .into_iter()
            .filter_map(|panel| {
                let view = area.read(cx).panel(panel).cloned()?;
                if view.panel_name(cx) == crate::dock::tabs::KEEP_ALIVE_NAME {
                    return None;
                }
                Some(OpenTab {
                    label: registry.chrome(&view, window, cx).label,
                    in_front: active == Some(panel),
                    unsaved: !registry.can_close(&view, cx),
                    panel,
                })
            })
            .collect()
    }

    pub fn close_tab(this: &Entity<Self>, panel: PanelId, window: &mut Window, cx: &mut App) {
        let (area, registry) = this.read(cx).area_and_registry(cx);
        let Some(view) = area.read(cx).panel(panel).cloned() else {
            return;
        };
        let after: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(|_, _| {});
        crate::dock::tabs::close_asking(registry, view, area, after, window, cx);
    }

    pub fn close_active_tab(this: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let Some(panel) = this.read(cx).active_center_panel(cx) else {
            return;
        };
        let (area, registry) = this.read(cx).area_and_registry(cx);
        let Some(view) = area.read(cx).panel(panel).cloned() else {
            return;
        };
        let weak = this.downgrade();
        let after: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            let _ = weak.update(cx, |this, cx| this.focus_active_tab(window, cx));
        });
        crate::dock::tabs::close_asking(registry, view, area, after, window, cx);
    }

    fn area_and_registry(&self, cx: &App) -> (Entity<gpui_kit::base::dock::DockArea>, Rc<crate::dock::tabs::TabChromeRegistry>) {
        (self.dock_area(cx), self.shell.read(cx).tab_registry())
    }

    /// Activate the center tab at the given strip index, if there is one.
    pub fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.center_tabs_in_order(cx).get(index).copied() {
            self.nav_push(panel);
            self.activate_dock_panel(panel, window, cx);
            self.focus_active_tab(window, cx);
        }
    }

    /// Activate the tab after/before the current one, wrapping around.
    fn activate_neighbor(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ordered = self.center_tabs_in_order(cx);
        if ordered.is_empty() {
            return;
        }
        let current = self
            .active_center_panel(cx)
            .and_then(|panel| ordered.iter().position(|p| *p == panel))
            .unwrap_or(0);
        let neighbor = if next {
            (current + 1) % ordered.len()
        } else {
            (current + ordered.len() - 1) % ordered.len()
        };
        let panel = ordered[neighbor];
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
        self.focus_active_tab(window, cx);
    }

    pub fn activate_next_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_neighbor(true, window, cx);
    }

    pub fn activate_prev_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_neighbor(false, window, cx);
    }

    /// Focus whatever the active center tab shows: the URL input for
    /// requests, the view handle otherwise. Call after open/close/switch so
    /// keyboard input keeps working without an extra click.
    pub fn focus_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.active_center_panel(cx) else {
            return;
        };
        if let Some(meta) = self.request_tabs.values().find(|meta| meta.panel == panel) {
            meta.view.update(cx, |pg, cx| pg.focus_url(window, cx));
            return;
        }
        if let Some(meta) = self.env_tabs.iter().find(|meta| meta.panel == panel) {
            meta.view.update(cx, |view, cx| {
                let handle = view.focus_handle(cx);
                window.focus(&handle, cx);
            });
            return;
        }
        if let Some(meta) = self.code_tabs.values().find(|meta| meta.panel == panel) {
            meta.view.update(cx, |view, cx| {
                let handle = view.focus_handle(cx);
                window.focus(&handle, cx);
            });
            return;
        }
        if self.welcome_panel == Some(panel) {
            self.welcome.update(cx, |view, cx| {
                let handle = view.focus_handle(cx);
                window.focus(&handle, cx);
            });
        }
    }

    pub fn open_env_tab(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        for meta in &self.env_tabs {
            if self.panel_alive(meta.panel, cx) && meta.view.read(cx).name(cx) == name {
                let panel = meta.panel;
                self.nav_push(panel);
                self.activate_dock_panel(panel, window, cx);
                return;
            }
        }
        let playground = cx.new(|cx| EnvPlayground::new(name, window, cx));
        let pid = self.add_center_panel(playground.clone(), None, window, cx);
        self.env_tabs.push(EnvTabMeta {
            panel: pid,
            view: playground.clone(),
        });

        let env_panel = self.env_panel.clone();
        cx.subscribe_in(
            &playground,
            window,
            move |this: &mut Self, _, event, window, cx| match event {
                EnvPlaygroundEvent::Renamed { .. } => {
                    env_panel.update(cx, |panel, cx| panel.refresh(cx));
                    this.reload_variables(window, cx);
                    cx.notify();
                }
                EnvPlaygroundEvent::Saved => {
                    env_panel.update(cx, |panel, cx| panel.refresh(cx));
                    cx.notify();
                }
            },
        )
        .detach();

        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
    }

    pub fn open_folder_tab(
        &mut self,
        path: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = std::path::PathBuf::from(path);
        let closed: Vec<PanelId> = self
            .folder_tabs
            .iter()
            .map(|meta| meta.panel)
            .filter(|panel| !self.panel_alive(*panel, cx))
            .collect();
        self.folder_tabs.retain(|meta| !closed.contains(&meta.panel));
        if let Some(panel) = self
            .folder_tabs
            .iter()
            .find(|meta| meta.view.read(cx).path() == path.as_path())
            .map(|meta| meta.panel)
        {
            self.nav_push(panel);
            self.activate_dock_panel(panel, window, cx);
            return;
        }
        let view = cx.new(|cx| crate::folder_page::FolderPage::new(path, name, window, cx));
        cx.subscribe_in(&view, window, |this: &mut Self, _, event, window, cx| match event {
            crate::folder_page::FolderPageEvent::Saved => this.refresh_inherited(cx),
            crate::folder_page::FolderPageEvent::OpenFolder(path, name) => {
                this.open_folder_tab(path.to_string_lossy().into_owned(), name.clone(), window, cx)
            }
        })
        .detach();
        let panel = self.add_center_panel(view.clone(), None, window, cx);
        self.folder_tabs.push(FolderTabMeta { panel, view });
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn show_folder_auth(&mut self, path: String, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_folder_tab(path.clone(), name, window, cx);
        let page = self
            .folder_tabs
            .iter()
            .find(|meta| meta.view.read(cx).path() == Path::new(&path))
            .map(|meta| meta.view.clone());
        if let Some(page) = page {
            page.update(cx, |page, cx| page.reload(window, cx));
        }
        self.refresh_inherited(cx);
    }

    pub fn reload_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let requests: Vec<_> = self.request_tabs.values().map(|meta| meta.view.clone()).collect();
        for request in requests {
            request.update(cx, |request, cx| request.reload_variables(window, cx));
        }
        let folders: Vec<_> = self.folder_tabs.iter().map(|meta| meta.view.clone()).collect();
        for folder in folders {
            folder.update(cx, |page, cx| page.reload(window, cx));
        }
    }

    fn refresh_inherited(&mut self, cx: &mut Context<Self>) {
        for meta in &self.folder_tabs {
            meta.view.update(cx, |page, cx| page.refresh_inherited(cx));
        }
        for meta in self.request_tabs.values() {
            meta.view.update(cx, |request, cx| request.refresh_inherited(cx));
        }
    }

    pub fn open_code_tab(&mut self, window: &mut Window, node_id: usize, cx: &mut Context<Self>) {
        if let Some(meta) = self.code_tabs.get(&node_id) {
            if self.panel_alive(meta.panel, cx) {
                let panel = meta.panel;
                self.nav_push(panel);
                self.activate_dock_panel(panel, window, cx);
                return;
            }
        }
        let source = self.request_tabs.get(&node_id).map(|m| m.view.downgrade());
        let view = cx.new(|cx| CodeScreen::new(window, source, cx));
        let pid = self.add_center_panel(view.clone(), None, window, cx);

        self.code_tabs.insert(
            node_id,
            CodeTabMeta {
                panel: pid,
                view: view.clone(),
            },
        );

        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
    }

    pub fn open_code_tab_with_request(
        &mut self,
        node_id: usize,
        req: HttpRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(meta) = self.code_tabs.get(&node_id) {
            if self.panel_alive(meta.panel, cx) {
                let panel = meta.panel;
                self.nav_push(panel);
                self.activate_dock_panel(panel, window, cx);
                return;
            }
        }
        let view = cx.new(|cx| CodeScreen::new_with_request(req, window, cx));
        let pid = self.add_center_panel(view.clone(), None, window, cx);

        self.code_tabs
            .insert(node_id, CodeTabMeta { panel: pid, view });

        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
    }

    pub fn open_settings_file_tab(
        &mut self,
        client: WeakEntity<crate::ApiClient>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.settings_file.as_ref().map(|tab| tab.panel) {
            if self.panel_alive(panel, cx) {
                self.nav_push(panel);
                self.activate_dock_panel(panel, window, cx);
                return;
            }
        }

        let view = cx.new(|cx| SettingsFileScreen::new(client, window, cx));
        let pid = self.add_center_panel(view.clone(), None, window, cx);
        self.settings_file = Some(SettingsFileTab { panel: pid, view });

        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
    }

    pub fn open_keymap_editor_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.keymap_editor.clone().filter(|(panel, _)| self.panel_alive(*panel, cx));
        let (panel, editor) = open.unwrap_or_else(|| {
            let editor = cx.new(|cx| KeymapEditor::new(window, cx));
            let panel = self.add_center_panel(editor.clone(), None, window, cx);
            (panel, editor)
        });
        self.keymap_editor = Some((panel, editor.clone()));
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
        let search = editor.read(cx).search();
        search.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn open_keymap_file_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.keymap_file.clone().filter(|(panel, _)| self.panel_alive(*panel, cx));
        let (panel, view) = open.unwrap_or_else(|| {
            let view = cx.new(|cx| KeymapFileScreen::new(KeymapText::User, window, cx));
            let panel = self.add_center_panel(view.clone(), None, window, cx);
            (panel, view)
        });
        self.keymap_file = Some((panel, view));
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn open_default_keymap_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.default_keymap_panel.filter(|panel| self.panel_alive(*panel, cx));
        let panel = open.unwrap_or_else(|| {
            let view = cx.new(|cx| KeymapFileScreen::new(KeymapText::Default, window, cx));
            self.add_center_panel(view, None, window, cx)
        });
        self.default_keymap_panel = Some(panel);
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn open_agent_registry_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .agent_registry_panel
            .filter(|panel| self.panel_alive(*panel, cx));
        let panel = open.unwrap_or_else(|| {
            let page = cx.new(|cx| crate::agent::RegistryPage::new(window, cx));
            self.add_center_panel(page, None, window, cx)
        });
        self.agent_registry_panel = Some(panel);
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn open_whats_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .whats_new_panel
            .filter(|panel| self.panel_alive(*panel, cx));
        let panel = open.unwrap_or_else(|| {
            let page = cx.new(WhatsNewPage::new);
            self.add_center_panel(page, None, window, cx)
        });
        self.whats_new_panel = Some(panel);
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn open_diff_tab(&mut self, target: DiffTarget, open: OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        let open_tab = self.diff_tab.clone().filter(|(panel, _)| self.panel_alive(*panel, cx));
        let panel = match open_tab {
            Some((panel, page)) => {
                page.update(cx, |page, cx| page.show(target, open, cx));
                panel
            }
            None => {
                let page = cx.new(|cx| DiffPage::new(target, open, window, cx));
                let panel = self.add_center_panel(page.clone(), None, window, cx);
                self.diff_tab = Some((panel, page));
                panel
            }
        };
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn open_cookies_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .cookies_panel
            .filter(|panel| self.panel_alive(*panel, cx));
        let panel = open.unwrap_or_else(|| {
            let page = cx.new(crate::cookies::CookiesPage::new);
            self.add_center_panel(page, None, window, cx)
        });
        self.cookies_panel = Some(panel);
        self.nav_push(panel);
        self.activate_dock_panel(panel, window, cx);
    }

    pub fn env_tab(&self, name: &str, cx: &App) -> Option<Entity<EnvPlayground>> {
        self.env_tabs
            .iter()
            .find(|meta| self.panel_alive(meta.panel, cx) && meta.view.read(cx).name(cx) == name)
            .map(|meta| meta.view.clone())
    }

    pub fn close_env_tab_by_name(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self
            .env_tabs
            .iter()
            .enumerate()
            .find(|(_, meta)| {
                self.panel_alive(meta.panel, cx) && meta.view.read(cx).name(cx) == name
            })
            .map(|(ix, _)| ix);
        if let Some(ix) = found {
            let meta = self.env_tabs.remove(ix);
            self.remove_center_panel(meta.view, window, cx);
        }
    }

    pub fn add_stress_test_tab(
        &mut self,
        path: String,
        node_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self
            .request_tabs
            .values()
            .find(|meta| meta.view.read(cx).path().as_deref() == Some(path.as_str()))
            .map(|meta| meta.view.downgrade());
        self.mount_stress_test(source, path, node_name, window, cx);
    }

    fn mount_stress_test(
        &mut self,
        source: Option<WeakEntity<RequestPlayground>>,
        path: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<StressTesting> {
        let view = cx.new(|cx| StressTesting::new(source, path, name, window, cx));
        self.stress_tests.retain(|test| test.upgrade().is_some());
        self.stress_tests.push(view.downgrade());
        let pid = self.add_center_panel(view.clone(), None, window, cx);
        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
        view
    }

    pub fn open_stress_test(
        &mut self,
        request: &Entity<RequestPlayground>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<StressTesting> {
        let path = request.read(cx).path();
        if let Some(test) = self.stress_test_of(Some(request), path.as_deref(), cx) {
            let pid = PanelId::from(test.entity_id());
            self.nav_push(pid);
            self.activate_dock_panel(pid, window, cx);
            return test;
        }
        let name = request.read(cx).tab_label(cx).to_string();
        self.mount_stress_test(
            Some(request.downgrade()),
            path.unwrap_or_default(),
            name,
            window,
            cx,
        )
    }

    pub fn stress_tests(&self, cx: &App) -> Vec<Entity<StressTesting>> {
        self.stress_tests
            .iter()
            .rev()
            .filter_map(WeakEntity::upgrade)
            .filter(|test| self.panel_alive(PanelId::from(test.entity_id()), cx))
            .collect()
    }

    pub fn stress_test_of(
        &self,
        request: Option<&Entity<RequestPlayground>>,
        path: Option<&str>,
        cx: &App,
    ) -> Option<Entity<StressTesting>> {
        self.stress_tests(cx)
            .into_iter()
            .find(|test| test.read(cx).is_for(request, path))
    }

    pub fn active_stress_test(&self, cx: &App) -> Option<Entity<StressTesting>> {
        let panel = self.active_center_panel(cx)?;
        self.stress_tests(cx)
            .into_iter()
            .find(|test| PanelId::from(test.entity_id()) == panel)
    }

    pub fn open_welcome_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.welcome.update(cx, |welcome, cx| welcome.refresh(cx));
        if let Some(pid) = self.welcome_panel {
            if self.panel_alive(pid, cx) {
                self.nav_push(pid);
                self.activate_dock_panel(pid, window, cx);
                return;
            }
        }
        let pid = self.add_center_panel(self.welcome.clone(), None, window, cx);
        self.welcome_panel = Some(pid);
        self.nav_push(pid);
        self.activate_dock_panel(pid, window, cx);
    }

    pub fn enter_workspace(
        &mut self,
        workspace: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Untrack first: programmatic removals must NOT fire close effects.
        let (staying, leaving): (HashMap<_, _>, HashMap<_, _>) =
            std::mem::take(&mut self.request_tabs)
                .into_iter()
                .partition(|(_, meta)| meta.view.read(cx).stays_open_in(workspace));
        self.request_tabs = staying;
        if saves_on_close(cx) {
            for meta in leaving.values() {
                let request = meta.view.read(cx);
                let content = request.current_content(cx);
                if let Some(path) = request.path().filter(|_| request.is_dirty()) {
                    save_closing_request(Path::new(&path), &content, cx);
                }
            }
        }
        let envs: Vec<EnvTabMeta> = std::mem::take(&mut self.env_tabs);
        let welcome = self.welcome_panel.take();
        self.tab_nav.clear();
        self.tab_nav_ix = 0;
        let area = self.dock_area(cx);
        area.update(cx, |area, cx| {
            for meta in leaving.into_values() {
                area.remove_panel(meta.view, window, cx);
            }
            for meta in envs {
                area.remove_panel(meta.view, window, cx);
            }
        });
        if welcome.is_some() {
            let welcome = self.welcome.clone();
            area.update(cx, |area, cx| {
                area.remove_panel(welcome, window, cx);
            });
        }
        cx.notify();
    }

    // -----------------------------------------------------------------------
    // Close hook (registry → handle_panel_closed)
    // -----------------------------------------------------------------------

    pub fn install_close_hook(&mut self, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let hook: crate::dock::tabs::CloseHook = std::rc::Rc::new(move |panel, cx| {
            weak.update(cx, |this, cx| this.handle_panel_closed(panel, cx))
                .ok();
        });
        self.shell
            .read(cx)
            .tab_registry()
            .set_close_hook(Some(hook));
    }

    fn handle_panel_closed(&mut self, panel: PanelId, cx: &mut App) {
        let found = self
            .request_tabs
            .iter()
            .find(|(_, meta)| meta.panel == panel)
            .map(|(id, _)| *id);
        if let Some(node_id) = found {
            if let Some(meta) = self.request_tabs.remove(&node_id) {
                if saves_on_close(cx) {
                    let request = meta.view.read(cx);
                    let content = request.current_content(cx);
                    if let Some(path) = request.path().filter(|_| request.is_dirty()) {
                        save_closing_request(Path::new(&path), &content, cx);
                    }
                }
                self.push_closed_tab(
                    meta.view.read(cx).current_content(cx),
                    meta.view.read(cx).path(),
                );
                let method = meta.view.read(cx).stored_method(cx);
                self.file_panel
                    .update(cx, |pp, _| pp.set_node_method(node_id, &method));
            }
        }
        if let Some(ix) = self.env_tabs.iter().position(|meta| meta.panel == panel) {
            self.env_tabs.remove(ix);
        }
        self.folder_tabs.retain(|meta| meta.panel != panel);
        if self.welcome_panel == Some(panel) {
            self.welcome_panel = None;
        }
        self.drop_nav_panel(panel);
    }

    // -----------------------------------------------------------------------
    // Response aux slot
    // -----------------------------------------------------------------------

    pub fn active_savable(&self, cx: &App) -> Option<SavableTab> {
        let panel = self.active_center_panel(cx)?;
        let environment = || self.env_tabs.iter().find(|meta| meta.panel == panel);
        let settings = || self.settings_file.as_ref().filter(|tab| tab.panel == panel);
        let keymap = || self.keymap_file.as_ref().filter(|(open, _)| *open == panel);
        self.active_request(cx)
            .map(SavableTab::Request)
            .or_else(|| environment().map(|meta| SavableTab::Environment(meta.view.clone())))
            .or_else(|| settings().map(|tab| SavableTab::SettingsFile(tab.view.clone())))
            .or_else(|| keymap().map(|(_, view)| SavableTab::KeymapFile(view.clone())))
    }

    pub fn active_request(&self, cx: &App) -> Option<Entity<RequestPlayground>> {
        let panel = self.active_center_panel(cx)?;
        self.request_tabs
            .values()
            .find(|meta| meta.panel == panel)
            .map(|meta| meta.view.clone())
    }

    pub fn shell(&self) -> &Entity<DockShell> {
        &self.shell
    }

    pub fn active_response(&self, cx: &App) -> Option<Entity<ResponsePanel>> {
        let panel = self.active_center_panel(cx)?;
        self.request_tabs
            .values()
            .find(|meta| meta.panel == panel)
            .map(|meta| meta.view.read(cx).response_panel())
    }

    fn watch_request(
        &mut self,
        playground: &Entity<RequestPlayground>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.watch_response(playground, cx);
        cx.subscribe_in(playground, window, |this, playground, event, window, cx| {
            let Some(node_id) = this.request_id(playground) else {
                return;
            };
            match event {
                RequestPlaygroundEvent::MethodChanged(method) => this
                    .file_panel
                    .update(cx, |files, _| files.set_node_method(node_id, method)),
                RequestPlaygroundEvent::CopyAsCode => this.open_code_tab(window, node_id, cx),
                RequestPlaygroundEvent::StressTest => {
                    let request = playground.read(cx);
                    if let Some(path) = request.path() {
                        let name = request.name();
                        this.add_stress_test_tab(path, name, window, cx);
                    }
                }
                RequestPlaygroundEvent::NameNeeded => {
                    cx.emit(TabManagerEvent::NameNeeded(playground.clone()));
                }
                RequestPlaygroundEvent::ResponsePanelOpened => {}
                RequestPlaygroundEvent::OpenFolder(path, name) => {
                    this.open_folder_tab(path.to_string_lossy().into_owned(), name.clone(), window, cx)
                }
            }
        })
        .detach();
    }

    fn request_id(&self, playground: &Entity<RequestPlayground>) -> Option<usize> {
        self.request_tabs
            .iter()
            .find(|(_, meta)| meta.view == *playground)
            .map(|(id, _)| *id)
    }

    pub fn match_files(&mut self, cx: &mut Context<Self>) {
        let files: HashMap<PathBuf, usize> = self
            .file_panel
            .read(cx)
            .snapshot()
            .nodes
            .values()
            .filter(|node| node.is_file)
            .map(|node| (PathBuf::from(&node.path), node.id))
            .collect();
        for (tab_id, meta) in std::mem::take(&mut self.request_tabs) {
            let file_id = meta
                .view
                .read(cx)
                .path()
                .and_then(|path| files.get(Path::new(&path)).copied())
                .filter(|id| !self.request_tabs.contains_key(id))
                .unwrap_or(tab_id);
            if let Some(code) = self.code_tabs.remove(&tab_id) {
                self.code_tabs.insert(file_id, code);
            }
            self.request_tabs.insert(file_id, meta);
        }
        cx.notify();
    }

    fn watch_response(&mut self, playground: &Entity<RequestPlayground>, cx: &mut Context<Self>) {
        let response = playground.read(cx).response_panel();
        cx.observe(&response, |this, _, cx| {
            this.sync_response_aux(cx);
            cx.notify();
        })
        .detach();
    }

    pub fn sync_response_aux(&mut self, cx: &mut Context<Self>) {
        let target = self
            .active_response(cx)
            .filter(|panel| panel.read(cx).is_shown());
        let unchanged = match (&target, &self.mounted_response) {
            (Some(next), Some(current)) => next.entity_id() == current.entity_id(),
            (None, None) => true,
            _ => false,
        };
        if !unchanged {
            self.mounted_response = target.clone();
            let view = target.map(|panel| -> AnyView { panel.into() });
            self.shell.update(cx, |shell, cx| {
                shell.set_aux_named("response", "Response", view, cx);
            });
            return;
        }
        if target.is_some() && !self.shell.read(cx).aux_visible() {
            self.shell.update(cx, |shell, cx| shell.toggle_aux(cx));
        }
    }

    // -----------------------------------------------------------------------
    // Event subscriptions
    // -----------------------------------------------------------------------

    /// Subscribe to panel/dock events that drive tab lifecycle.
    pub fn subscribe_dock_events(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let area = self.dock_area(cx);
        cx.subscribe(&area, |this: &mut Self, _, event: &DockEvent, cx| {
            if matches!(event, DockEvent::LayoutChanged) {
                if let Some(panel) = this.active_center_panel(cx) {
                    this.nav_push(panel);
                }
                this.sync_response_aux(cx);
                cx.notify();
            }
        })
        .detach();

        let file_panel = self.file_panel.clone();
        cx.subscribe_in(
            &file_panel,
            window,
            |this: &mut Self, _, event, window, cx| match event {
                crate::file_panel::FilePanelEvent::FileActivated {
                    node_id,
                    name,
                    path,
                    method,
                } => {
                    this.file_panel.update(cx, |pp, cx| {
                        pp.set_active_node(Some(*node_id), cx);
                    });
                    this.open_request_file(
                        *node_id,
                        name.clone(),
                        path.clone(),
                        method.clone(),
                        window,
                        cx,
                    );
                }
                crate::file_panel::FilePanelEvent::FileRenamed {
                    node_id,
                    new_name,
                    new_path,
                } => {
                    this.rename_request_tab(*node_id, new_name.clone(), new_path.clone(), cx);
                }
                crate::file_panel::FilePanelEvent::FileDeleted { node_id, .. }
                | crate::file_panel::FilePanelEvent::FileTrashed { node_id, .. } => {
                    this.close_request(*node_id, window, cx);
                }
                crate::file_panel::FilePanelEvent::Relocated { from, to } => {
                    for meta in &this.folder_tabs {
                        meta.view.update(cx, |page, cx| page.follow_move(from, to, cx));
                    }
                    this.refresh_inherited(cx);
                }
                crate::file_panel::FilePanelEvent::FolderSettings { path, name } => {
                    this.open_folder_tab(path.clone(), name.clone(), window, cx);
                }
                crate::file_panel::FilePanelEvent::StressTestPlayground {
                    path,
                    node_name,
                } => {
                    this.add_stress_test_tab(path.clone(), node_name.clone(), window, cx);
                }
                crate::file_panel::FilePanelEvent::CopyAsCurl { path } => {
                    let content: RequestFileContent = fs::workspace::with_folders(
                        fs::request::load(Path::new(path)),
                        Some(Path::new(path)),
                    );
                    let snippet = crate::code_gen::CodeScreen::to_curl(
                        &fs::workspace::with_jar_cookies(fs::variables::request_for(&content, Some(Path::new(path)))),
                    );
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(snippet));
                    crate::toast::root::ToastRoot::show(
                        cx,
                        crate::toast::view::ToastVariant::Success,
                        "Copied as cURL".into(),
                    );
                }
                crate::file_panel::FilePanelEvent::CopyAsCode { node_id, path } => {
                    let content: RequestFileContent = fs::workspace::with_folders(
                        fs::request::load(Path::new(path)),
                        Some(Path::new(path)),
                    );
                    let req = fs::workspace::with_jar_cookies(fs::variables::request_for(&content, Some(Path::new(path))));
                    this.open_code_tab_with_request(*node_id, req, window, cx);
                }
                crate::file_panel::FilePanelEvent::Import(_) => {}
            },
        )
        .detach();

        let env_panel = self.env_panel.clone();
        cx.subscribe_in(
            &env_panel,
            window,
            |this: &mut Self, _, event, window, cx| match event {
                crate::env::EnvPanelEvent::EnvActivated { name } => {
                    this.reload_variables(window, cx);
                    this.open_env_tab(name.clone(), window, cx);
                }
                crate::env::EnvPanelEvent::EnvDeleted { name } => {
                    this.close_env_tab_by_name(name, window, cx);
                    this.reload_variables(window, cx);
                }
            },
        )
        .detach();


    }

    // -----------------------------------------------------------------------
    // Bootstrap
    // -----------------------------------------------------------------------

    pub fn seed_empty_center(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = cx.new(EmptyTab::new);
        self.shell.clone().update(cx, |shell, cx| {
            shell.set_center(DockLayout::tabs().panel(empty).active_index(0), window, cx);
        });
    }
}

fn saves_on_close(cx: &App) -> bool {
    AppSettings::global(cx)
        .playground
        .request_playground
        .save_on_close
}

fn save_closing_request(path: &Path, content: &RequestFileContent, cx: &mut App) {
    if !path.exists() {
        return;
    }
    if let Err(err) = fs::request::write(path, content) {
        ToastRoot::show_detail(
            cx,
            ToastVariant::Error,
            "Could not save request on close".into(),
            err.to_string().into(),
        );
    }
}
