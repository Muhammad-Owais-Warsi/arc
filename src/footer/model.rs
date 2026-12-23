use gpui_kit::*;

use crate::settings::{ResponseDock, SidebarDock};

pub struct Footer {
    show_toggle: bool,
    file_panel_collapsed: bool,
    env_panel_collapsed: bool,
    git_panel_open: bool,
    agent_panel_open: bool,
    threads_open: bool,
    response_collapsed: bool,
    file_panel_dock: SidebarDock,
    env_panel_dock: SidebarDock,
    git_panel_dock: SidebarDock,
    agent_panel_dock: SidebarDock,
    response_dock: ResponseDock,
}

#[derive(Clone, Debug)]
pub enum FooterEvent {
    ToggleResponse,
    ToggleFilePanel,
    ToggleEnvPanel,
    ToggleGitPanel,
    ToggleAgentPanel,
    ToggleThreads,
}

impl EventEmitter<FooterEvent> for Footer {}

impl Footer {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            show_toggle: false,
            file_panel_collapsed: true,
            env_panel_collapsed: true,
            git_panel_open: false,
            agent_panel_open: false,
            threads_open: false,
            response_collapsed: true,
            file_panel_dock: SidebarDock::Left,
            env_panel_dock: SidebarDock::Right,
            git_panel_dock: SidebarDock::Left,
            agent_panel_dock: SidebarDock::Right,
            response_dock: ResponseDock::Bottom,
        }
    }

    pub fn set_show_toggle(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show_toggle == show {
            return;
        }
        self.show_toggle = show;
        cx.notify();
    }

    pub fn set_file_panel_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        if self.file_panel_collapsed == collapsed {
            return;
        }
        self.file_panel_collapsed = collapsed;
        cx.notify();
    }

    pub fn set_env_panel_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        if self.env_panel_collapsed == collapsed {
            return;
        }
        self.env_panel_collapsed = collapsed;
        cx.notify();
    }

    pub fn set_agent_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.agent_panel_open == open {
            return;
        }
        self.agent_panel_open = open;
        cx.notify();
    }

    pub fn set_threads_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.threads_open = open;
        cx.notify();
    }

    pub fn threads_open(&self) -> bool {
        self.threads_open
    }

    pub fn agent_panel_open(&self) -> bool {
        self.agent_panel_open
    }

    pub fn set_response_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        if self.response_collapsed == collapsed {
            return;
        }
        self.response_collapsed = collapsed;
        cx.notify();
    }

    pub fn set_file_panel_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        if self.file_panel_dock == dock {
            return;
        }
        self.file_panel_dock = dock;
        cx.notify();
    }

    pub fn set_env_panel_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        if self.env_panel_dock == dock {
            return;
        }
        self.env_panel_dock = dock;
        cx.notify();
    }

    pub fn set_agent_panel_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        if self.agent_panel_dock == dock {
            return;
        }
        self.agent_panel_dock = dock;
        cx.notify();
    }

    pub fn set_response_dock(&mut self, dock: ResponseDock, cx: &mut Context<Self>) {
        if self.response_dock == dock {
            return;
        }
        self.response_dock = dock;
        cx.notify();
    }

    pub fn response_dock(&self) -> ResponseDock {
        self.response_dock
    }

    pub fn agent_panel_dock(&self) -> SidebarDock {
        self.agent_panel_dock
    }

    pub fn show_response_toggle(&self) -> bool {
        self.show_toggle
    }

    pub fn file_panel_open(&self) -> bool {
        !self.file_panel_collapsed
    }

    pub fn set_git_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.git_panel_open != open {
            self.git_panel_open = open;
            cx.notify();
        }
    }

    pub fn set_git_panel_dock(&mut self, dock: SidebarDock, cx: &mut Context<Self>) {
        if self.git_panel_dock != dock {
            self.git_panel_dock = dock;
            cx.notify();
        }
    }

    pub fn git_panel_open(&self) -> bool {
        self.git_panel_open
    }

    pub fn git_panel_dock(&self) -> SidebarDock {
        self.git_panel_dock
    }

    pub fn env_panel_open(&self) -> bool {
        !self.env_panel_collapsed
    }

    pub fn response_open(&self) -> bool {
        !self.response_collapsed
    }

    pub fn file_panel_dock(&self) -> SidebarDock {
        self.file_panel_dock
    }

    pub fn env_panel_dock(&self) -> SidebarDock {
        self.env_panel_dock
    }
}
