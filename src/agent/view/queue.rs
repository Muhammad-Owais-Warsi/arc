use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::{code_text_size, icon_button, tinted};
use crate::agent::panel_model::AgentPanel;
use crate::ui::IconName;
use crate::ui::tokens::Tokens;

impl AgentPanel {
    pub(super) fn has_activity(&self) -> bool {
        let unfinished = self.thread().plan.iter().any(|step| !step.done);
        unfinished || !self.queued().is_empty()
    }

    pub(super) fn render_activity(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let plan = &self.thread().plan;
        let done = plan.iter().filter(|step| step.done).count();
        let current = plan
            .iter()
            .find(|step| step.running)
            .or_else(|| plan.iter().find(|step| !step.done));
        v_flex()
            .flex_none()
            .mx_2()
            .rounded_t_md()
            .border_1()
            .border_b_0()
            .border_color(tokens.border)
            .bg(tokens.raised())
            .overflow_hidden()
            .when_some(current, |this, step| {
                this.child(
                    div()
                        .px_2()
                        .py_1p5()
                        .truncate()
                        .text_sm()
                        .text_color(tokens.text_muted)
                        .child(format!("{done}/{} {}", plan.len(), step.text)),
                )
            })
            .when(!self.queued().is_empty(), |this| {
                this.child(self.render_queue(cx))
            })
    }

    fn render_queue(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let count = self.queued().len();
        let noun = if count == 1 { "Message" } else { "Messages" };
        let collapsed = self.is_queue_collapsed();
        let (chevron, hint) = if collapsed {
            (IconName::ChevronRight, "Show Queue")
        } else {
            (IconName::ChevronDown, "Hide Queue")
        };
        let rows: Vec<AnyElement> = self
            .queued()
            .iter()
            .enumerate()
            .filter(|_| !collapsed)
            .map(|(ix, message)| self.render_queued(ix, &message.text, cx))
            .collect();
        v_flex()
            .child(
                h_flex()
                    .px_1()
                    .py_1()
                    .gap_1()
                    .child(
                        icon_button(
                            "agent-toggle-queue",
                            tinted(chevron, tokens.text_muted),
                            hint,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_queue(cx))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(tokens.text_muted)
                            .child(format!("{count} Queued {noun}")),
                    )
                    .child(
                        Button::new("agent-clear-queue")
                            .ghost_on_panel(cx)
                            .small()
                            .child(div().text_xs().child("Clear All"))
                            .on_click(cx.listener(|this, _, _, cx| this.clear_queued(cx))),
                    ),
            )
            .children(rows)
    }

    fn render_queued(&self, ix: usize, text: &str, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::of(cx);
        let next = ix == 0;
        let group = SharedString::from(format!("agent-queued-{ix}"));
        h_flex()
            .group(group.clone())
            .min_h(rems(2.))
            .px_2()
            .py_1()
            .gap_2()
            .border_t_1()
            .border_color(tokens.border)
            .bg(tokens.background)
            .child(
                div()
                    .flex_none()
                    .mx_1()
                    .size(rems(0.45))
                    .rounded_full()
                    .bg(if next {
                        cx.theme().primary
                    } else {
                        tokens.text_muted
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(code_text_size(cx))
                    .child(text.lines().next().unwrap_or_default().to_string()),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .when(!next, |this| {
                        this.invisible().group_hover(group, |this| this.visible())
                    })
                    .child(
                        icon_button(("agent-unqueue", ix), IconName::Trash, "Remove from Queue", cx)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_queued(ix, cx);
                            })),
                    )
                    .child(
                        icon_button(("agent-edit-queued", ix), IconName::Pencil, "Edit", cx).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.edit_queued(ix, window, cx);
                            }),
                        ),
                    )
                    .child(
                        Button::new(("agent-send-now", ix))
                            .small()
                            .outline()
                            .child(
                                h_flex().gap_2().text_xs().child("Send Now").when(next, |this| {
                                    this.child(div().text_color(tokens.text_muted).child("Enter"))
                                }),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.send_queued_now(ix, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
