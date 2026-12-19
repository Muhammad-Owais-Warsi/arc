use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{caption, format, meter};
use crate::response::ResponsePanel;
use crate::stress::model::StressTesting;
use crate::stress::sample::{Outcome, Sample};
use crate::ui::{GhostButton, IconName};

const DETAIL_WIDTH: Rems = rems(20.);
const BAR_HEIGHT: Rems = rems(0.375);

impl StressTesting {
    pub(super) fn render_detail(
        &self,
        sample: &Sample,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let total = sample.total_ms();
        let standing = sample.response_time().map(|time| {
            let part = format::percent(self.report.slower_than(time));
            caption(format!("Slower than {part} of requests"), cx)
        });
        let heading = match sample.outcome {
            Outcome::Answered(_) => "Response",
            _ => "What happened",
        };
        let theme = cx.theme();
        let border = theme.border;
        let outcome_color = match sample.outcome.is_success() {
            true => theme.success,
            false => theme.danger,
        };
        let bar = |label, time, color| timing(label, time, total, color, cx);
        v_flex()
            .id("stress-detail")
            .flex_none()
            .w(DETAIL_WIDTH)
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .border_l_1()
            .border_color(border)
            .text_sm()
            .child(
                h_flex()
                    .flex_none()
                    .h_8()
                    .gap_2()
                    .pl_4()
                    .pr_1()
                    .border_b_1()
                    .border_color(border)
                    .child(div().child(format!("#{}", sample.number)))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_color(outcome_color)
                            .child(sample.outcome.label()),
                    )
                    .child(
                        Button::new("stress-detail-close")
                            .ghost_on_panel(cx)
                            .small()
                            .size(crate::ui::metrics::button::size())
                            .icon(IconName::X)
                            .on_click(cx.listener(|this, _, _, cx| this.inspect(None, cx))),
                    ),
            )
            .child(
                v_flex()
                    .flex_none()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .child(bar("Waiting", sample.wait_ms, theme.chart_2))
                    .child(bar("Download", sample.download_ms, theme.chart_3))
                    .child(fact("Total", format::time(total), cx))
                    .children(standing)
                    .child(fact("Sent at", format!("{:.2}s", sample.sent_at), cx))
                    .child(fact("Size", ResponsePanel::format_size(sample.size), cx)),
            )
            .when(!sample.detail.is_empty(), |this| {
                this.child(
                    v_flex()
                        .flex_none()
                        .gap_2()
                        .px_4()
                        .py_3()
                        .border_t_1()
                        .border_color(border)
                        .child(caption(heading, cx))
                        .child(sample.detail.clone()),
                )
            })
    }
}

fn fact(label: &'static str, value: String, cx: &App) -> Div {
    h_flex()
        .justify_between()
        .child(div().text_color(cx.theme().muted_foreground).child(label))
        .child(value)
}

fn timing(label: &'static str, time: f64, total: f64, color: Hsla, cx: &App) -> Div {
    let part = if total > 0. { time / total } else { 0. };
    v_flex()
        .gap_1p5()
        .child(fact(label, format::time(time), cx))
        .child(meter(
            part as f32,
            BAR_HEIGHT,
            color,
            cx.theme().list_active,
        ))
}
