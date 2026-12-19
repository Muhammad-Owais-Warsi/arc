use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState, NumberInput};
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::{caption, meter};
use crate::stress::model::StressTesting;
use crate::ui::{IconName, method_tag};

const COUNTER_WIDTH: Rems = rems(7.);
const PROGRESS_HEIGHT: Rems = rems(0.125);

impl StressTesting {
    pub(super) fn render_run_bar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let request = self.request(cx);
        let url = self.url_input(&request.url, window, cx).clone();
        let button = Button::new("stress-run").small();
        let button = if self.is_running() {
            button.danger().icon(IconName::Stop).label("Stop")
        } else {
            button.primary().icon(IconName::Send).label("Start")
        };
        let progress = match self.is_running() {
            true => self.elapsed.as_secs_f64() / self.plan.seconds as f64,
            false => 0.,
        };
        v_flex()
            .flex_none()
            .w_full()
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(rems(14.))
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(
                                Input::new(&url)
                                    .small()
                                    .disabled(true)
                                    .prefix(method_tag(&request.method)),
                            ),
                    )
                    .child(counter("Per second", self.rate_input(), cx))
                    .child(counter("Seconds", self.seconds_input(), cx))
                    .child(button.on_click(cx.listener(|this, _, _, cx| this.toggle(cx)))),
            )
            .child(meter(
                progress as f32,
                PROGRESS_HEIGHT,
                cx.theme().primary,
                cx.theme().border,
            ))
    }
}

fn counter(label: &'static str, input: &Entity<InputState>, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .flex_none()
        .gap_2()
        .child(caption(label, cx))
        .child(NumberInput::new(input).small().w(COUNTER_WIDTH))
}
