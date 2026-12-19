#[path = "."]
mod stress {
    #[path = "../src/stress/digest.rs"]
    pub mod digest;
    #[path = "../src/stress/export.rs"]
    pub mod export;
    #[path = "../src/stress/format.rs"]
    pub mod format;
    #[path = "../src/stress/report.rs"]
    pub mod report;
    #[path = "../src/stress/rows.rs"]
    pub mod rows;
    #[path = "../src/stress/sample.rs"]
    pub mod sample;
}

use stress::export::{Format, Icons, Look, Run, csv_field, escape};
use stress::report::{Plan, Report};
use stress::sample::{Outcome, Sample};

const PLAN: Plan = Plan {
    rate: 10,
    seconds: 2,
};

fn sample(number: usize, outcome: Outcome, time: f64, detail: &str) -> Sample {
    Sample {
        number,
        sent_at: (number - 1) as f64 / 10.,
        outcome,
        wait_ms: time,
        download_ms: 1.,
        size: 12,
        detail: detail.into(),
    }
}

fn samples() -> Vec<Sample> {
    let mut samples: Vec<Sample> = (1..=18)
        .map(|number| sample(number, Outcome::Answered(200), number as f64, ""))
        .collect();
    samples.push(sample(19, Outcome::Answered(500), 40., "boom, \"bad\"\nline two"));
    samples.push(sample(20, Outcome::TimedOut, 90., "=cmd()"));
    samples
}

fn look() -> Look {
    let color = |hex: &str| hex.to_string();
    Look {
        ui_font: "IBM Plex Sans".into(),
        mono_font: "Lilex".into(),
        font_faces: String::new(),
        font_size: 16.,
        radius: 6.,
        background: color("#111111"),
        foreground: color("#eeeeee"),
        muted: color("#999999"),
        border: color("#333333"),
        input: color("#111111"),
        secondary: color("#222222"),
        table_head: color("#1a1a1a"),
        table_head_foreground: color("#cccccc"),
        row_border: color("#2a2a2a"),
        hover: color("#202020"),
        active: color("#262626"),
        success: color("#44cc88"),
        danger: color("#ff4444"),
        method: color("#44cc88"),
        primary: color("#5c78e2"),
        primary_foreground: color("#ffffff"),
        divider: color("#7d93e8"),
        tint: color("#e9edfc"),
        grid: color("#e0e0e0"),
        input_background: color("#fafafa"),
        icons: Icons {
            send: "<svg></svg>".into(),
            chevron_down: "<svg></svg>".into(),
            info: "<svg></svg>".into(),
            minus: "<svg></svg>".into(),
            plus: "<svg></svg>".into(),
            arrow_up: "<svg></svg>".into(),
            arrow_down: "<svg></svg>".into(),
        },
        p50: color("#4488ff"),
        p95: color("#44cc88"),
        p99: color("#ffaa44"),
        sent: color("#44cc88"),
        failed: color("#ff4444"),
    }
}

fn exported(format: Format, url: &str) -> String {
    let samples = samples();
    let sends: Vec<f64> = samples.iter().map(|sample| sample.sent_at).collect();
    let report = Report::of(&sends, &samples, &PLAN, 2.);
    Run {
        method: "GET",
        url,
        state: "finished",
        remark: None,
        exported_at: "2026-12-19 10:00",
        version: "0.0.4",
        plan: &PLAN,
        report: &report,
        samples: &samples,
    }
    .render(format, &look())
}

#[test]
fn the_summary_carries_the_numbers_on_screen() {
    let summary = exported(Format::Summary, "https://api.test/items");
    assert!(summary.starts_with("## Stress test: GET https://api.test/items"));
    assert!(summary.contains("10 requests a second for 2 seconds (20 planned), finished."));
    assert!(summary.contains("| Requests | Failed | Actual rate | Average | p50 | p95 | p99 | Slowest | Received |"));
    assert!(summary.contains("| 20 | 2 (10.0%) |"));
    assert!(summary.contains("| 500 Internal Server Error | 1 | 5.0% |"));
    assert!(summary.contains("| Timed out | 1 | 5.0% |"));
}

#[test]
fn json_holds_the_summary_and_every_request() {
    let json: serde_json::Value =
        serde_json::from_str(&exported(Format::Json, "https://api.test/items")).unwrap();
    assert_eq!(json["arc_version"], "0.0.4");
    assert_eq!(json["request"]["method"], "GET");
    assert_eq!(json["finished_requests"], 20);
    assert_eq!(json["failed_requests"], 2);
    let requests = json["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 20);
    assert_eq!(requests[18]["status"], 500);
    assert_eq!(requests[19]["status"], serde_json::Value::Null);
    assert_eq!(requests[19]["result"], "Timed out");
}

#[test]
fn csv_has_one_row_per_request_with_text_quoted() {
    let csv = exported(Format::Csv, "https://api.test/items");
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("number,sent_at_seconds,result,status,waiting_ms,download_ms,total_ms,size_bytes,detail")
    );
    assert!(csv.contains("1,0.000,200 OK,200,1.0,1.0,2.0,12,\n"));
    assert!(csv.contains("19,1.800,500 Internal Server Error,500,40.0,1.0,41.0,12,\"boom, \"\"bad\"\"\nline two\"\n"));
    assert!(csv.contains("20,1.900,Timed out,,90.0,1.0,91.0,12,'=cmd()\n"));
}

#[test]
fn csv_fields_are_escaped_and_guarded() {
    assert_eq!(csv_field("plain"), "plain");
    assert_eq!(csv_field("a,b"), "\"a,b\"");
    assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(csv_field("=SUM(A1)"), "'=SUM(A1)");
    assert_eq!(csv_field("-1+2"), "'-1+2");
}

#[test]
fn the_html_report_stands_alone() {
    let html = exported(Format::Html, "https://api.test/items?q=<b>&x=\"1\"");
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.ends_with("</html>"));
    assert!(!html.to_lowercase().contains("<script"));
    assert!(!html.contains("src=\"") && !html.contains("<link") && !html.contains("http-equiv"));
    assert!(html.contains("https://api.test/items?q=&lt;b&gt;&amp;x=&quot;1&quot;"));
    assert!(!html.contains("<b>"));
}

#[test]
fn the_html_report_follows_the_stress_tab() {
    let html = exported(Format::Html, "https://api.test/items");
    for part in ["Per second", "Actual rate", "Received", "Response time", "Requests per second", "How long requests took", "Results", "Requests</label>", "Slowest</label>", "Errors</label>"] {
        assert!(html.contains(part), "missing {part}");
    }
    assert_eq!(html.matches("<svg viewBox=\"0 0 100 100\"").count(), 2);
    assert_eq!(html.matches("<div class=\"row\" title=").count(), 40);
    assert!(html.contains("500 Internal Server Error: 1"));
    assert!(html.contains("font-size:16px"));
    assert!(html.contains("font-family:'IBM Plex Sans'"));
    assert!(html.contains("@media(max-width:640px)"));
}

#[test]
fn html_text_is_escaped() {
    assert_eq!(escape("<a href='x'>&</a>"), "&lt;a href=&#39;x&#39;&gt;&amp;&lt;/a&gt;");
}

#[test]
fn every_format_has_its_extension() {
    let extensions = [Format::Summary, Format::Html, Format::Json, Format::Csv].map(Format::extension);
    assert_eq!(extensions, ["md", "html", "json", "csv"]);
}
