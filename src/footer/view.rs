use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::*;

use super::model::{Footer, FooterEvent};
use crate::actions::arc::{
    DockAgentPanelLeft, DockAgentPanelRight, DockResponseBottom, DockResponseRight, DockEnvPanelLeft, DockEnvPanelRight, DockGitPanelLeft, DockGitPanelRight, DockSidebarLeft,
    DockSidebarRight,
};
use crate::agent::{icon_button, tinted};
use crate::settings::{ResponseDock, SidebarDock};
use crate::ui::{
    GhostButton, IconName, Menu, MenuItem, RightClickMenu, bottom_bar, bottom_bar_divider,
    bottom_bar_group,
};

fn panel_toggle(
    id: &'static str,
    icon: IconName,
    tooltip: &'static str,
    is_open: bool,
    cx: &App,
) -> Button {
    let color = if is_open {
        cx.theme().primary
    } else {
        cx.theme().foreground
    };
    icon_button(id, tinted(icon, color), tooltip, cx)
        .ghost_on_bar(cx)
        .toggled(is_open)
}

fn dock_menu(
    menu: Menu,
    dock: SidebarDock,
    dock_left: Box<dyn Action>,
    dock_right: Box<dyn Action>,
) -> Menu {
    menu.item(MenuItem::action("Dock Left", dock_left).checked(dock == SidebarDock::Left))
        .item(MenuItem::action("Dock Right", dock_right).checked(dock == SidebarDock::Right))
}

impl Footer {
    fn render_file_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.file_panel_dock();
        panel_toggle(
            "toggle-file-panel",
            IconName::FolderTree,
            "File Panel",
            self.file_panel_open(),
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleFilePanel)))
        .right_click_menu(move |menu, _, _| {
            dock_menu(
                menu,
                dock,
                Box::new(DockSidebarLeft),
                Box::new(DockSidebarRight),
            )
        })
    }

    fn render_git_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.git_panel_dock();
        panel_toggle(
            "toggle-git-panel",
            IconName::GitBranch,
            "Git Panel",
            self.git_panel_open(),
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleGitPanel)))
        .right_click_menu(move |menu, _, _| {
            dock_menu(
                menu,
                dock,
                Box::new(DockGitPanelLeft),
                Box::new(DockGitPanelRight),
            )
        })
    }

    fn render_env_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.env_panel_dock();
        panel_toggle(
            "toggle-env-panel",
            IconName::SquareMenu,
            "Environment Panel",
            self.env_panel_open(),
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleEnvPanel)))
        .right_click_menu(move |menu, _, _| {
            dock_menu(
                menu,
                dock,
                Box::new(DockEnvPanelLeft),
                Box::new(DockEnvPanelRight),
            )
        })
    }

    fn render_agent_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.agent_panel_dock();
        panel_toggle(
            "toggle-agent-panel",
            IconName::Sparkle,
            "Agent Panel",
            self.agent_panel_open(),
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleAgentPanel)))
        .right_click_menu(move |menu, _, _| {
            dock_menu(
                menu,
                dock,
                Box::new(DockAgentPanelLeft),
                Box::new(DockAgentPanelRight),
            )
        })
    }

    fn render_threads_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        panel_toggle(
            "toggle-threads",
            IconName::SidebarClosed,
            "Open Threads Sidebar",
            false,
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleThreads)))
    }

    fn render_response_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.response_dock();
        let icon = match dock {
            ResponseDock::Bottom => IconName::PanelBottom,
            ResponseDock::Right => IconName::PanelRight,
        };
        panel_toggle("toggle-response", icon, "Response", self.response_open(), cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(FooterEvent::ToggleResponse)))
            .right_click_menu(move |menu, _, _| {
                menu.item(
                    MenuItem::action("Dock Bottom", Box::new(DockResponseBottom))
                        .checked(dock == ResponseDock::Bottom),
                )
                .item(
                    MenuItem::action("Dock Right", Box::new(DockResponseRight))
                        .checked(dock == ResponseDock::Right),
                )
            })
    }
}

impl Render for Footer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut left = Vec::new();
        let mut right = Vec::new();

        if !self.threads_open() {
            left.push(self.render_threads_toggle_button(cx).into_any_element());
            left.push(bottom_bar_divider(cx).into_any_element());
        }

        if self.show_response_toggle() {
            right.push(
                self.render_response_panel_toggle_button(cx)
                    .into_any_element(),
            );
            right.push(bottom_bar_divider(cx).into_any_element());
        }

        let file_panel = self.render_file_panel_toggle_button(cx).into_any_element();
        match self.file_panel_dock() {
            SidebarDock::Left => left.push(file_panel),
            SidebarDock::Right => right.push(file_panel),
        }
        let git_panel = self.render_git_panel_toggle_button(cx).into_any_element();
        match self.git_panel_dock() {
            SidebarDock::Left => left.push(git_panel),
            SidebarDock::Right => right.push(git_panel),
        }
        let env_panel = self.render_env_panel_toggle_button(cx).into_any_element();
        match self.env_panel_dock() {
            SidebarDock::Left => left.push(env_panel),
            SidebarDock::Right => right.push(env_panel),
        }
        let agent_panel = self.render_agent_panel_toggle_button(cx).into_any_element();
        match self.agent_panel_dock() {
            SidebarDock::Left => left.push(agent_panel),
            SidebarDock::Right => right.push(agent_panel),
        }

        bottom_bar()
            .left(bottom_bar_group(left))
            .right(bottom_bar_group(right))
    }
}
