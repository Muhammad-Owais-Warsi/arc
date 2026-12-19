use std::fmt::Write;

use serde_json::{Value, json};

use super::digest::digest;
use super::format;
use super::report::{Moment, Plan, Report, Times, axis_top, share};
use super::rows::{Filter, Sort, rows};
use super::sample::{Outcome, Sample};

const NOTHING: &str = "–";
const LABELLED_POINTS: usize = 6;
const LABELLED_BANDS: usize = 5;
const AXIS_LINES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Summary,
    Html,
    Json,
    Csv,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Summary => "md",
            Format::Html => "html",
            Format::Json => "json",
            Format::Csv => "csv",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Summary => "Summary",
            Format::Html => "HTML report",
            Format::Json => "JSON",
            Format::Csv => "CSV",
        }
    }
}

pub struct Look {
    pub ui_font: String,
    pub mono_font: String,
    pub font_faces: String,
    pub font_size: f32,
    pub radius: f32,
    pub background: String,
    pub foreground: String,
    pub muted: String,
    pub border: String,
    pub input: String,
    pub secondary: String,
    pub table_head: String,
    pub table_head_foreground: String,
    pub row_border: String,
    pub hover: String,
    pub active: String,
    pub success: String,
    pub danger: String,
    pub method: String,
    pub primary: String,
    pub primary_foreground: String,
    pub divider: String,
    pub tint: String,
    pub grid: String,
    pub input_background: String,
    pub icons: Icons,
    pub p50: String,
    pub p95: String,
    pub p99: String,
    pub sent: String,
    pub failed: String,
}

pub struct Run<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub state: &'a str,
    pub remark: Option<String>,
    pub exported_at: &'a str,
    pub version: &'a str,
    pub plan: &'a Plan,
    pub report: &'a Report,
    pub samples: &'a [Sample],
}

impl Run<'_> {
    pub fn render(&self, format: Format, look: &Look) -> String {
        match format {
            Format::Summary => self.summary(),
            Format::Html => self.html(look),
            Format::Json => serde_json::to_string_pretty(&self.json()).unwrap_or_default(),
            Format::Csv => self.csv(),
        }
    }

    fn title(&self) -> String {
        format!("{} {}", self.method, self.url)
    }

    fn time(&self, pick: fn(&Times) -> f64) -> String {
        self.report
            .summary
            .times
            .as_ref()
            .map_or(NOTHING.into(), |times| format::time(pick(times)))
    }

    fn failed(&self) -> String {
        let summary = &self.report.summary;
        match summary.failed {
            0 => "0".into(),
            failed => format!(
                "{} ({})",
                format::count(failed),
                format::percent(summary.failed_share())
            ),
        }
    }

    fn figures(&self) -> [(&'static str, String); 9] {
        let summary = &self.report.summary;
        [
            ("Requests", format::count(summary.count)),
            ("Failed", self.failed()),
            (
                "Actual rate",
                summary.rate.map_or(NOTHING.into(), |rate| format!("{rate:.1}/s")),
            ),
            ("Average", self.time(|times| times.average)),
            ("p50", self.time(|times| times.p50)),
            ("p95", self.time(|times| times.p95)),
            ("p99", self.time(|times| times.p99)),
            ("Slowest", self.time(|times| times.slowest)),
            ("Received", format::size(summary.bytes)),
        ]
    }

    pub fn summary(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "## Stress test: {}", cell(&self.title()));
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "{} requests a second for {} seconds ({} planned), {}.",
            self.plan.rate,
            self.plan.seconds,
            format::count(self.plan.total()),
            self.state.to_lowercase()
        );
        if let Some(remark) = &self.remark {
            let _ = writeln!(out);
            let _ = writeln!(out, "{remark}.");
        }
        let figures = self.figures();
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| {} |",
            figures.iter().map(|(label, _)| *label).collect::<Vec<_>>().join(" | ")
        );
        let _ = writeln!(out, "|{}", "---|".repeat(figures.len()));
        let _ = writeln!(
            out,
            "| {} |",
            figures
                .iter()
                .map(|(_, value)| cell(value))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        if !self.report.outcomes.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(out, "| Result | Count | Share | Between |");
            let _ = writeln!(out, "|---|---|---|---|");
            for group in &self.report.outcomes {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {:.1}s and {:.1}s |",
                    cell(&group.outcome.label()),
                    format::count(group.count),
                    format::percent(share(group.count, self.report.summary.count)),
                    group.first_at,
                    group.last_at
                );
            }
        }
        out
    }

    pub fn json(&self) -> Value {
        let mut value = digest(self.report, self.plan, self.state);
        let requests: Vec<Value> = self
            .samples
            .iter()
            .map(|sample| {
                json!({
                    "number": sample.number,
                    "sent_at_seconds": sample.sent_at,
                    "result": sample.outcome.label(),
                    "status": status(sample.outcome),
                    "waiting_ms": sample.wait_ms,
                    "download_ms": sample.download_ms,
                    "total_ms": sample.total_ms(),
                    "size_bytes": sample.size,
                    "detail": sample.detail,
                })
            })
            .collect();
        if let Value::Object(fields) = &mut value {
            fields.insert("arc_version".into(), json!(self.version));
            fields.insert("exported_at".into(), json!(self.exported_at));
            fields.insert(
                "request".into(),
                json!({"method": self.method, "url": self.url}),
            );
            fields.insert("requests".into(), Value::Array(requests));
        }
        value
    }

    pub fn csv(&self) -> String {
        let mut out = String::from(
            "number,sent_at_seconds,result,status,waiting_ms,download_ms,total_ms,size_bytes,detail\n",
        );
        for sample in self.samples {
            let _ = writeln!(
                out,
                "{},{:.3},{},{},{:.1},{:.1},{:.1},{},{}",
                sample.number,
                sample.sent_at,
                csv_field(&sample.outcome.label()),
                status(sample.outcome).map_or(String::new(), |code| code.to_string()),
                sample.wait_ms,
                sample.download_ms,
                sample.total_ms(),
                sample.size,
                csv_field(&sample.detail)
            );
        }
        out
    }

    pub fn html(&self, look: &Look) -> String {
        let mut page = String::new();
        page.push_str(&self.run_bar(look));
        page.push_str(&self.figure_strip());
        if let Some(remark) = &self.remark {
            let _ = write!(
                page,
                "<div class=\"remark\"><span class=\"icon tiny\">{}</span>{}</div>",
                look.icons.info,
                escape(remark)
            );
        }
        page.push_str("<div class=\"charts\">");
        page.push_str(&self.times_panel(look));
        page.push_str(&self.rate_panel(look));
        page.push_str(&self.bands_panel());
        page.push_str(&self.results_panel());
        page.push_str("</div>");
        page.push_str(&self.listing(look));
        let _ = write!(
            page,
            "<footer>{} · exported from Arc {} on {}</footer>",
            escape(&capitalised(self.state)),
            escape(self.version),
            escape(self.exported_at)
        );
        format!(
            "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Stress test: {}</title><style>{}{}</style></head><body><main>{}</main></body></html>",
            escape(&self.title()),
            look.font_faces,
            style(look),
            page
        )
    }

    fn run_bar(&self, look: &Look) -> String {
        let counter = |label: &str, value: String| {
            format!(
                "<div class=\"counter\"><span class=\"caption\">{label}</span><span class=\"number\"><span class=\"step\">{}</span><span class=\"digits\">{value}</span><span class=\"step\">{}</span></span></div>",
                look.icons.minus, look.icons.plus
            )
        };
        format!(
            "<div class=\"bar\"><div class=\"url\"><span class=\"tag\">{}</span><span class=\"address\">{}</span></div>{}{}<div class=\"split\"><span class=\"start\"><span class=\"icon\">{}</span>Start</span><span class=\"more\"><span class=\"icon\">{}</span></span></div></div><div class=\"progress\"></div>",
            escape(self.method),
            escape(self.url),
            counter("Per second", self.plan.rate.to_string()),
            counter("Seconds", self.plan.seconds.to_string()),
            look.icons.send,
            look.icons.chevron_down
        )
    }

    fn figure_strip(&self) -> String {
        let mut out = String::from("<div class=\"figures\">");
        for (label, value) in self.figures() {
            let warn = label == "Failed" && self.report.summary.failed > 0;
            let _ = write!(
                out,
                "<div class=\"figure\"><span class=\"caption\">{}</span><span class=\"value{}\">{}</span></div>",
                label,
                if warn { " danger" } else { "" },
                escape(&value)
            );
        }
        out.push_str("</div>");
        out
    }

    fn times_panel(&self, look: &Look) -> String {
        let mut moments: Vec<&Moment> = self.report.moments.iter().collect();
        while moments.last().is_some_and(|moment| moment.times.is_none()) {
            moments.pop();
        }
        let legend = [("p50", &look.p50), ("p95", &look.p95), ("p99", &look.p99)];
        let Some(slowest) = moments
            .iter()
            .filter_map(|moment| moment.times.map(|times| times.p99))
            .reduce(f64::max)
        else {
            return panel("Response time", &legend, gap("No response times to show"));
        };
        let top = axis_top(slowest);
        let count = self.plan.moment_count().max(moments.len());
        let picks: [(&String, fn(&Times) -> f64); 3] = [
            (&look.p50, |times| times.p50),
            (&look.p95, |times| times.p95),
            (&look.p99, |times| times.p99),
        ];
        let mut lines = String::new();
        for (color, pick) in picks {
            let values: Vec<f64> = moments
                .iter()
                .map(|moment| moment.times.as_ref().map_or(0., pick))
                .collect();
            lines.push_str(&polyline(&values, count, top, color, false));
        }
        let ticks = point_ticks(&moments, count);
        panel(
            "Response time",
            &legend,
            framed(&svg(&lines), top, format::time, &ticks, false),
        )
    }

    fn rate_panel(&self, look: &Look) -> String {
        let legend = [("Sent", &look.sent), ("Failed", &look.failed)];
        if self.report.moments.is_empty() {
            return panel("Requests per second", &legend, gap("Nothing to show yet"));
        }
        let busiest = self
            .report
            .moments
            .iter()
            .map(|moment| moment.per_second(moment.sent))
            .fold(self.plan.rate as f64, f64::max);
        let top = axis_top(busiest);
        let count = self.plan.moment_count().max(self.report.moments.len());
        let mut areas = String::new();
        for (color, pick) in [
            (&look.sent, (|moment: &Moment| moment.sent) as fn(&Moment) -> usize),
            (&look.failed, |moment: &Moment| moment.failed),
        ] {
            let values: Vec<f64> = self
                .report
                .moments
                .iter()
                .map(|moment| moment.per_second(pick(moment)))
                .collect();
            areas.push_str(&polyline(&values, count, top, color, true));
        }
        let moments: Vec<&Moment> = self.report.moments.iter().collect();
        let ticks = point_ticks(&moments, count);
        panel(
            "Requests per second",
            &legend,
            framed(&svg(&areas), top, trimmed, &ticks, false),
        )
    }

    fn bands_panel(&self) -> String {
        let bands = &self.report.bands;
        if bands.is_empty() {
            return panel("How long requests took", &[], gap("No response times to show"));
        }
        let most = bands.iter().map(|band| band.count).max().unwrap_or(1).max(1);
        let top = axis_top(most as f64);
        let total = self.report.sorted_times.len();
        let mut bars = String::from("<div class=\"bars\">");
        for band in bands {
            let label = match band.to {
                Some(to) => format!("{} to {}", format::time(band.from), format::time(to)),
                None => format!("{} or more", format::time(band.from)),
            };
            let _ = write!(
                bars,
                "<div class=\"slot\" title=\"{}: {} ({})\"><i style=\"height:{:.2}%\"></i></div>",
                escape(&label),
                format::count(band.count),
                format::percent(share(band.count, total)),
                band.count as f64 / top * 100.
            );
        }
        bars.push_str("</div>");
        let count = bands.len();
        let ticks: Vec<(f64, &str, String)> = spread(count, LABELLED_BANDS)
            .into_iter()
            .map(|ix| {
                let band = &bands[ix];
                let text = match band.to {
                    Some(_) => format::time(band.from),
                    None => format!("{}+", format::time(band.from)),
                };
                ((ix as f64 + 0.5) / count as f64 * 100., "at-mid", text)
            })
            .collect();
        panel(
            "How long requests took",
            &[],
            framed(&bars, top, trimmed, &ticks, true),
        )
    }

    fn results_panel(&self) -> String {
        let mut rows = String::from("<div class=\"outcomes\">");
        for group in &self.report.outcomes {
            let part = share(group.count, self.report.summary.count);
            let _ = write!(
                rows,
                "<div class=\"outcome\"><div class=\"line\"><span class=\"grow\">{}</span><span>{}</span><span class=\"share\">{}</span></div><div class=\"meter\"><i class=\"{}\" style=\"width:{:.2}%\"></i></div></div>",
                escape(&group.outcome.label()),
                format::count(group.count),
                format::percent(part),
                if group.outcome.is_success() { "good" } else { "bad" },
                part
            );
        }
        rows.push_str("</div>");
        panel("Results", &[], rows)
    }

    fn listing(&self, look: &Look) -> String {
        let mut out = String::from(
            "<section class=\"listing\"><input type=\"radio\" name=\"listing\" id=\"show-requests\" checked><input type=\"radio\" name=\"listing\" id=\"show-slowest\"><input type=\"radio\" name=\"listing\" id=\"show-errors\"><div class=\"listing-bar\"><div class=\"segmented\"><label for=\"show-requests\">Requests</label><label for=\"show-slowest\">Slowest</label><label for=\"show-errors\">Errors</label></div></div>",
        );
        let _ = write!(
            out,
            "<div class=\"list requests\">{}</div><div class=\"list slowest\">{}</div><div class=\"list errors\">{}</div></section>",
            self.table(Sort::IN_ORDER, 0, &look.icons.arrow_up),
            self.table(Sort::SLOWEST, 5, &look.icons.arrow_down),
            self.errors()
        );
        out
    }

    fn table(&self, sort: Sort, sorted: usize, arrow: &str) -> String {
        let columns = ["#", "Sent", "Result", "Wait", "Download", "Total", "Size"];
        let mut out = String::from("<div class=\"scroll\"><div class=\"table\"><div class=\"row head\">");
        for (ix, label) in columns.iter().enumerate() {
            let mark = if ix == sorted {
                format!("<span class=\"icon tiny\">{arrow}</span>")
            } else {
                String::new()
            };
            let _ = write!(out, "<div class=\"cell c{ix}\">{label}{mark}</div>");
        }
        out.push_str("</div>");
        for ix in rows(self.samples, &Filter::default(), sort) {
            let sample = &self.samples[ix];
            let texts = [
                sample.number.to_string(),
                format!("{:.2}s", sample.sent_at),
                sample.outcome.label(),
                format::time(sample.wait_ms),
                format::time(sample.download_ms),
                format::time(sample.total_ms()),
                format::size(sample.size),
            ];
            let _ = write!(out, "<div class=\"row\" title=\"{}\">", escape(&sample.detail));
            for (column, text) in texts.iter().enumerate() {
                let tone = match column {
                    0 | 1 => " dim",
                    2 if !sample.outcome.is_success() => " danger",
                    _ => "",
                };
                let _ = write!(
                    out,
                    "<div class=\"cell c{column}{tone}\"><span>{}</span></div>",
                    escape(text)
                );
            }
            out.push_str("</div>");
        }
        out.push_str("</div></div>");
        out
    }

    fn errors(&self) -> String {
        let failed: Vec<_> = self
            .report
            .outcomes
            .iter()
            .filter(|group| !group.outcome.is_success())
            .collect();
        if failed.is_empty() {
            return "<div class=\"empty\">No request has failed</div>".into();
        }
        let mut out = String::new();
        for group in failed {
            let example = group.example.lines().last().unwrap_or_default();
            let _ = write!(
                out,
                "<div class=\"error\"><div class=\"line\"><span class=\"danger\">{}: {}</span><span class=\"dim\">{} of all requests, between {:.1}s and {:.1}s</span></div><div class=\"dim truncate\">{}</div></div>",
                escape(&group.outcome.label()),
                format::count(group.count),
                format::percent(share(group.count, self.report.summary.count)),
                group.first_at,
                group.last_at,
                escape(example)
            );
        }
        out
    }
}

pub struct Icons {
    pub send: String,
    pub chevron_down: String,
    pub info: String,
    pub minus: String,
    pub plus: String,
    pub arrow_up: String,
    pub arrow_down: String,
}

fn point_ticks(moments: &[&Moment], count: usize) -> Vec<(f64, &'static str, String)> {
    let last = count.saturating_sub(1).max(1) as f64;
    spread(count, LABELLED_POINTS)
        .into_iter()
        .filter(|ix| *ix < moments.len())
        .map(|ix| {
            let anchor = match ix {
                0 => "at-start",
                ix if ix + 1 == count => "at-end",
                _ => "at-mid",
            };
            (ix as f64 / last * 100., anchor, format::moment(moments[ix].from))
        })
        .collect()
}

fn panel(title: &str, legend: &[(&str, &String)], body: String) -> String {
    let mut keys = String::new();
    for (name, color) in legend {
        let _ = write!(keys, "<span class=\"key\"><i style=\"background:{color}\"></i>{name}</span>");
    }
    format!(
        "<div class=\"panel\"><div class=\"panel-head\"><span>{}</span><span class=\"keys\">{}</span></div>{}</div>",
        escape(title),
        keys,
        body
    )
}

fn gap(text: &str) -> String {
    format!("<div class=\"chart gap\">{}</div>", escape(text))
}

fn svg(shapes: &str) -> String {
    format!("<svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" aria-hidden=\"true\">{shapes}</svg>")
}

fn framed(
    body: &str,
    top: f64,
    label: fn(f64) -> String,
    ticks: &[(f64, &str, String)],
    wide_axis: bool,
) -> String {
    let mut axis = format!("<div class=\"axis{}\">", if wide_axis { " wide" } else { "" });
    for line in (0..=AXIS_LINES).rev() {
        let _ = write!(
            axis,
            "<span style=\"top:{:.2}%\">{}</span>",
            100. - line as f64 / AXIS_LINES as f64 * 100.,
            escape(&label(top * line as f64 / AXIS_LINES as f64))
        );
    }
    axis.push_str("</div>");
    let mut grid = String::from("<div class=\"grid\">");
    for line in 1..=AXIS_LINES {
        let _ = write!(
            grid,
            "<i style=\"top:{:.2}%\"></i>",
            100. - line as f64 / AXIS_LINES as f64 * 100.
        );
    }
    grid.push_str("</div>");
    let mut labels = String::from("<div class=\"ticks\">");
    for (at, anchor, text) in ticks {
        let _ = write!(
            labels,
            "<span class=\"{anchor}\" style=\"left:{at:.2}%\">{}</span>",
            escape(text)
        );
    }
    labels.push_str("</div>");
    format!(
        "<div class=\"chart\">{axis}<div class=\"area\">{grid}{body}</div><span></span>{labels}</div>"
    )
}

fn polyline(values: &[f64], count: usize, top: f64, color: &str, filled: bool) -> String {
    let last = count.max(values.len()).saturating_sub(1).max(1) as f64;
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(ix, value)| {
            let x = ix as f64 / last * 100.;
            let y = 100. - (value / top).clamp(0., 1.) * 100.;
            format!("{x:.2},{y:.2}")
        })
        .collect();
    let mut out = String::new();
    if filled && !points.is_empty() {
        let end = (values.len().saturating_sub(1)) as f64 / last * 100.;
        let _ = write!(
            out,
            "<polygon fill=\"{color}\" fill-opacity=\"0.15\" stroke=\"none\" points=\"0,100 {} {end:.2},100\"/>",
            points.join(" ")
        );
    }
    let _ = write!(
        out,
        "<polyline fill=\"none\" stroke=\"{color}\" stroke-width=\"1\" vector-effect=\"non-scaling-stroke\" stroke-linejoin=\"round\" points=\"{}\"/>",
        points.join(" ")
    );
    out
}

fn spread(count: usize, wanted: usize) -> Vec<usize> {
    if count == 0 {
        return vec![];
    }
    if count <= wanted {
        return (0..count).collect();
    }
    let step = (count - 1) as f64 / (wanted - 1) as f64;
    (0..wanted).map(|ix| (ix as f64 * step).round() as usize).collect()
}

fn trimmed(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
}

fn style(look: &Look) -> String {
    let css = r#"
*{box-sizing:border-box}
html{font-size:{size}px}
body{margin:0;background:{bg};color:{fg};font-family:'{ui}','IBM Plex Sans',system-ui,sans-serif;font-size:1rem;line-height:1.5}
main{min-height:100vh;display:flex;flex-direction:column}
.icon{display:inline-flex;width:1rem;height:1rem;flex:none}
.icon svg{width:100%;height:100%}
.icon.tiny{width:.75rem;height:.75rem}
.caption{display:flex;font-size:.75rem;color:{muted};white-space:nowrap}
.dim{color:{muted}}
.danger{color:{danger}}
.truncate{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.bar{display:flex;flex-wrap:wrap;align-items:center;gap:.75rem;padding:.5rem 1rem}
.url{flex:1;min-width:14rem;display:flex;align-items:center;gap:.25rem;height:1.5rem;padding:0 .25rem;background:{input};border:1px solid {border};border-radius:{radius}px;font-family:'{mono}','Lilex',ui-monospace,monospace;font-size:.875rem;color:{muted};overflow:hidden}
.address{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.tag{flex:none;padding:0 .25rem;border:1px solid {border};border-radius:{small}px;background:{secondary};color:{method};font-size:.625rem;line-height:1.25}
.counter{display:flex;align-items:center;gap:.5rem;flex:none}
.number{display:flex;align-items:center;width:7rem;height:1.5rem;background:{input_bg};border:1px solid {border};border-radius:{radius}px;font-size:.875rem;overflow:hidden}
.step{display:inline-flex;align-items:center;justify-content:center;width:1.5rem;height:100%;color:{muted};flex:none}
.step svg{width:.875rem;height:.875rem}
.digits{flex:1;padding:0 .25rem;font-variant-numeric:tabular-nums}
.split{display:flex;flex:none;height:1.5rem;font-size:.875rem}
.start{display:flex;align-items:center;gap:.25rem;padding:0 .5rem;background:{primary};color:{primary_fg};border-radius:{radius}px 0 0 {radius}px}
.start .icon{width:.875rem;height:.875rem}
.more{display:flex;align-items:center;padding:0 .375rem;background:{primary};color:{primary_fg};border-left:1px solid {divider};border-radius:0 {radius}px {radius}px 0}
.more .icon{width:.875rem;height:.875rem}
.progress{height:.125rem;background:{border}}
.figures{display:flex;flex-wrap:wrap;border-bottom:1px solid {border}}
.figure{flex:1;min-width:6.5rem;display:flex;flex-direction:column;gap:.125rem;padding:.5rem 1rem}
.value{white-space:nowrap}
.remark{display:flex;align-items:center;gap:.5rem;padding:.375rem 1rem;border-bottom:1px solid {border};font-size:.875rem;color:{muted}}
.charts{display:flex;flex-wrap:wrap;align-items:stretch}
.panel{flex:1;min-width:min(24rem,100%);display:flex;flex-direction:column;gap:.5rem;padding:.5rem 1rem;border-bottom:1px solid {border};border-right:1px solid {border}}
.panel-head{display:flex;justify-content:space-between;align-items:center;font-size:.875rem}
.keys{display:flex;gap:.75rem}
.key{display:flex;align-items:center;gap:.375rem;font-size:.75rem;color:{muted}}
.key i{width:.5rem;height:.5rem;border-radius:50%}
.chart{display:grid;grid-template-columns:auto 1fr;grid-template-rows:calc(7rem - 18px) 18px;font-size:10px;line-height:12px;color:{muted}}
.chart.gap{display:flex;align-items:center;justify-content:center;height:7rem;font-size:.875rem;line-height:1.5;color:{fg}}
.axis{position:relative;min-width:2rem;padding-right:4px}
.axis.wide{min-width:32px}
.axis span{position:absolute;right:4px;transform:translateY(-50%);white-space:nowrap}
.axis span:first-child{transform:none}
.axis span:last-child{transform:translateY(-100%)}
.area{position:relative;border-bottom:1px solid {border}}
.area svg{position:absolute;inset:0;width:100%;height:100%;overflow:visible}
.grid i{position:absolute;left:0;right:0;height:1px;background:repeating-linear-gradient(90deg,{grid} 0 4px,transparent 4px 6px)}
.ticks{position:relative;height:18px}
.ticks span{position:absolute;top:4px;white-space:nowrap}
.ticks .at-mid{transform:translateX(-50%)}
.ticks .at-end{transform:translateX(-100%)}
.bars{position:absolute;inset:0;display:flex;align-items:flex-end}
.slot{flex:1 1 0;min-width:0;height:100%;display:flex;align-items:flex-end;justify-content:center}
.slot i{display:block;width:85%;max-width:64px;background:{sent}}
.outcomes{min-height:7rem}
.outcome{display:flex;flex-direction:column;gap:.125rem;padding:.125rem .5rem}
.outcome:hover{background:{hover}}
.line{display:flex;align-items:baseline;gap:.75rem;font-size:.875rem}
.grow{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.share{width:3.5rem;text-align:right;color:{muted}}
.meter{height:.1875rem;background:{active}}
.meter i{display:block;height:100%}
.meter .good{background:{success}}
.meter .bad{background:{danger}}
.listing{flex:1;display:flex;flex-direction:column;min-height:24rem}
.listing input{display:none}
.listing-bar{display:flex;flex-wrap:wrap;align-items:center;gap:.75rem;padding:.5rem 1rem;border-bottom:1px solid {border}}
.segmented{display:inline-flex;border:1px solid {border};border-radius:6px;overflow:hidden}
.segmented label{padding:.25rem .75rem;font-size:.75rem;cursor:pointer}
.segmented label+label{border-left:1px solid {border}}
.segmented label:hover{background:{hover}}
#show-requests:checked~.listing-bar label[for=show-requests],#show-slowest:checked~.listing-bar label[for=show-slowest],#show-errors:checked~.listing-bar label[for=show-errors]{background:{tint};color:{primary}}
.list{display:none}
#show-requests:checked~.requests,#show-slowest:checked~.slowest,#show-errors:checked~.errors{display:block}
.scroll{overflow-x:auto}
.table{min-width:42rem;font-size:.875rem}
.row{display:flex;height:2rem;border-bottom:1px solid {row}}
.row:not(.head):hover{background:{hover}}
.head{background:{head};color:{head_fg}}
.cell{display:flex;align-items:center;gap:.25rem;min-width:0;padding:0 .75rem;flex:1 1 5.5rem}
.cell span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.c0{flex:none;width:4.5rem;padding-left:1rem}
.c2{flex:2 1 9rem}
.c4,.c6{flex:1 1 6.5rem}
.error{display:flex;flex-direction:column;gap:.25rem;padding:.5rem 1rem;border-bottom:1px solid {row};font-size:.875rem}
.error:hover{background:{hover}}
.empty{display:flex;align-items:center;justify-content:center;min-height:8rem;font-size:.875rem;color:{muted}}
footer{padding:.5rem 1rem;border-top:1px solid {border};font-size:.75rem;color:{muted}}
@media(max-width:640px){.bar,.figure,.panel,.listing-bar,.error,footer{padding-left:.75rem;padding-right:.75rem}.panel{border-right:0}}
@media print{.listing input~.list{display:block}.listing-bar{display:none}.scroll{overflow:visible}}
"#;
    let small = (look.radius / 2.).max(2.);
    let pairs = [
        ("{size}", look.font_size.to_string()),
        ("{radius}", look.radius.to_string()),
        ("{small}", small.to_string()),
        ("{ui}", font_name(&look.ui_font)),
        ("{mono}", font_name(&look.mono_font)),
        ("{bg}", look.background.clone()),
        ("{fg}", look.foreground.clone()),
        ("{muted}", look.muted.clone()),
        ("{border}", look.border.clone()),
        ("{input_bg}", look.input_background.clone()),
        ("{input}", look.input.clone()),
        ("{secondary}", look.secondary.clone()),
        ("{head_fg}", look.table_head_foreground.clone()),
        ("{head}", look.table_head.clone()),
        ("{row}", look.row_border.clone()),
        ("{hover}", look.hover.clone()),
        ("{active}", look.active.clone()),
        ("{success}", look.success.clone()),
        ("{danger}", look.danger.clone()),
        ("{method}", look.method.clone()),
        ("{sent}", look.sent.clone()),
        ("{primary_fg}", look.primary_foreground.clone()),
        ("{primary}", look.primary.clone()),
        ("{divider}", look.divider.clone()),
        ("{tint}", look.tint.clone()),
        ("{grid}", look.grid.clone()),
    ];
    pairs
        .iter()
        .fold(css.trim().replace('\n', ""), |css, (key, value)| css.replace(key, value))
}

fn font_name(name: &str) -> String {
    name.chars().filter(|ch| !matches!(ch, '\'' | '"' | '<' | '>' | ';' | '{' | '}' | '\\')).collect()
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

fn status(outcome: Outcome) -> Option<u16> {
    match outcome {
        Outcome::Answered(code) => Some(code),
        _ => None,
    }
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

pub fn csv_field(text: &str) -> String {
    let guarded = match text.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{text}"),
        _ => text.to_string(),
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}
