#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "2048"]
mod actions;
mod agent;
pub mod assets;
mod auth;
mod body;
mod code_gen;
mod command_palette;
mod commands;
mod curl;
mod dock;
mod env;
mod file_panel;
mod footer;
mod git;
mod git_panel;
pub mod fs;
mod headers;
mod http;
mod id;
mod import;
mod background_window;
#[cfg(debug_assertions)]
mod drive;
mod keymap;
mod leaving;
mod overlay;
mod pasted_rows;
mod cookies;
mod folder_page;
mod playground;
mod request_settings;
mod query_params;
mod response;
mod settings;
mod stress;
mod system_specs;
mod table_paste;
mod tab_manager;
mod theme;
mod theme_choice;
mod threads;
mod titlebar;
mod toast;
mod ui;
mod variables;
mod update;
mod welcome;
mod workspace_flow;
use std::path::Path;
use std::rc::Rc;

use crate::actions::arc::{
    CheckForUpdates, CopySettings, CreateWorkspace, DockAgentPanelLeft, DockAgentPanelRight, DockResponseBottom, DockResponseRight, DockEnvPanelLeft, DockEnvPanelRight, DockGitPanelLeft, DockGitPanelRight, DockSidebarLeft, DockSidebarRight,
    OpenDefaultKeymap, OpenKeymap, OpenKeymapFile, OpenSettings, OpenSettingsFile, OpenWorkspace, QuitArc, RestartToUpdate, ShowWelcome, ShowWhatsNew, SwitchWorkspace, ThemeChange, ToggleAgentPanel, ToggleEnvPanel, ToggleGitPanel,
    ToggleFilePanel, ToggleResponse, ToggleThreads,
};
use crate::tab_manager::actions::{
    ActivateTab, CloseTab, GoBack, GoForward, NewRequestTab, NextTab, PrevTab, ReopenClosedTab,
};
use crate::actions::agent::{AllowAlways, AllowOnce, OpenAgentRegistry, Reject, UseAgent};
use crate::leaving::Leaving;
use crate::agent::{AgentPanel, AgentPanelEvent, ChoiceKind, PastThread};
use crate::assets::Assets;
use crate::dock::shell::{DockShell, DockShellEvent, FixedPanel, Side};
use crate::dock::tabs::TabChromeRegistry;
use crate::footer::{Footer, FooterEvent};

use crate::file_panel::FilePanel;
use crate::response::ResponsePanel;
use crate::settings::{AppSettings, ResponseDock, SidebarDock};
use crate::settings::SettingsWindow;
use crate::tab_manager::{SavableTab, TabManager, TabManagerEvent};
use gpui_kit::component::button::Button;
use crate::ui::GhostButton as _;
use crate::threads::{ThreadsEvent, ThreadsSidebar};
use crate::titlebar::{TitleBarEvent, TitleBarView};
use crate::welcome::welcome::WelcomeScreen;

use gpui_kit::component::command::CommandState;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::{Theme, *};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Stable ids for the two fixed sidebar panels. Kept as named constants so the
/// shell is addressed by symbol rather than scattered string literals.
const FILE_PANEL_ID: &str = "file-panel";
const ENV_PANEL_ID: &str = "environment-panel";
const GIT_PANEL_ID: &str = "git-panel";
const AGENT_PANEL_ID: &str = "agent-panel";
const THREADS_WIDTH: Pixels = px(300.);
const THREADS_WIDTH_RANGE: std::ops::Range<Pixels> = px(220.)..px(480.);

fn side_for(dock: SidebarDock) -> Side {
    match dock {
        SidebarDock::Left => Side::Left,
        SidebarDock::Right => Side::Right,
    }
}

pub struct ApiClient {
    file_panel: Entity<file_panel::FilePanel>,
    footer: Entity<Footer>,
    env_panel: Entity<env::EnvPanel>,
    git_panel: Entity<git_panel::GitPanel>,
    agent_panel: Entity<AgentPanel>,
    threads: Entity<ThreadsSidebar>,
    threads_layout: Entity<ResizableState>,
    threads_shown_before: bool,
    pending_thread: Option<PastThread>,
    shell: Entity<DockShell>,
    focus_handle: FocusHandle,
    tab_manager: Entity<TabManager>,
    titlebar: Entity<TitleBarView>,
    settings_window: Option<(WeakEntity<SettingsWindow>, AnyWindowHandle)>,
    theme: Entity<CommandState>,
    command_palette: Entity<CommandState>,
}

impl ApiClient {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let file_panel = cx.new(|cx| FilePanel::new(window, cx));
        let env_panel = cx.new(|cx| env::EnvPanel::new(window, cx));
        let git_panel = cx.new(|cx| git_panel::GitPanel::new(window, cx));
        cx.subscribe_in(&file_panel, window, |this: &mut Self, _, event, window, cx| {
            if let file_panel::FilePanelEvent::Import(paths) = event {
                this.import_targets().import(paths.clone(), window, cx);
            }
        })
        .detach();

        let workspace_palette = cx.new(|cx| CommandState::new(window, cx));
        let env_palette = cx.new(|cx| CommandState::new(window, cx));

        let mut registry = TabChromeRegistry::new();
        registry.register::<crate::playground::RequestPlayground>("request");
        registry.register::<crate::env::EnvPlayground>("env");
        registry.register::<crate::stress::StressTesting>("stress");
        registry.register::<crate::welcome::welcome::WelcomeScreen>("welcome");
        registry.register::<crate::code_gen::CodeScreen>("code");
        registry.register::<crate::settings::SettingsFileScreen>("settings-file");
        registry.register::<crate::agent::RegistryPage>("agent-registry");
        registry.register::<crate::update::WhatsNewPage>("whats-new");
        registry.register::<crate::folder_page::FolderPage>("folder-settings");
        registry.register::<crate::cookies::CookiesPage>("cookies");
        registry.register::<crate::git_panel::DiffPage>("git-diff");
        registry.register::<crate::keymap::editor::KeymapEditor>("keymap-editor");
        registry.register::<crate::keymap::file_screen::KeymapFileScreen>("keymap-file");
        registry.register::<crate::keymap::file_screen::KeymapFileScreen>("default-keymap");
        let shell = cx.new(|cx| DockShell::new(window, cx, Rc::new(registry), None));
        let footer = cx.new(|cx| Footer::new(window, cx));
        let welcome = cx.new(|cx| WelcomeScreen::new(window, cx));

        let theme_switcher = cx.new(|cx| CommandState::new(window, cx));
        let command_palette = cx.new(|cx| CommandState::new(window, cx));

        let tab_manager = cx.new(|_| {
            TabManager::new(
                shell.clone(),
                file_panel.clone(),
                env_panel.clone(),
                welcome,
            )
        });

        let agent_panel = cx.new(|cx| {
            AgentPanel::new(
                tab_manager.clone(),
                file_panel.clone(),
                env_panel.clone(),
                window,
                cx,
            )
        });

        let titlebar =
            cx.new(|cx| TitleBarView::new(workspace_palette, env_palette, env_panel.clone(), cx));

        let toast_root = cx.new(|_| toast::ToastRoot::new());
        cx.set_global(toast::GlobalToastRoot(toast_root));
        if let Some(detail) = SETTINGS_LOAD_ERROR.with(|e| e.borrow_mut().take()) {
            toast::root::ToastRoot::show_action(
                cx,
                toast::view::ToastVariant::Error,
                "Invalid user settings file".into(),
                detail.into(),
                toast::view::ToastAction::OpenSettings,
            );
        }
        let overlay_root = cx.new(|_| overlay::OverlayRoot::new());
        cx.set_global(overlay::GlobalOverlayRoot(overlay_root));
        ui::ContextMenuLayer::init(cx);

        let threads = cx.new(|cx| ThreadsSidebar::new(agent_panel.clone(), window, cx));
        let focus_handle = cx.focus_handle();
        let this = Self {
            focus_handle,
            file_panel,
            footer,
            env_panel,
            git_panel,
            agent_panel,
            threads,
            threads_layout: cx.new(|_| ResizableState::default()),
            threads_shown_before: false,
            pending_thread: None,
            shell,
            tab_manager,
            titlebar,
            settings_window: None,
            theme: theme_switcher,
            command_palette,
        };

        // Fixed side panels follow the saved dock settings. Both start
        // closed, matching the old sidebar defaults.
        let fp_dock = AppSettings::global(cx).panel.file_panel.sidebar_dock;
        let ep_dock = AppSettings::global(cx).panel.env_panel.sidebar_dock;
        let agent_dock = AppSettings::global(cx).panel.agent_panel.sidebar_dock;
        let git_dock = AppSettings::global(cx).panel.git_panel.sidebar_dock;
        let widths = panel_widths(&AppSettings::global(cx).panel);
        this.shell.update(cx, |shell, cx| {
            shell.set_panel(
                side_for(fp_dock),
                FixedPanel::new(FILE_PANEL_ID, "Files", this.file_panel.clone().into()).width(widths[0].1),
                cx,
            );
            shell.set_panel(
                side_for(ep_dock),
                FixedPanel::new(ENV_PANEL_ID, "Environments", this.env_panel.clone().into()).width(widths[1].1),
                cx,
            );
            shell.set_panel(
                side_for(agent_dock),
                FixedPanel::new(AGENT_PANEL_ID, "Agent", this.agent_panel.clone().into()).width(widths[2].1),
                cx,
            );
            shell.set_panel_open(AGENT_PANEL_ID, false, cx);
            shell.set_panel_open(FILE_PANEL_ID, false, cx);
            shell.set_panel(
                side_for(git_dock),
                FixedPanel::new(GIT_PANEL_ID, "Git", this.git_panel.clone().into()).width(widths[3].1),
                cx,
            );
            shell.set_panel_open(ENV_PANEL_ID, false, cx);
            shell.set_panel_open(GIT_PANEL_ID, false, cx);
        });

        this
    }

    /// Install the strip [+] action. Deferred until the entity exists so
    /// the closure can upgrade a weak handle and route through the tracked
    /// tab helpers (dedup/activate stay correct for +-created tabs).
    pub fn install_add_tab(&mut self, cx: &mut Context<Self>) {
        use crate::dock::skin::AddTabAction;
        let weak = cx.weak_entity();
        let action: AddTabAction = std::rc::Rc::new(move |_area, target, window, cx| {
            weak.update(cx, |this, cx| {
                this.tab_manager.update(cx, |tabs, cx| {
                    tabs.open_untitled_request_in(target, window, cx);
                });
            })
            .ok();
        });
        self.shell.update(cx, |shell, cx| {
            shell.set_add_tab(Some(action), cx);
        });
        self.install_history_arrows(cx);
    }

    fn install_history_arrows(&mut self, cx: &mut Context<Self>) {
        let tabs = self.tab_manager.downgrade();
        let arrows: crate::dock::skin::BarSlotFn = Rc::new(move |_window, cx| {
            let tabs = tabs.upgrade()?;
            let back = tabs.read(cx).can_go_back(cx);
            let forward = tabs.read(cx).can_go_forward(cx);
            Some(
                h_flex()
                    .px_1()
                    .gap_0p5()
                    .child(history_arrow("tabs-go-back", IconName::ArrowLeft, "Go Back", &GoBack, back, cx))
                    .child(history_arrow("tabs-go-forward", IconName::ArrowRight, "Go Forward", &GoForward, forward, cx))
                    .into_any_element(),
            )
        });
        self.shell.update(cx, |shell, cx| {
            shell.set_bar_prefix(Some(arrows), cx);
        });
    }

    fn init(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let updater = crate::update::Updater::global(cx);
        cx.observe(&updater, |_, _, cx| cx.notify()).detach();
        cx.on_focus_lost(window, |this, window, cx| {
            window.focus(&this.focus_handle, cx);
        })
        .detach();
        theme_choice::follow_system(cx);
        cx.observe_window_appearance(window, |_, _, cx| theme_choice::follow_system(cx))
            .detach();
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                crate::keymap::recheck(cx);
            }
        })
        .detach();
        self.tab_manager.update(cx, |tabs, cx| {
            tabs.seed_empty_center(window, cx);
            tabs.install_close_hook(cx);
            tabs.subscribe_dock_events(window, cx);
            tabs.focus_active_tab(window, cx);
        });
        if self.tab_manager.read(cx).active_request(cx).is_none() {
            self.focus_handle.focus(window, cx);
        }
        cx.subscribe_in(
            &self.titlebar,
            window,
            |this: &mut Self, _, event: &TitleBarEvent, window, cx| match event {
                TitleBarEvent::WorkspaceSwitched { name, path } => {
                    this.on_workspace_switched(name.clone(), path.clone(), window, cx);
                }
                TitleBarEvent::SwitchRequested(name) => {
                    this.request_switch(name.clone(), window, cx);
                }
                TitleBarEvent::CreateRequested(name) => {
                    this.request_create(name.clone(), window, cx);
                }
                TitleBarEvent::WorkspaceCreated => this.start_first_request(window, cx),
                TitleBarEvent::MainWindowClosing => this.leave(Leaving::Quitting, window, cx),
            },
        )
        .detach();
        self.sync_footer_from_shell(cx);
        cx.subscribe_in(
            &self.tab_manager,
            window,
            |this: &mut Self, _, TabManagerEvent::NameNeeded(request), window, cx| {
                this.ask_request_name(request.clone(), window, cx);
            },
        )
        .detach();
        // Mirror response state into the footer whenever the response changes.
        cx.observe(&self.tab_manager, |this, _, cx| {
            this.sync_footer_from_shell(cx);
        })
        .detach();
        let shell = self.shell.clone();
        cx.subscribe_in(
            &shell,
            window,
            |this: &mut Self, _, event: &DockShellEvent, _, cx| {
                if matches!(event, DockShellEvent::CenterTouched) {
                    this.agent_panel
                        .update(cx, |agent, cx| agent.stop_following(cx));
                    return;
                }
                this.tab_manager
                    .update(cx, |tabs, cx| tabs.sync_response_aux(cx));
                this.sync_footer_from_shell(cx);
                cx.notify();
            },
        )
        .detach();
        cx.subscribe_in(
            &self.agent_panel,
            window,
            |this: &mut Self, _, event: &AgentPanelEvent, window, cx| match event {
                AgentPanelEvent::NeedsAnswer => this.show_agent_panel(window, cx),
                AgentPanelEvent::ToggleZoom => this
                    .shell
                    .update(cx, |shell, cx| shell.toggle_zoom(AGENT_PANEL_ID, cx)),
            },
        )
        .detach();
        cx.subscribe_in(
            &self.threads,
            window,
            |this: &mut Self, _, event: &ThreadsEvent, window, cx| match event {
                ThreadsEvent::OpenThread(thread) => this.open_thread(thread.clone(), window, cx),
                ThreadsEvent::NewThread => {
                    this.show_agent_panel(window, cx);
                    this.agent_panel
                        .update(cx, |agent, cx| agent.new_default_thread(window, cx));
                }
                ThreadsEvent::ChooseWorkspace => this
                    .titlebar
                    .update(cx, |titlebar, cx| titlebar.open_workspace_picker(window, cx)),
                ThreadsEvent::Close => this.toggle_threads(window, cx),
            },
        )
        .detach();
        self.start_walkdir(window, cx);
        self.footer_event_handler(window, cx);
        self.git_panel_event_handler(window, cx);
        self.init_footer_state(cx);
    }

    fn sync_footer_from_shell(&mut self, cx: &mut Context<Self>) {
        let vis = self.shell.read(cx).visibility(FILE_PANEL_ID, ENV_PANEL_ID);
        let agent_open = self.shell.read(cx).is_panel_open(AGENT_PANEL_ID);
        let git_open = self.shell.read(cx).is_panel_open(GIT_PANEL_ID);
        let has_request_tab = self.tab_manager.read(cx).active_response(cx).is_some();
        self.footer.update(cx, |f, cx| {
            f.set_file_panel_collapsed(!vis.left_open, cx);
            f.set_env_panel_collapsed(!vis.right_open, cx);
            f.set_response_collapsed(!vis.aux_visible, cx);
            f.set_agent_panel_open(agent_open, cx);
            f.set_git_panel_open(git_open, cx);
            f.set_show_toggle(has_request_tab, cx);
        });
    }

    fn init_footer_state(&mut self, cx: &mut Context<Self>) {
        let fp_dock = AppSettings::global(cx).panel.file_panel.sidebar_dock;
        let ep_dock = AppSettings::global(cx).panel.env_panel.sidebar_dock;
        let agent_dock = AppSettings::global(cx).panel.agent_panel.sidebar_dock;
        self.footer
            .update(cx, |f, cx| f.set_file_panel_dock(fp_dock, cx));
        self.footer
            .update(cx, |f, cx| f.set_env_panel_dock(ep_dock, cx));
        self.footer
            .update(cx, |f, cx| f.set_agent_panel_dock(agent_dock, cx));
        let git_dock = AppSettings::global(cx).panel.git_panel.sidebar_dock;
        self.footer
            .update(cx, |f, cx| f.set_git_panel_dock(git_dock, cx));
        let response_dock = AppSettings::global(cx).playground.request_playground.response_dock;
        self.place_response(response_dock, cx);
    }

    fn place_response(&mut self, dock: ResponseDock, cx: &mut Context<Self>) {
        self.footer
            .update(cx, |f, cx| f.set_response_dock(dock, cx));
        self.shell
            .update(cx, |shell, cx| shell.set_aux_right(dock == ResponseDock::Right, cx));
    }

    fn set_response_dock(&mut self, dock: ResponseDock, cx: &mut Context<Self>) {
        AppSettings::global_mut(cx).playground.request_playground.response_dock = dock;
        AppSettings::save(cx);
        self.place_response(dock, cx);
        self.refresh_settings_window(cx);
    }

    fn handle_dock_response_bottom(
        &mut self,
        _: &DockResponseBottom,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_response_dock(ResponseDock::Bottom, cx);
    }

    fn handle_dock_response_right(
        &mut self,
        _: &DockResponseRight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_response_dock(ResponseDock::Right, cx);
    }

    fn on_workspace_switched(
        &mut self,
        name: String,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agent_panel
            .update(cx, |agent, cx| agent.leave_workspace(cx));
        self.threads
            .update(cx, |threads, cx| threads.enter_workspace(name.clone(), window, cx));
        if let Some(thread) = self
            .pending_thread
            .take()
            .filter(|thread| thread.workspace.as_ref() == Some(&name))
        {
            self.reopen_thread(thread, window, cx);
        }
        self.tab_manager
            .update(cx, |tabs, cx| tabs.enter_workspace(Path::new(&path), window, cx));
        self.env_panel.update(cx, |ep, cx| ep.refresh(cx));
        self.git_panel
            .update(cx, |panel, cx| panel.set_workspace(Path::new(&path), cx));

        let file_panel = self.file_panel.clone();
        let tab_manager = self.tab_manager.clone();
        cx.spawn(async move |_, cx| {
            let tree_path = path.clone();
            let tree = cx
                .background_executor()
                .spawn(
                    async move { FilePanel::read_dir_to_nodes(std::path::Path::new(&tree_path)) },
                )
                .await;
            file_panel.update(cx, |pp, cx| {
                pp.set_tree(name, path, tree, cx);
            });
            tab_manager.update(cx, |tabs, cx| tabs.match_files(cx));
        })
        .detach();
        cx.notify();
    }

    fn start_walkdir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let restored = self.titlebar.update(cx, |tb, cx| {
            tb.load_workspaces(cx);
            tb.restore_saved_workspace(window, cx)
        });
        if restored {
            return;
        }

        self.tab_manager
            .update(cx, |tabs, cx| {
                tabs.open_welcome_tab(window, cx);
                tabs.focus_active_tab(window, cx);
            });
    }

    fn git_panel_event_handler(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.git_panel.clone();
        self.titlebar.update(cx, |bar, cx| bar.set_git_panel(panel, cx));
        cx.subscribe_in(&self.git_panel, window, |this: &mut Self, _, event, window, cx| match event {
            git_panel::GitPanelEvent::Diff(target) => {
                let file_panel = this.file_panel.downgrade();
                let root = target.repo.root().to_path_buf();
                let open: git_panel::OpenFile = Rc::new(move |path, window, cx| {
                    let path = root.join(path);
                    let opened = file_panel
                        .update(cx, |panel, cx| panel.activate_path(&path, window, cx))
                        .unwrap_or(false);
                    if !opened {
                        toast::root::ToastRoot::show(cx, toast::ToastVariant::Info, "Only requests open from the Git panel".into());
                    }
                });
                let target = target.clone();
                this.tab_manager
                    .update(cx, |tabs, cx| tabs.open_diff_tab(target, open, window, cx));
            }
        })
        .detach();
    }

    fn footer_event_handler(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(&self.footer, window, {
            move |this: &mut Self, _, event, window, cx| match event {
                FooterEvent::ToggleAgentPanel => this.toggle_agent_panel(window, cx),
                FooterEvent::ToggleThreads => this.toggle_threads(window, cx),
                FooterEvent::ToggleResponse => {
                    if let Some(panel) = this.tab_manager.read(cx).active_response(cx) {
                        panel.update(cx, |panel, cx| panel.toggle(cx));
                        this.tab_manager
                            .update(cx, |tabs, cx| tabs.sync_response_aux(cx));
                    }
                }
                FooterEvent::ToggleFilePanel => {
                    this.shell.update(cx, |shell, cx| {
                        shell.toggle_panel(FILE_PANEL_ID, cx);
                    });
                }
                FooterEvent::ToggleEnvPanel => {
                    this.shell.update(cx, |shell, cx| {
                        shell.toggle_panel(ENV_PANEL_ID, cx);
                    });
                }
                FooterEvent::ToggleGitPanel => this.toggle_git_panel(cx),
            }
        })
        .detach();
    }

    fn toggle_agent_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shell.read(cx).is_panel_open(AGENT_PANEL_ID) {
            self.shell.update(cx, |shell, cx| {
                shell.set_panel_open(AGENT_PANEL_ID, false, cx);
            });
            return;
        }
        self.show_agent_panel(window, cx);
        self.agent_panel
            .update(cx, |agent, cx| agent.focus_composer(window, cx));
    }

    fn show_agent_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.shell.update(cx, |shell, cx| {
            shell.set_panel_open(AGENT_PANEL_ID, true, cx);
        });
    }

    fn toggle_threads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = !self.threads.read(cx).is_open();
        self.threads
            .update(cx, |threads, cx| threads.set_open(open, window, cx));
        self.footer
            .update(cx, |footer, cx| footer.set_threads_open(open, cx));
        if !std::mem::replace(&mut self.threads_shown_before, true) {
            let layout = self.threads_layout.clone();
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |window, cx| {
                    layout.update(cx, |layout, cx| {
                        layout.resize_panel(0, THREADS_WIDTH, window, cx);
                    });
                });
            });
        }
        cx.notify();
    }

    fn import_targets(&self) -> crate::import::flow::Targets {
        crate::import::flow::Targets {
            files: self.file_panel.clone(),
            environments: self.env_panel.clone(),
        }
    }

    fn handle_new_workspace(
        &mut self,
        action: &crate::actions::arc::NewWorkspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.request_create(action.0.clone(), window, cx);
    }

    fn handle_import_postman(
        &mut self,
        _: &crate::actions::arc::ImportPostman,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_targets().pick(crate::import::flow::Source::Postman, window, cx);
    }

    fn handle_import_bruno(
        &mut self,
        _: &crate::actions::arc::ImportBruno,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_targets().pick(crate::import::flow::Source::Bruno, window, cx);
    }

    fn handle_import_openapi(
        &mut self,
        _: &crate::actions::arc::ImportOpenApi,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_targets().pick(crate::import::flow::Source::OpenApi, window, cx);
    }

    fn handle_open_workspace(
        &mut self,
        _: &OpenWorkspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.titlebar
            .update(cx, |titlebar, cx| titlebar.open_workspace_picker(window, cx));
    }

    fn handle_switch_workspace(
        &mut self,
        action: &SwitchWorkspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.request_switch(action.0.clone(), window, cx);
    }

    fn handle_toggle_threads(
        &mut self,
        _: &ToggleThreads,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_threads(window, cx);
    }

    fn open_thread(&mut self, thread: PastThread, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.threads.read(cx).workspace();
        let elsewhere = thread
            .workspace
            .clone()
            .filter(|workspace| current != Some(workspace.as_str()));
        let Some(workspace) = elsewhere else {
            self.reopen_thread(thread, window, cx);
            return;
        };
        let destination = workspace.clone();
        self.leave_for(
            &workspace,
            move |client, window, cx| {
                client.pending_thread = Some(thread.clone());
                client.titlebar.update(cx, |titlebar, cx| {
                    titlebar.switch_workspace_named(&destination, window, cx);
                });
            },
            window,
            cx,
        );
    }

    fn reopen_thread(&mut self, thread: PastThread, window: &mut Window, cx: &mut Context<Self>) {
        self.show_agent_panel(window, cx);
        self.agent_panel
            .update(cx, |agent, cx| agent.reopen(thread, window, cx));
    }

    fn handle_toggle_agent_panel(
        &mut self,
        _: &ToggleAgentPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_agent_panel(window, cx);
    }

    fn decide(&mut self, kind: ChoiceKind, cx: &mut Context<Self>) {
        self.agent_panel
            .update(cx, |agent, cx| agent.decide(kind, cx));
    }

    fn handle_allow_once(&mut self, _: &AllowOnce, _: &mut Window, cx: &mut Context<Self>) {
        self.decide(ChoiceKind::AllowOnce, cx);
    }

    fn handle_allow_always(&mut self, _: &AllowAlways, _: &mut Window, cx: &mut Context<Self>) {
        self.decide(ChoiceKind::AllowAlways, cx);
    }

    fn handle_reject(&mut self, _: &Reject, _: &mut Window, cx: &mut Context<Self>) {
        self.decide(ChoiceKind::Reject, cx);
    }

    pub fn reapply_settings(&mut self, cx: &mut Context<Self>) {
        let settings = AppSettings::global(cx).clone();
        theme_choice::reapply(cx);
        crate::commands::appearance::wear_fonts(cx);
        crate::ui::zed_theme::apply(cx);
        let widths = panel_widths(&settings.panel);
        self.shell.update(cx, |shell, cx| {
            for (id, width) in widths {
                shell.set_panel_width(id, width, cx);
            }
        });
        self.set_file_dock(settings.panel.file_panel.sidebar_dock, cx);
        self.set_env_dock(settings.panel.env_panel.sidebar_dock, cx);
        self.set_git_dock(settings.panel.git_panel.sidebar_dock, cx);
        self.set_agent_dock(settings.panel.agent_panel.sidebar_dock, cx);
        cx.refresh_windows();
    }

    fn set_file_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        AppSettings::global_mut(cx).panel.file_panel.sidebar_dock = dock;
        AppSettings::save(cx);
        self.footer
            .update(cx, |f, cx| f.set_file_panel_dock(dock, cx));
        self.shell.update(cx, |shell, cx| {
            shell.set_panel_side(
                FILE_PANEL_ID,
                side_for(dock),
                cx,
            );
        });
        self.refresh_settings_window(cx);
    }

    fn set_env_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        AppSettings::global_mut(cx).panel.env_panel.sidebar_dock = dock;
        AppSettings::save(cx);
        self.footer
            .update(cx, |f, cx| f.set_env_panel_dock(dock, cx));
        self.shell.update(cx, |shell, cx| {
            shell.set_panel_side(
                ENV_PANEL_ID,
                side_for(dock),
                cx,
            );
        });
        self.refresh_settings_window(cx);
    }

    fn set_git_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        AppSettings::global_mut(cx).panel.git_panel.sidebar_dock = dock;
        AppSettings::save(cx);
        self.footer
            .update(cx, |f, cx| f.set_git_panel_dock(dock, cx));
        self.shell.update(cx, |shell, cx| {
            shell.set_panel_side(GIT_PANEL_ID, side_for(dock), cx);
        });
        self.refresh_settings_window(cx);
    }

    fn toggle_git_panel(&mut self, cx: &mut Context<Self>) {
        self.shell.update(cx, |shell, cx| shell.toggle_panel(GIT_PANEL_ID, cx));
        self.git_panel.update(cx, |panel, cx| panel.refresh(cx));
    }

    fn handle_toggle_git_panel(&mut self, _: &ToggleGitPanel, _window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_git_panel(cx);
    }

    fn handle_dock_git_panel_left(&mut self, _: &DockGitPanelLeft, _window: &mut Window, cx: &mut Context<Self>) {
        self.set_git_dock(SidebarDock::Left, cx);
    }

    fn handle_dock_git_panel_right(&mut self, _: &DockGitPanelRight, _window: &mut Window, cx: &mut Context<Self>) {
        self.set_git_dock(SidebarDock::Right, cx);
    }

    fn set_agent_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        AppSettings::global_mut(cx).panel.agent_panel.sidebar_dock = dock;
        AppSettings::save(cx);
        self.footer
            .update(cx, |f, cx| f.set_agent_panel_dock(dock, cx));
        self.shell.update(cx, |shell, cx| {
            shell.set_panel_side(AGENT_PANEL_ID, side_for(dock), cx);
        });
        self.refresh_settings_window(cx);
    }

    fn refresh_settings_window(&mut self, cx: &mut Context<Self>) {
        if let Some((settings, _)) = self.settings_window.clone() {
            settings.update(cx, |_, cx| cx.notify()).ok();
        }
    }

    fn handle_dock_sidebar_left(
        &mut self,
        _: &DockSidebarLeft,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_file_dock(SidebarDock::Left, cx);
    }

    fn handle_dock_sidebar_right(
        &mut self,
        _: &DockSidebarRight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_file_dock(SidebarDock::Right, cx);
    }

    fn handle_dock_env_panel_left(
        &mut self,
        _: &DockEnvPanelLeft,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_env_dock(SidebarDock::Left, cx);
    }

    fn handle_dock_env_panel_right(
        &mut self,
        _: &DockEnvPanelRight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_env_dock(SidebarDock::Right, cx);
    }

    fn handle_dock_agent_panel_left(
        &mut self,
        _: &DockAgentPanelLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_agent_panel(SidebarDock::Left, window, cx);
    }

    fn handle_dock_agent_panel_right(
        &mut self,
        _: &DockAgentPanelRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_agent_panel(SidebarDock::Right, window, cx);
    }

    fn move_agent_panel(
        &mut self,
        dock: SidebarDock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_agent_dock(dock, cx);
        if self.shell.read(cx).is_panel_open(AGENT_PANEL_ID) {
            self.show_agent_panel(window, cx);
        }
    }

    fn render_client(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.titlebar.clone())
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_hidden()
                    .child(self.shell.clone()),
            )
            .child(self.render_footer(cx))
    }

    fn render_footer(&mut self, _cx: &mut Context<Self>) -> impl IntoElement {
        self.footer.clone()
    }

    fn handle_open_settings(
        &mut self,
        _: &OpenSettings,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {        if let Some((sw, aw)) = self.settings_window.clone() {
            if sw.upgrade().is_some()
                && cx
                    .update_window(aw, |_, window, _cx| {
                        window.activate_window();
                    })
                    .is_ok()
            {
                return;
            }
        }
        open_settings_window(cx.entity(), cx);
    }

    fn handle_open_settings_file(
        &mut self,
        _: &OpenSettingsFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let client = cx.entity().downgrade();
        self.tab_manager.update(cx, |tabs, cx| {
            tabs.open_settings_file_tab(client, window, cx);
        });
    }

    fn handle_open_keymap(&mut self, _: &OpenKeymap, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| tabs.open_keymap_editor_tab(window, cx));
    }

    fn handle_open_keymap_file(&mut self, _: &OpenKeymapFile, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| tabs.open_keymap_file_tab(window, cx));
    }

    fn handle_open_default_keymap(&mut self, _: &OpenDefaultKeymap, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| tabs.open_default_keymap_tab(window, cx));
    }

    fn handle_show_welcome(
        &mut self,
        _: &ShowWelcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.open_welcome_tab(window, cx));
    }

    fn handle_open_agent_registry(
        &mut self,
        _: &OpenAgentRegistry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.open_agent_registry_tab(window, cx));
    }

    fn handle_use_agent(&mut self, action: &UseAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.show_agent_panel(window, cx);
        self.agent_panel
            .update(cx, |agent, cx| agent.use_agent(&action.0, window, cx));
    }

    fn handle_copy_settings(
        &mut self,
        _: &CopySettings,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = AppSettings::get();
        if let Ok(json_string) = serde_json::to_string_pretty(&content) {
            cx.write_to_clipboard(ClipboardItem::new_string(json_string));
        }
    }

    fn handle_theme_change(
        &mut self,
        _: &ThemeChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.theme.clone();
        crate::overlay::theme_picker::open(state, window, cx);
    }

    fn handle_toggle_command_palette(
        &mut self,
        _: &crate::actions::command_palette::Toggle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.command_palette.clone();
        crate::command_palette::view::open(state, window, cx);
    }

    fn handle_copy_system_specs(
        &mut self,
        _: &crate::actions::arc::CopySystemSpecsIntoClipboard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let specs = crate::system_specs::probe::collect(window);
        let report = crate::system_specs::text::text(&specs);
        cx.write_to_clipboard(ClipboardItem::new_string(report.clone()));
        crate::ui::prompt::notice(window, cx, "Copied into clipboard", report, None);
    }

    fn handle_new_request_tab(
        &mut self,
        _: &NewRequestTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.open_untitled_request(window, cx));
    }

    fn handle_close_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::tab_manager::model::TabManager::close_active_tab(&self.tab_manager, window, cx);
    }

    fn handle_reopen_closed_tab(
        &mut self,
        _: &ReopenClosedTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.reopen_closed_tab(window, cx));
    }

    fn handle_next_tab(
        &mut self,
        _: &NextTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.activate_next_tab(window, cx));
    }

    fn handle_go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| tabs.nav_back(window, cx));
    }

    fn handle_go_forward(&mut self, _: &GoForward, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| tabs.nav_forward(window, cx));
    }

    fn handle_prev_tab(
        &mut self,
        _: &PrevTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.activate_prev_tab(window, cx));
    }

    fn handle_activate_tab(
        &mut self,
        action: &ActivateTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = action.0;
        self.tab_manager
            .update(cx, |tabs, cx| tabs.activate_tab(index, window, cx));
    }

    fn handle_toggle_file_panel(
        &mut self,
        _: &ToggleFilePanel,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shell.update(cx, |shell, cx| {
            shell.toggle_panel(FILE_PANEL_ID, cx);
        });
    }

    fn handle_toggle_env_panel(
        &mut self,
        _: &ToggleEnvPanel,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shell.update(cx, |shell, cx| {
            shell.toggle_panel(ENV_PANEL_ID, cx);
        });
    }

    fn handle_toggle_response(
        &mut self,
        _: &ToggleResponse,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = self.tab_manager.read(cx).active_response(cx) else {
            return;
        };
        panel.update(cx, |panel, cx| panel.toggle(cx));
        self.tab_manager
            .update(cx, |tabs, cx| tabs.sync_response_aux(cx));
    }

    fn register_global_actions(view: &Entity<Self>, window: &Window, cx: &mut App) {
        let main_window = window.window_handle();
        macro_rules! global {
            ($action:ty, $method:ident) => {{
                let handle = view.downgrade();
                cx.on_action(move |action: &$action, cx: &mut App| {
                    if cx.active_window() != Some(main_window) {
                        return;
                    }
                    let handle = handle.clone();
                    let action = action.clone();
                    cx.defer(move |cx| {
                        let _ = main_window.update(cx, |_, window, cx| {
                            handle.update(cx, |this, cx| this.$method(&action, window, cx))
                        });
                    });
                });
            }};
        }

        global!(NewRequestTab, handle_new_request_tab);
        global!(CloseTab, handle_close_tab);
        global!(ReopenClosedTab, handle_reopen_closed_tab);
        global!(NextTab, handle_next_tab);
        global!(PrevTab, handle_prev_tab);
        global!(GoBack, handle_go_back);
        global!(GoForward, handle_go_forward);
        global!(ActivateTab, handle_activate_tab);
        global!(ThemeChange, handle_theme_change);
        global!(crate::actions::command_palette::Toggle, handle_toggle_command_palette);
        global!(crate::actions::arc::CopySystemSpecsIntoClipboard, handle_copy_system_specs);
        global!(ToggleFilePanel, handle_toggle_file_panel);
        global!(ToggleEnvPanel, handle_toggle_env_panel);
        global!(ToggleGitPanel, handle_toggle_git_panel);
        global!(DockGitPanelLeft, handle_dock_git_panel_left);
        global!(DockGitPanelRight, handle_dock_git_panel_right);
        global!(ToggleResponse, handle_toggle_response);
        global!(ToggleAgentPanel, handle_toggle_agent_panel);
        global!(ToggleThreads, handle_toggle_threads);
        global!(AllowOnce, handle_allow_once);
        global!(AllowAlways, handle_allow_always);
        global!(Reject, handle_reject);
        global!(OpenAgentRegistry, handle_open_agent_registry);
        global!(UseAgent, handle_use_agent);
        global!(OpenSettings, handle_open_settings);
        global!(OpenWorkspace, handle_open_workspace);
        global!(CreateWorkspace, handle_create_workspace);
        global!(SwitchWorkspace, handle_switch_workspace);
        global!(crate::actions::arc::NewWorkspace, handle_new_workspace);
        global!(OpenSettingsFile, handle_open_settings_file);
        global!(OpenKeymap, handle_open_keymap);
        global!(OpenKeymapFile, handle_open_keymap_file);
        global!(OpenDefaultKeymap, handle_open_default_keymap);
        global!(CopySettings, handle_copy_settings);
        global!(DockSidebarLeft, handle_dock_sidebar_left);
        global!(DockSidebarRight, handle_dock_sidebar_right);
        global!(DockEnvPanelLeft, handle_dock_env_panel_left);
        global!(DockEnvPanelRight, handle_dock_env_panel_right);
        global!(DockAgentPanelLeft, handle_dock_agent_panel_left);
        global!(DockAgentPanelRight, handle_dock_agent_panel_right);
        global!(DockResponseBottom, handle_dock_response_bottom);
        global!(DockResponseRight, handle_dock_response_right);
        global!(QuitArc, handle_quit_arc);
        global!(RestartToUpdate, handle_restart_to_update);
        global!(CheckForUpdates, handle_check_for_updates);
        global!(ShowWhatsNew, handle_show_whats_new);
        global!(crate::actions::arc::OpenCookies, handle_open_cookies);
        global!(crate::actions::arc::ImportPostman, handle_import_postman);
        global!(crate::actions::arc::ImportOpenApi, handle_import_openapi);
        global!(crate::actions::arc::ImportBruno, handle_import_bruno);
        global!(ShowWelcome, handle_show_welcome);
        global!(crate::playground::actions::SendRequest, handle_send_request);
        global!(crate::playground::actions::StressTest, handle_stress_test);
        global!(crate::playground::actions::SaveRequest, handle_save_request);
        global!(crate::playground::actions::CancelRequest, handle_cancel_request);
        global!(crate::playground::actions::FocusUrl, handle_focus_url);
    }

    fn handle_send_request(
        &mut self,
        action: &crate::playground::actions::SendRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_active_request(cx, |pg, window, cx| {
            pg.handle_send_request(action, window, cx)
        }, window);
    }

    fn handle_stress_test(
        &mut self,
        _: &crate::playground::actions::StressTest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_active_request(cx, |pg, _, cx| pg.stress_test(cx), window);
    }

    fn handle_save_request(
        &mut self,
        _: &crate::playground::actions::SaveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_manager.read(cx).active_savable(cx) else {
            return;
        };
        window.defer(cx, move |window, cx| match tab {
            SavableTab::Request(request) => {
                request.update(cx, |request, cx| request.save(window, cx));
            }
            SavableTab::Environment(environment) => {
                environment.update(cx, |environment, cx| environment.save(cx));
            }
            SavableTab::SettingsFile(settings) => {
                settings.update(cx, |settings, cx| settings.save(cx));
            }
            SavableTab::KeymapFile(keymap) => {
                keymap.update(cx, |keymap, cx| keymap.save(cx));
            }
        });
    }

    fn handle_cancel_request(
        &mut self,
        action: &crate::playground::actions::CancelRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_active_request(cx, |pg, window, cx| {
            pg.handle_cancel_request(action, window, cx)
        }, window);
    }

    fn handle_focus_url(
        &mut self,
        action: &crate::playground::actions::FocusUrl,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_active_request(cx, |pg, window, cx| {
            pg.handle_focus_url(action, window, cx)
        }, window);
    }

    fn with_active_request(
        &mut self,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut crate::playground::RequestPlayground, &mut Window, &mut Context<crate::playground::RequestPlayground>),
        window: &mut Window,
    ) {
        let Some(playground) = self.tab_manager.read(cx).active_request(cx) else {
            return;
        };
        playground.update(cx, |pg, cx| run(pg, window, cx));
    }
}

thread_local! {
    static SETTINGS_LOAD_ERROR: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

impl Render for ApiClient {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui_font_size = px(AppSettings::global(cx).font.size);
        if window.rem_size() != ui_font_size {
            window.set_rem_size(ui_font_size);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .key_context("Workspace")
            .on_action(cx.listener(Self::handle_send_request))
            .on_action(cx.listener(Self::handle_save_request))
            .on_action(cx.listener(Self::handle_cancel_request))
            .on_action(cx.listener(Self::handle_focus_url))
            .on_action(cx.listener(Self::handle_copy_settings))
            .on_action(cx.listener(Self::handle_quit_arc))
            .on_action(cx.listener(Self::handle_restart_to_update))
            .on_action(cx.listener(Self::handle_check_for_updates))
            .on_action(cx.listener(Self::handle_show_whats_new))
            .on_action(cx.listener(Self::handle_show_welcome))
            .on_action(cx.listener(Self::handle_open_settings))
            .on_action(cx.listener(Self::handle_open_workspace))
            .on_action(cx.listener(Self::handle_create_workspace))
            .on_action(cx.listener(Self::handle_switch_workspace))
            .on_action(cx.listener(Self::handle_open_settings_file))
            .on_action(cx.listener(Self::handle_open_keymap))
            .on_action(cx.listener(Self::handle_open_keymap_file))
            .on_action(cx.listener(Self::handle_open_default_keymap))
            .on_action(cx.listener(Self::handle_open_agent_registry))
            .on_action(cx.listener(Self::handle_use_agent))
            .on_action(cx.listener(Self::handle_dock_sidebar_left))
            .on_action(cx.listener(Self::handle_dock_sidebar_right))
            .on_action(cx.listener(Self::handle_dock_env_panel_left))
            .on_action(cx.listener(Self::handle_dock_env_panel_right))
            .on_action(cx.listener(Self::handle_dock_agent_panel_left))
            .on_action(cx.listener(Self::handle_dock_agent_panel_right))
            .on_action(cx.listener(Self::handle_theme_change))
            .on_action(cx.listener(Self::handle_toggle_command_palette))
            .on_action(cx.listener(Self::handle_copy_system_specs))
            .map(crate::commands::appearance::bind)
            .map(crate::commands::help::bind)
            .map(|root| crate::commands::git::bind(root, &self.git_panel, cx))
            .on_action(cx.listener(Self::handle_new_request_tab))
            .on_action(cx.listener(Self::handle_close_tab))
            .on_action(cx.listener(Self::handle_reopen_closed_tab))
            .on_action(cx.listener(Self::handle_next_tab))
            .on_action(cx.listener(Self::handle_prev_tab))
            .on_action(cx.listener(Self::handle_activate_tab))
            .on_action(cx.listener(Self::handle_toggle_file_panel))
            .on_action(cx.listener(Self::handle_toggle_env_panel))
            .on_action(cx.listener(Self::handle_toggle_git_panel))
            .on_action(cx.listener(Self::handle_dock_git_panel_left))
            .on_action(cx.listener(Self::handle_dock_git_panel_right))
            .on_action(cx.listener(Self::handle_toggle_response))
            .on_action(cx.listener(Self::handle_toggle_agent_panel))
            .on_action(cx.listener(Self::handle_toggle_threads))
            .child(
                div().flex_1().min_h_0().w_full().child(
                    h_resizable("threads-layout")
                        .with_state(&self.threads_layout)
                        .child(
                            resizable_panel()
                                .size(THREADS_WIDTH)
                                .size_range(THREADS_WIDTH_RANGE)
                                .flex_none()
                                .visible(self.threads.read(cx).is_open())
                                .child(self.threads.clone()),
                        )
                        .child(resizable_panel().flex_1().child(self.render_client(cx))),
                ),
            )
            .child(crate::toast::ToastRoot::overlay(cx))
            .child(crate::overlay::OverlayRoot::overlay(window, cx))
            .children(crate::update::update_cover(cx))
            .children(ui::ContextMenuLayer::element(cx))
    }
}

fn open_settings_window(api_client: Entity<ApiClient>, cx: &mut App) {
    let window_bounds = WindowBounds::centered(None, size(px(960.), px(680.)), cx);
    cx.spawn(async move |cx| {
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitleBar::title_bar_options()),
                window_decorations: Some(WindowDecorations::Client),
                window_bounds: Some(window_bounds),
                ..Default::default()
            },
            move |window, cx| {
                let window_handle = window.window_handle();
                let client_handle = api_client.downgrade();
                let settings = cx.new(|cx| SettingsWindow::new(client_handle, window, cx));
                settings.read(cx).focus_handle(cx).focus(window, cx);
                api_client.update(cx, |client, cx| {
                    client.settings_window = Some((settings.downgrade(), window_handle));
                    cx.notify();
                });
                cx.new(|cx| Root::new(settings, window, cx))
            },
        )
        .await
        .expect("Failed to open settings window");
    })
    .detach();
}

fn panel_widths(panels: &settings::PanelSettings) -> [(&'static str, Pixels); 4] {
    [
        (FILE_PANEL_ID, px(panels.file_panel.default_width)),
        (ENV_PANEL_ID, px(panels.env_panel.default_width)),
        (AGENT_PANEL_ID, px(panels.agent_panel.default_width)),
        (GIT_PANEL_ID, px(panels.git_panel.default_width)),
    ]
}

fn main() {
    if crate::git::askpass::answer_for_git() {
        return;
    }
    if crate::update::handover::is_check_run() {
        return;
    }
    let app = gpui_kit::application().with_assets(Assets);

    app.run(move |cx| {
        gpui_kit::init(cx);
        crate::keymap::ensure_user_keymap();
        crate::keymap::reload_and_report(cx);
        crate::keymap::remember_seen(cx);
        let _ = fs::workspace::init();

        for font_file in [
            "fonts/lilex/Lilex-Regular.ttf",
            "fonts/lilex/Lilex-Bold.ttf",
            "fonts/lilex/Lilex-Italic.ttf",
            "fonts/lilex/Lilex-BoldItalic.ttf",
            "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf",
            "fonts/ibm-plex-sans/IBMPlexSans-SemiBold.ttf",
            "fonts/ibm-plex-sans/IBMPlexSans-Italic.ttf",
            "fonts/ibm-plex-sans/IBMPlexSans-SemiBoldItalic.ttf",
        ] {
            match Assets::get(font_file) {
                Some(file) => {
                    if let Err(err) = cx.text_system().add_fonts(vec![file.data]) {
                        eprintln!("[fonts] failed to register {font_file}: {err}");
                    }
                }
                None => eprintln!("[fonts] missing asset {font_file}"),
            }
        }
        let (settings, settings_error) = AppSettings::load();
        SETTINGS_LOAD_ERROR.with(|slot| *slot.borrow_mut() = settings_error);
        cx.set_global::<AppSettings>(settings);

        let theme_name = SharedString::from(AppSettings::global(cx).theme.name.clone());
        for theme_file in ["themes/one.json", "themes/ayu.json", "themes/gruvbox.json"] {
            if let Some(file) = Assets::get(theme_file) {
                if let Ok(content) = std::str::from_utf8(file.data.as_ref()) {
                    let _ = ThemeRegistry::global_mut(cx).load_themes_from_str(content);
                }
            }
        }
        if let Some(theme) = ThemeRegistry::global(cx).themes().get(&theme_name).cloned() {
            let mode = theme.mode;
            let t = Theme::global_mut(cx);
            if mode.is_dark() {
                t.dark_theme = theme.clone();
            } else {
                t.light_theme = theme.clone();
            }
            Theme::change(mode, None, cx);
        }
        let settings = AppSettings::global(cx).clone();
        crate::ui::zed_theme::update(cx, |theme| {
            theme.font_family = settings.font.family.into();
            theme.mono_font_family = settings.font.buffer_family.into();
            theme.font_size = px(settings.font.size);
            theme.mono_font_size = px(settings.font.buffer_size);
            theme.notification.placement = Anchor::BottomCenter;
        });
        crate::ui::zed_theme::apply(cx);
        #[cfg(debug_assertions)]
        drive::start(cx);
        cx.spawn(async move |cx| {
            cx.open_window(
                background_window::quiet(WindowOptions {
                    titlebar: Some(TitleBar::title_bar_options()),
                    window_decorations: Some(WindowDecorations::Client),
                    ..Default::default()
                }),
                |window, cx| {
                    let view = cx.new(|cx| {
                        let mut client = ApiClient::new(window, cx);
                        client.init(window, cx);
                        client
                    });

                    view.update(cx, |client, cx| client.install_add_tab(cx));
                    ApiClient::register_global_actions(&view, window, cx);
                    ApiClient::ask_before_closing(&view, window, cx);
                    crate::update::Updater::start(cx);
                    if !background_window::in_background() {
                        window.activate_window();
                    }
                    window.on_next_frame(|_, _| crate::update::handover::announce_ready());
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .await
            .expect("Failed to open window");
        })
        .detach();
    });
}

fn history_arrow(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    action: &'static dyn Action,
    enabled: bool,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost_on_panel(cx)
        .xsmall()
        .icon(icon)
        .disabled(!enabled)
        .tooltip_with_action(label, action, None)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}
