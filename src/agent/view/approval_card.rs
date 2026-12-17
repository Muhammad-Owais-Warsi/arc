use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::parts::muted_icon;
use crate::actions::agent::{AllowAlways, AllowOnce, Reject};
use crate::agent::ask::Approval;
use crate::agent::panel_model::AgentPanel;
use crate::agent::preview::Fact;
use crate::agent::wire::{Choice, ChoiceKind};
use crate::ui::IconName;
use crate::ui::tokens::Tokens;

const RAW_HEIGHT: Rems = rems(14.);
const FACT_HEIGHT: Rems = rems(10.);
const TITLE_LINES: usize = 4;

impl AgentPanel {
    pub(super) fn render_approval(
        &self,
        approval: &Approval,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let can_fold = approval.has_details();
        let is_open = can_fold && !self.is_approval_folded();
        let chevron = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let choices: Vec<AnyElement> = approval
            .choices
            .iter()
            .enumerate()
            .map(|(ix, choice)| render_choice(ix, choice, window, cx))
            .collect();
        v_flex()
            .flex_none()
            .mx_4()
            .my_2()
            .rounded_md()
            .border_1()
            .border_color(tokens.border)
            .bg(tokens.background)
            .overflow_hidden()
            .child(
                h_flex()
                    .id("agent-approval-title")
                    .items_start()
                    .gap_2()
                    .pl_2()
                    .pr_3()
                    .py_1p5()
                    .bg(tokens.raised())
                    .child(div().pt_0p5().child(muted_icon(IconName::Hammer, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_clamp(TITLE_LINES)
                            .text_sm()
                            .child(approval.title.clone()),
                    )
                    .when(can_fold, |this| {
                        this.cursor_pointer()
                            .child(div().pt_0p5().child(muted_icon(chevron, cx)))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_approval(cx)))
                    }),
            )
            .when(is_open && !approval.detail.is_empty(), |this| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .border_t_1()
                        .border_color(tokens.border)
                        .text_xs()
                        .text_color(tokens.text_muted)
                        .child(approval.detail.clone()),
                )
            })
            .children(
                approval
                    .facts
                    .iter()
                    .filter(|_| is_open)
                    .map(|fact| self.render_fact(fact, cx)),
            )
            .when_some(approval.raw_input.clone().filter(|_| is_open), |this, raw| {
                this.child(self.render_raw_input(raw, cx))
            })
            .child(
                v_flex()
                    .items_start()
                    .p_1()
                    .border_t_1()
                    .border_color(tokens.border)
                    .children(choices),
            )
    }

    fn render_fact(&self, fact: &Fact, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tokens = Tokens::of(cx);
        let kind = fact.kind;
        let can_open = !fact.text.is_empty();
        let is_open = can_open && self.is_fact_open(kind);
        let chevron = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let note_color = if fact.is_incomplete {
            cx.theme().warning
        } else {
            tokens.text_muted
        };
        v_flex()
            .border_t_1()
            .border_color(tokens.border)
            .text_xs()
            .child(
                h_flex()
                    .id(SharedString::from(format!("agent-fact-{kind:?}")))
                    .gap_2()
                    .px_3()
                    .py_1p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(fact.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(note_color)
                            .child(fact.note.clone()),
                    )
                    .when(can_open, |this| {
                        this.cursor_pointer()
                            .hover(|this| this.bg(tokens.raised()))
                            .child(muted_icon(chevron, cx))
                            .on_click(cx.listener(move |this, _, _, cx| this.toggle_fact(kind, cx)))
                    }),
            )
            .when(is_open, |this| {
                this.child(
                    div()
                        .id(SharedString::from(format!("agent-fact-text-{kind:?}")))
                        .px_3()
                        .pb_2()
                        .max_h(FACT_HEIGHT)
                        .overflow_y_scroll()
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(fact.text.clone()),
                )
            })
    }

    fn render_raw_input(&self, raw: String, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let open = self.is_raw_input_open();
        let chevron = if open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        v_flex()
            .border_t_1()
            .border_color(tokens.border)
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .text_color(tokens.text_muted)
            .child(
                h_flex()
                    .id("agent-raw-input")
                    .px_3()
                    .py_2()
                    .justify_between()
                    .cursor_pointer()
                    .child(if open { "Hide Raw Input" } else { "View Raw Input" })
                    .child(muted_icon(chevron, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_raw_input(cx))),
            )
            .when(open, |this| {
                this.child(
                    div()
                        .id("agent-raw-input-text")
                        .px_3()
                        .pb_2()
                        .max_h(RAW_HEIGHT)
                        .overflow_y_scroll()
                        .child(raw),
                )
            })
    }
}

fn render_choice(
    ix: usize,
    choice: &Choice,
    window: &Window,
    cx: &mut Context<AgentPanel>,
) -> AnyElement {
    let (icon, color, action): (_, _, &dyn Action) = match choice.kind {
        ChoiceKind::AllowOnce => (IconName::Check, cx.theme().success, &AllowOnce),
        ChoiceKind::AllowAlways => (IconName::CheckCheck, cx.theme().success, &AllowAlways),
        ChoiceKind::Reject => (IconName::X, cx.theme().danger, &Reject),
    };
    let shortcut = Kbd::global_binding_for_action(action, window);
    let id = choice.id.clone();
    Button::new(("agent-choice", ix))
        .ghost_on_panel(cx)
        .small()
        .child(
            h_flex()
                .gap_2()
                .text_sm()
                .child(Icon::new(icon).xsmall().text_color(color))
                .child(choice.label.clone())
                .children(shortcut.map(|shortcut| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(shortcut.appearance(false))
                })),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.answer(id.clone(), cx)))
        .into_any_element()
}
