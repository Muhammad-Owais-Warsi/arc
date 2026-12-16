use gpui_kit::component::input::Escape;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::PANEL_CONTEXT;
use super::parts::icon_button;
use crate::actions::agent::{NewThread, OpenAgentRegistry};
use crate::agent::panel_model::AgentPanel;
use crate::ui::{IconName, MenuButton, MenuItem};
use crate::ui::metrics::{button, tab};
use crate::ui::tokens::Tokens;

const HEADER: &str = "agent-header";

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
            .min_h(tab::height())
            .pl_2()
            .pr_1()
            .gap_2()
            .bg(tokens.tab_bar_background)
            .border_b_1()
            .border_color(tokens.border)
            .child(
                self.agent()
                    .icon
                    .clone()
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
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
                    .gap(button::spacing())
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
        let panel = cx.weak_entity();
        let (store, current) = (self.store.clone(), self.agent().id.clone());
        MenuButton::new(
            "agent-new-thread-menu",
            icon_button("agent-new-thread", IconName::Plus, "New Thread…", cx),
            Anchor::TopRight,
            move |menu, _, cx| {
                let agents = store.read(cx).added(cx);
                let menu = menu
                    .returning_to(focus.clone())
                    .shortcuts_in(PANEL_CONTEXT)
                    .when(!agents.is_empty(), |menu| menu.heading("External Agents"));
                agents
                    .into_iter()
                    .fold(menu, |menu, agent| {
                        let item = if agent.id == current {
                            MenuItem::action(agent.name, Box::new(NewThread))
                        } else {
                            let panel = panel.clone();
                            MenuItem::new(agent.name, move |window, cx| {
                                let _ = panel.update(cx, |panel, cx| {
                                    panel.use_agent(&agent.id, window, cx);
                                });
                            })
                        };
                        menu.item(item.icon(agent.icon))
                    })
                    .separator()
                    .item(
                        MenuItem::action("Add More Agents", Box::new(OpenAgentRegistry))
                            .icon(IconName::Plus),
                    )
            },
        )
    }

    fn render_thread_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        let blank = self.thread().is_empty();
        let has_options = !self.thread().config.is_empty();
        MenuButton::new(
            "agent-thread-options",
            icon_button("agent-thread-menu", IconName::Ellipsis, "Thread Options", cx),
            Anchor::TopRight,
            move |menu, _, _| {
                let (copy, scroll, defaults) = (panel.clone(), panel.clone(), panel.clone());
                let copy = MenuItem::new("Copy Thread as Markdown", move |_, cx| {
                    let Some(panel) = copy.upgrade() else {
                        return;
                    };
                    let text = panel.read(cx).thread().as_markdown();
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                });
                let scroll = MenuItem::new("Scroll to Top", move |_, cx| {
                    let _ = scroll.update(cx, |panel, cx| panel.scroll_to_top(cx));
                });
                let defaults = MenuItem::new("Save as Default", move |_, cx| {
                    let _ = defaults.update(cx, |panel, cx| panel.save_as_default(cx));
                });
                menu.item(copy.disabled(blank))
                    .item(scroll.disabled(blank))
                    .separator()
                    .item(defaults.disabled(!has_options))
            },
        )
    }
}
