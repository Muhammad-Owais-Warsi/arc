use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{caption, format};
use crate::response::ResponsePanel;
use crate::stress::model::{Progress, StressTesting};
use crate::stress::report::Times;
use crate::ui::IconName;

const NOTHING: &str = "–";

impl StressTesting {
    pub(super) fn render_summary(&self, cx: &App) -> impl IntoElement + use<> {
        let summary = &self.report.summary;
        let time = |pick: fn(&Times) -> f64| {
            summary
                .times
                .as_ref()
                .map_or(NOTHING.into(), |times| format::time(pick(times)))
        };
        let failed = match summary.failed {
            0 => "0".to_string(),
            failed => format!(
                "{} ({})",
                format::count(failed),
                format::percent(summary.failed_share())
            ),
        };
        let failed_color = (summary.failed > 0).then(|| cx.theme().danger);
        let rate = summary
            .rate
            .map_or(NOTHING.into(), |rate| format!("{rate:.1}/s"));
        let figures = [
            ("Requests", format::count(summary.count), None),
            ("Failed", failed, failed_color),
            ("Actual rate", rate, None),
            ("Average", time(|times| times.average), None),
            ("p50", time(|times| times.p50), None),
            ("p95", time(|times| times.p95), None),
            ("p99", time(|times| times.p99), None),
            ("Slowest", time(|times| times.slowest), None),
            ("Received", ResponsePanel::format_size(summary.bytes), None),
        ];
        let border = cx.theme().border;
        v_flex()
            .flex_none()
            .w_full()
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .border_b_1()
                    .border_color(border)
                    .children(figures.map(|(label, value, color)| {
                        v_flex()
                            .flex_1()
                            .min_w(rems(6.5))
                            .px_4()
                            .py_2()
                            .gap_0p5()
                            .child(caption(label, cx))
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .when_some(color, |this, color| this.text_color(color))
                                    .child(value),
                            )
                    })),
            )
            .children(self.remark().map(|remark| {
                h_flex()
                    .gap_2()
                    .px_4()
                    .py_1p5()
                    .border_b_1()
                    .border_color(border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(Icon::new(IconName::Info).xsmall())
                    .child(remark)
            }))
    }

    pub(in crate::stress) fn remark(&self) -> Option<String> {
        match self.progress {
            Progress::Stopped => {
                let stopped = format!("Stopped after {:.1} seconds", self.elapsed.as_secs_f64());
                Some(match self.report.summary.waiting {
                    0 => stopped,
                    waiting => format!("{stopped}, with {waiting} still waiting for an answer"),
                })
            }
            Progress::Finished if self.report.summary.fell_behind(&self.plan) => Some(format!(
                "This computer could not send {} a second, so the server saw less load than you asked for",
                self.plan.rate
            )),
            _ => None,
        }
    }
}
