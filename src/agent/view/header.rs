use gpui_kit::component::input::Escape;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::{icon_button, muted_icon};
use crate::actions::agent::NewThread;
use crate::agent::panel_model::AgentPanel;
use crate::ui::IconName;
use crate::ui::metrics::tab;
use crate::ui::tokens::Tokens;

const HEADER: &str = "agent-header";
const MENU_WIDTH: Pixels = px(220.);

impl AgentPanel {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let title = self.title();
        let untitled = title.is_none();
        let can_rename = !untitled && self.current_thread().is_some() && self.title_edit().is_none();
        let title = title.unwrap_or_else(|| format!("New {} Thread", self.agent().name));
        let zoomed = self.is_zoomed();
        h_flex()
            .group(HEADER)
            .flex_none()
            .min_h(px(tab::HEIGHT))
            .pl_2()
            .pr_1()
            .gap_2()
            .bg(tokens.tab_bar_background)
            .border_b_1()
            .border_color(tokens.border)
            .child(muted_icon(self.agent().icon, cx))
            .child(match self.title_edit() {
                Some(edit) => edit
                    .field()
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        this.abandon_title(window, cx);
                    })),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .when(untitled, |this| this.text_color(cx.theme().muted_foreground))
                    .child(title),
            })
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .when(can_rename, |this| {
                        this.child(
                            div().opacity(0.).group_hover(HEADER, |this| this.opacity(1.)).child(
                                icon_button(
                                    "agent-edit-title",
                                    IconName::Pencil,
                                    "Edit Thread Title",
                                    cx,
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.edit_title(window, cx);
                                })),
                            ),
                        )
                    })
                    .child(self.render_agent_menu(cx))
                    .child(
                        icon_button(
                            "agent-zoom",
                            if zoomed { IconName::Shrink } else { IconName::Expand },
                            if zoomed { "Zoom Out" } else { "Zoom In" },
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_zoom(cx))),
                    )
                    .child(self.render_thread_menu(cx)),
            )
    }

    fn render_agent_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.composer().focus_handle(cx);
        let (name, icon) = (self.agent().name, self.agent().icon);
        icon_button("agent-new-thread", IconName::Plus, "New Thread…", cx).dropdown_menu_with_anchor(
            Anchor::TopRight,
            move |menu, _, _| {
                menu.min_w(MENU_WIDTH)
                    .action_context(focus.clone())
                    .label("External Agents")
                    .item(
                        PopupMenuItem::new(name)
                            .icon(Icon::new(icon))
                            .action(Box::new(NewThread)),
                    )
            },
        )
    }

    fn render_thread_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        let blank = self.thread().is_empty();
        icon_button("agent-thread-menu", IconName::Ellipsis, "Thread Options", cx)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let (copy, scroll) = (panel.clone(), panel.clone());
                menu.min_w(MENU_WIDTH)
                    .item(
                        PopupMenuItem::new("Copy Thread as Markdown")
                            .disabled(blank)
                            .on_click(move |_, _, cx| {
                                let Some(panel) = copy.upgrade() else {
                                    return;
                                };
                                let text = panel.read(cx).thread().as_markdown();
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Scroll to Top")
                            .disabled(blank)
                            .on_click(move |_, _, cx| {
                                let _ = scroll.update(cx, |panel, cx| panel.scroll_to_top(cx));
                            }),
                    )
            })
    }
}
