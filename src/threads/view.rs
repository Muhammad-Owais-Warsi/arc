use gpui_kit::component::input::{Enter, Escape, Input, MoveDown, MoveUp};
use gpui_kit::component::list::List;
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme, Icon, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::list::Scope;
use super::model::{ThreadsEvent, ThreadsSidebar};
use crate::actions::agent::{DeleteThread, ToggleThreadHistory};
use crate::agent::{icon_button, tinted};
use crate::theme::UI_FONT;
use crate::ui::IconName;
use crate::ui::metrics::tab;
use crate::ui::tokens::Tokens;

const SEARCH_HEIGHT: Pixels = px(32.);
const WINDOW_CONTROLS_WIDTH: Pixels = px(72.);

impl ThreadsSidebar {
    fn render_search(&self, cx: &App) -> impl IntoElement {
        h_flex()
            .flex_none()
            .h(SEARCH_HEIGHT)
            .when(cfg!(target_os = "macos"), |this| {
                this.pl(WINDOW_CONTROLS_WIDTH)
            })
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Input::new(self.search())
                    .small()
                    .appearance(false)
                    .cleanable(true)
                    .prefix(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
    }

    fn render_heading(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let heading = match self.scope() {
            Scope::Workspace => div()
                .text_sm()
                .child(self.workspace().unwrap_or("No workspace").to_string()),
            Scope::Everywhere => {
                let count = self.list().read(cx).delegate().count();
                let noun = if count == 1 { "thread" } else { "threads" };
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{count} {noun}"))
            }
        };
        h_flex()
            .flex_none()
            .min_h(px(tab::HEIGHT))
            .pl_2p5()
            .pr_1()
            .gap_2()
            .border_color(cx.theme().border)
            .when(self.scope() == Scope::Everywhere, |this| this.border_b_1())
            .child(heading.flex_1().min_w_0().truncate())
            .child(
                icon_button("threads-new", IconName::Plus, "New Thread", cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ThreadsEvent::NewThread))),
            )
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let everywhere = self.scope() == Scope::Everywhere;
        let (color, history_hint) = if everywhere {
            (cx.theme().primary, "Hide Thread History")
        } else {
            (cx.theme().foreground, "Show Thread History")
        };
        StatusBar::new()
            .bg(Tokens::of(cx).surface_background)
            .left(
                icon_button(
                    "threads-close",
                    IconName::SidebarOpen,
                    "Close Threads Sidebar",
                    cx,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ThreadsEvent::Close))),
            )
            .left(
                icon_button(
                    "threads-history",
                    tinted(IconName::Clock, color),
                    history_hint,
                    cx,
                )
                .selected(everywhere)
                .on_click(cx.listener(|this, _, window, cx| this.toggle_scope(window, cx))),
            )
            .right(
                icon_button(
                    "threads-workspace",
                    IconName::FolderPlus,
                    "Switch or Add Workspace",
                    cx,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ThreadsEvent::ChooseWorkspace))),
            )
    }
}

impl Render for ThreadsSidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        v_flex()
            .size_full()
            .key_context("ThreadsSidebar")
            .on_action(cx.listener(|this, _: &ToggleThreadHistory, window, cx| {
                this.toggle_scope(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteThread, window, cx| {
                this.delete_pointed(window, cx);
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                cx.stop_propagation();
                this.step(-1, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                cx.stop_propagation();
                this.step(1, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                cx.stop_propagation();
                if this.is_editing_title() {
                    this.finish_title(window, cx);
                } else {
                    this.open_chosen(window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                if this.is_editing_title() {
                    this.abandon_title(window, cx);
                } else {
                    this.dismiss(window, cx);
                }
            }))
            .bg(tokens.surface_background)
            .text_color(tokens.text)
            .font_family(UI_FONT)
            .child(self.render_search(cx))
            .child(self.render_heading(cx))
            .child(List::new(self.list()).flex_1().min_h_0())
            .child(self.render_footer(cx))
    }
}
