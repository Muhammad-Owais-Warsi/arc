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
use crate::agent::wire::{Choice, ChoiceKind};
use crate::ui::IconName;
use crate::ui::tokens::Tokens;

const RAW_HEIGHT: Rems = rems(14.);
const TITLE_LINES: usize = 4;

impl AgentPanel {
    pub(super) fn render_approval(
        &self,
        approval: &Approval,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tokens = Tokens::of(cx);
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
                    .items_start()
                    .gap_2()
                    .px_2()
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
                    ),
            )
            .when(!approval.detail.is_empty(), |this| {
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
            .when_some(approval.raw_input.clone(), |this, raw| {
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
                        .text_color(cx.theme().muted_foreground)
                        .child(shortcut.appearance(false))
                })),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.answer(id.clone(), cx)))
        .into_any_element()
}
