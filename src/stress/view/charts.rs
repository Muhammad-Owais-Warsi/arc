use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::chart::{AreaChart, BarChart};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::format;
use crate::stress::model::StressTesting;
use crate::stress::report::{Band, Moment, Times, axis_top, share};
use crate::stress::rows::{Filter, Span};
use crate::ui::tokens::alpha;

pub(super) const CHART_HEIGHT: Rems = rems(7.);
const PANEL_WIDTH: Rems = rems(24.);
const LABELLED_POINTS: usize = 6;
const LABELLED_BANDS: usize = 5;
const WIDEST_BAR: Pixels = px(64.);
const FILL: f32 = 0.15;
const BEFORE_OPACITY: f32 = 0.6;

struct Point {
    moment: Moment,
    before: Option<f64>,
}

type Hovered = Rc<Cell<Option<Span>>>;

impl StressTesting {
    pub(super) fn render_charts(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let by_time = hovered("stress-times-hovered", window, cx);
        let by_rate = hovered("stress-rate-hovered", window, cx);
        let by_band = hovered("stress-band-hovered", window, cx);
        let theme = cx.theme();
        let (p50, p95, p99) = (theme.chart_3, theme.chart_2, theme.chart_4);
        let before = theme.muted_foreground.opacity(BEFORE_OPACITY);
        let (sent, failed) = (theme.chart_2, theme.danger);
        let times = self.times_chart([p50, p95, p99, before], by_time.clone());
        let rates = self.rate_chart(sent, failed, by_rate.clone());
        let bands = self.band_chart(sent, by_band.clone());
        let mut times_legend = vec![("p50", p50), ("p95", p95), ("p99", p99)];
        if self.baseline().is_some() {
            times_legend.push(("Before p95", before));
        }
        let rates_legend = [("Sent", sent), ("Failed", failed)];
        let in_moment: fn(&mut Filter, Span) = |filter, span| filter.sent = Some(span);
        let in_band: fn(&mut Filter, Span) = |filter, span| filter.time = Some(span);
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_stretch()
            .w_full()
            .child(
                chart_panel("Response time", &times_legend, cx).child(clickable(
                    "stress-times",
                    by_time,
                    in_moment,
                    times,
                    cx,
                )),
            )
            .child(
                chart_panel("Requests per second", &rates_legend, cx).child(clickable(
                    "stress-rate",
                    by_rate,
                    in_moment,
                    rates,
                    cx,
                )),
            )
            .child(
                chart_panel("How long requests took", &[], cx).child(clickable(
                    "stress-bands",
                    by_band,
                    in_band,
                    bands,
                    cx,
                )),
            )
            .child(chart_panel("Results", &[], cx).child(self.render_outcomes(cx)))
    }

    fn times_chart(&self, colors: [Hsla; 4], hovered: Hovered) -> AnyElement {
        let mut moments = self.report.moments.clone();
        while moments.last().is_some_and(|moment| moment.times.is_none()) {
            moments.pop();
        }
        let earlier = self.baseline().map(|baseline| baseline.report.moments.as_slice()).unwrap_or_default();
        let points: Vec<Point> = moments
            .into_iter()
            .enumerate()
            .map(|(ix, moment)| Point {
                moment,
                before: earlier.get(ix).and_then(|moment| moment.times).map(|times| times.p95),
            })
            .collect();
        let Some(slowest) = points
            .iter()
            .flat_map(|point| [point.moment.times.map(|times| times.p99), point.before])
            .flatten()
            .reduce(f64::max)
        else {
            return chart_gap("No response times to show");
        };
        let pick = |pick: fn(&Times) -> f64| {
            move |point: &Point| point.moment.times.as_ref().map_or(0., pick)
        };
        let [p50, p95, p99, before] = colors;
        let compared = self.baseline().is_some();
        let chart = AreaChart::new(points)
            .id("stress-times-chart")
            .x(|point: &Point| format::moment(point.moment.from))
            .y(pick(|times| times.p50))
            .stroke(p50)
            .fill(transparent_black())
            .name("p50")
            .y(pick(|times| times.p95))
            .stroke(p95)
            .fill(transparent_black())
            .name("p95")
            .y(pick(|times| times.p99))
            .stroke(p99)
            .fill(transparent_black())
            .name("p99");
        let chart = match compared {
            true => chart
                .y(|point: &Point| point.before.unwrap_or_default())
                .stroke(before)
                .fill(transparent_black())
                .name("Before p95"),
            false => chart,
        };
        chart
            .linear()
            .appear(false)
            .point_count(self.plan.moment_count())
            .x_tick_count(LABELLED_POINTS)
            .y_axis(true)
            .y_domain(0., axis_top(slowest))
            .y_padding(0., 0.)
            .y_tick_format(format::time)
            .tooltip_title(move |point| note_moment(&point.moment, &hovered))
            .tooltip_value(|point, series, value| match (series, point.moment.times, point.before) {
                (3, _, Some(_)) => format::time(value).into(),
                (3, _, None) => "No answer".into(),
                (_, Some(_), _) => format::time(value).into(),
                (_, None, _) => "No answer".into(),
            })
            .accessibility_label("Response time during the test, as p50, p95 and p99")
            .into_any_element()
    }

    fn rate_chart(&self, sent: Hsla, failed: Hsla, hovered: Hovered) -> AnyElement {
        if self.report.moments.is_empty() {
            return chart_gap("Nothing to show yet");
        }
        let busiest = self
            .report
            .moments
            .iter()
            .map(|moment| moment.per_second(moment.sent))
            .fold(self.plan.rate as f64, f64::max);
        AreaChart::new(self.report.moments.clone())
            .id("stress-rate-chart")
            .x(|moment: &Moment| format::moment(moment.from))
            .y(|moment: &Moment| moment.per_second(moment.sent))
            .stroke(sent)
            .fill(alpha(sent, FILL))
            .name("Sent")
            .y(|moment: &Moment| moment.per_second(moment.failed))
            .stroke(failed)
            .fill(alpha(failed, FILL))
            .name("Failed")
            .linear()
            .appear(false)
            .point_count(self.plan.moment_count())
            .x_tick_count(LABELLED_POINTS)
            .y_axis(true)
            .tooltip_title(move |moment| note_moment(moment, &hovered))
            .y_domain(0., axis_top(busiest))
            .y_padding(0., 0.)
            .tooltip_value(|_, _, value| format!("{value:.0}/s").into())
            .accessibility_label("Requests sent and failed each second")
            .into_any_element()
    }

    fn band_chart(&self, color: Hsla, hovered: Hovered) -> AnyElement {
        if self.report.bands.is_empty() {
            return chart_gap("No response times to show");
        }
        let total = self.report.sorted_times.len();
        BarChart::new(self.report.bands.clone())
            .id("stress-band-chart")
            .band(band_label)
            .value(|band: &Band| band.count as f64)
            .fill(move |_, _, _, _| color)
            .name("Requests")
            .appear(false)
            .padding_inner(FILL)
            .max_band_width(WIDEST_BAR)
            .band_tick_count(LABELLED_BANDS)
            .value_axis(true)
            .tooltip_title(move |band| {
                let span = Span {
                    from: band.from,
                    to: band.to,
                };
                hovered.set(Some(span));
                span_label(&span).into()
            })
            .tooltip_value(move |band, _| {
                let part = format::percent(share(band.count, total));
                format!("{} ({part})", format::count(band.count)).into()
            })
            .accessibility_label("How many requests took how long")
            .into_any_element()
    }
}

fn clickable(
    id: &'static str,
    hovered: Hovered,
    choose: fn(&mut Filter, Span),
    chart: AnyElement,
    cx: &mut Context<StressTesting>,
) -> impl IntoElement + use<> {
    let left = hovered.clone();
    div()
        .id(id)
        .w_full()
        .h(CHART_HEIGHT)
        .cursor_pointer()
        .on_hover(move |is_inside, _, _| {
            if !is_inside {
                left.set(None);
            }
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(span) = hovered.get() {
                let mut filter = this.filter.clone();
                choose(&mut filter, span);
                this.narrow(filter, cx);
            }
        }))
        .child(chart)
}

fn hovered(id: &'static str, window: &mut Window, cx: &mut App) -> Hovered {
    window
        .use_keyed_state(id, cx, |_, _| Hovered::default())
        .read(cx)
        .clone()
}

fn note_moment(moment: &Moment, hovered: &Hovered) -> SharedString {
    hovered.set(Some(Span {
        from: moment.from,
        to: Some(moment.to),
    }));
    let (from, to) = (format::moment(moment.from), format::moment(moment.to));
    format!("{from} to {to}").into()
}

fn band_label(band: &Band) -> String {
    let from = format::time(band.from);
    match band.to {
        Some(_) => from,
        None => format!("{from}+"),
    }
}

pub(super) fn span_label(span: &Span) -> String {
    let from = format::time(span.from);
    match span.to {
        Some(to) => format!("{from} to {}", format::time(to)),
        None => format!("{from} or more"),
    }
}

fn chart_gap(text: &'static str) -> AnyElement {
    h_flex()
        .size_full()
        .justify_center()
        .text_sm()
        .child(text)
        .into_any_element()
}

fn chart_panel(title: &'static str, legend: &[(&'static str, Hsla)], cx: &App) -> Div {
    let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
    v_flex()
        .flex_1()
        .min_w(PANEL_WIDTH)
        .gap_2()
        .px_4()
        .py_2()
        .border_b_1()
        .border_r_1()
        .border_color(border)
        .child(
            h_flex()
                .justify_between()
                .child(div().text_sm().child(title))
                .child(
                    h_flex()
                        .gap_3()
                        .children(legend.iter().map(|(name, color)| {
                            h_flex()
                                .gap_1p5()
                                .text_xs()
                                .text_color(muted)
                                .child(div().size_2().rounded_full().bg(*color))
                                .child(*name)
                        })),
                ),
        )
}
