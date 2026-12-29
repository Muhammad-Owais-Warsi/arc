use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{caption, format};
use crate::response::ResponsePanel;
use crate::stress::model::{Progress, StressTesting};
use crate::stress::report::{Summary, Times};
use crate::ui::IconName;

const NOTHING: &str = "–";

impl StressTesting {
    pub(super) fn render_summary(&self, cx: &App) -> impl IntoElement + use<> {
        let now = figures(&self.report.summary);
        let before = self.baseline().map(|baseline| figures(&baseline.report.summary));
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
                    .children(now.into_iter().enumerate().map(|(ix, figure)| {
                        let was = before.as_ref().map(|before| &before[ix]);
                        let color = (figure.label == "Failed" && figure.amount > 0.).then(|| cx.theme().danger);
                        v_flex()
                            .flex_1()
                            .min_w(rems(6.5))
                            .px_4()
                            .py_2()
                            .gap_0p5()
                            .child(caption(figure.label, cx))
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .when_some(color, |this, color| this.text_color(color))
                                    .child(figure.text.clone()),
                            )
                            .children(was.map(|was| {
                                let change_color = match figure.compared_with(was) {
                                    Some(Change::Better) => cx.theme().success,
                                    Some(Change::Worse) => cx.theme().danger,
                                    None => cx.theme().muted_foreground,
                                };
                                div()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(change_color)
                                    .child(format!("was {}", was.text))
                            }))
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

const NOTICEABLE: f64 = 0.05;

#[derive(Clone, Copy, PartialEq)]
enum Better {
    Lower,
    Higher,
    Either,
}

enum Change {
    Better,
    Worse,
}

struct Figure {
    label: &'static str,
    text: String,
    amount: f64,
    better: Better,
}

impl Figure {
    fn compared_with(&self, before: &Figure) -> Option<Change> {
        let scale = self.amount.abs().max(before.amount.abs());
        if self.better == Better::Either || scale == 0. || (self.amount - before.amount).abs() / scale < NOTICEABLE {
            return None;
        }
        let rose = self.amount > before.amount;
        Some(match (self.better, rose) {
            (Better::Lower, false) | (Better::Higher, true) => Change::Better,
            _ => Change::Worse,
        })
    }
}

fn figures(summary: &Summary) -> Vec<Figure> {
    let time = |label, pick: fn(&Times) -> f64| Figure {
        label,
        text: summary.times.as_ref().map_or(NOTHING.into(), |times| format::time(pick(times))),
        amount: summary.times.as_ref().map_or(0., pick),
        better: Better::Lower,
    };
    let failed = match summary.failed {
        0 => "0".to_string(),
        failed => format!("{} ({})", format::count(failed), format::percent(summary.failed_share())),
    };
    vec![
        Figure {
            label: "Requests",
            text: format::count(summary.count),
            amount: summary.count as f64,
            better: Better::Either,
        },
        Figure {
            label: "Failed",
            text: failed,
            amount: summary.failed_share(),
            better: Better::Lower,
        },
        Figure {
            label: "Actual rate",
            text: summary.rate.map_or(NOTHING.into(), |rate| format!("{rate:.1}/s")),
            amount: summary.rate.unwrap_or_default(),
            better: Better::Higher,
        },
        time("Average", |times| times.average),
        time("p50", |times| times.p50),
        time("p95", |times| times.p95),
        time("p99", |times| times.p99),
        time("Slowest", |times| times.slowest),
        Figure {
            label: "Received",
            text: ResponsePanel::format_size(summary.bytes),
            amount: summary.bytes as f64,
            better: Better::Either,
        },
    ]
}
