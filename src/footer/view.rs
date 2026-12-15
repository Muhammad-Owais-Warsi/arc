use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::{Footer, FooterEvent};
use crate::actions::arc::{
    DockAgentPanelLeft, DockAgentPanelRight, DockEnvPanelLeft, DockEnvPanelRight, DockSidebarLeft,
    DockSidebarRight,
};
use crate::settings::SidebarDock;
use crate::ui::IconName;

impl Footer {
    fn render_file_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.file_panel_open();
        let dock = self.file_panel_dock();
        Button::new("toggle-file-panel")
            .ghost_on_bar(cx)
            .small()
            .toggled(is_open)
            .icon(
                Icon::new(IconName::FolderTree)
                    .when(is_open, |icon| icon.text_color(cx.theme().primary)),
            )
            .tooltip("File Panel")
            .on_click(cx.listener(|_this: &mut Self, _, _window, cx| {
                cx.emit(FooterEvent::ToggleFilePanel);
            }))
            .context_menu(move |menu, _, _| {
                menu.menu_with_check(
                    "Dock Left",
                    dock == SidebarDock::Left,
                    Box::new(DockSidebarLeft),
                )
                .menu_with_check(
                    "Dock Right",
                    dock == SidebarDock::Right,
                    Box::new(DockSidebarRight),
                )
            })
    }

    fn render_env_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.env_panel_open();
        let dock = self.env_panel_dock();
        Button::new("toggle-env-panel")
            .ghost_on_bar(cx)
            .small()
            .toggled(is_open)
            .icon(
                Icon::new(IconName::SquareMenu)
                    .when(is_open, |icon| icon.text_color(cx.theme().primary)),
            )
            .tooltip("Environment Panel")
            .on_click(cx.listener(|_this: &mut Self, _, _window, cx| {
                cx.emit(FooterEvent::ToggleEnvPanel);
            }))
            .context_menu(move |menu, _, _| {
                menu.menu_with_check(
                    "Dock Left",
                    dock == SidebarDock::Left,
                    Box::new(DockEnvPanelLeft),
                )
                .menu_with_check(
                    "Dock Right",
                    dock == SidebarDock::Right,
                    Box::new(DockEnvPanelRight),
                )
            })
    }

    fn render_agent_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.agent_panel_open();
        let dock = self.agent_panel_dock();
        Button::new("toggle-agent-panel")
            .ghost_on_bar(cx)
            .small()
            .toggled(is_open)
            .icon(
                Icon::new(IconName::Sparkle)
                    .when(is_open, |icon| icon.text_color(cx.theme().primary)),
            )
            .tooltip("Agent Panel")
            .on_click(cx.listener(|_this: &mut Self, _, _window, cx| {
                cx.emit(FooterEvent::ToggleAgentPanel);
            }))
            .context_menu(move |menu, _, _| {
                menu.menu_with_check(
                    "Dock Left",
                    dock == SidebarDock::Left,
                    Box::new(DockAgentPanelLeft),
                )
                .menu_with_check(
                    "Dock Right",
                    dock == SidebarDock::Right,
                    Box::new(DockAgentPanelRight),
                )
            })
    }

    fn render_threads_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("toggle-threads")
            .ghost_on_bar(cx)
            .small()
            .icon(Icon::new(IconName::SidebarClosed))
            .tooltip("Open Threads Sidebar")
            .on_click(cx.listener(|_this: &mut Self, _, _window, cx| {
                cx.emit(FooterEvent::ToggleThreads);
            }))
    }

    fn render_response_panel_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.response_open();
        Button::new("toggle-response")
            .ghost_on_bar(cx)
            .small()
            .toggled(is_open)
            .icon(
                Icon::new(IconName::PanelBottom)
                    .when(is_open, |icon| icon.text_color(cx.theme().primary)),
            )
            .tooltip("Response")
            .on_click(cx.listener(|_this: &mut Self, _, _window, cx| {
                cx.emit(FooterEvent::ToggleResponse);
            }))
    }
}

impl Render for Footer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut left = Vec::new();
        let mut right = Vec::new();

        if !self.threads_open() {
            left.push(self.render_threads_toggle_button(cx).into_any_element());
        }

        let file_panel = self.render_file_panel_toggle_button(cx).into_any_element();
        match self.file_panel_dock() {
            SidebarDock::Left => left.push(file_panel),
            SidebarDock::Right => right.push(file_panel),
        }
        if self.show_response_toggle() {
            right.push(
                self.render_response_panel_toggle_button(cx)
                    .into_any_element(),
            );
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

        let bar = separated(left)
            .into_iter()
            .fold(StatusBar::new(), |bar, item| bar.left(item));
        separated(right)
            .into_iter()
            .fold(bar, |bar, item| bar.right(item))
    }
}

fn separated(buttons: Vec<AnyElement>) -> Vec<AnyElement> {
    let mut items = Vec::new();
    for button in buttons {
        if !items.is_empty() {
            items.push(Separator::vertical().into_any_element());
        }
        items.push(button);
    }
    items
}
