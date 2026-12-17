use serde_json::{Value, json};

use super::report::{Plan, Report, Times};
use super::rows::{Filter, Sort, rows};
use super::sample::Sample;

const PAGE: usize = 20;
const KEPT_DETAIL: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Slowest,
    Failed,
    InOrder,
}

pub fn digest(report: &Report, plan: &Plan, state: &str) -> Value {
    let summary = &report.summary;
    let results: Vec<Value> = report
        .outcomes
        .iter()
        .map(|group| {
            json!({
                "result": group.outcome.label(),
                "count": group.count,
                "first_at_seconds": rounded(group.first_at),
                "last_at_seconds": rounded(group.last_at),
                "example": shortened(&group.example),
            })
        })
        .collect();
    let over_time: Vec<Value> = report
        .moments
        .iter()
        .map(|moment| {
            json!({
                "from_seconds": moment.from,
                "to_seconds": moment.to,
                "sent": moment.sent,
                "failed": moment.failed,
                "times_ms": moment.times.map(times),
            })
        })
        .collect();
    json!({
        "state": state,
        "planned": {
            "requests_per_second": plan.rate,
            "seconds": plan.seconds,
            "requests": plan.total(),
        },
        "finished_requests": summary.count,
        "failed_requests": summary.failed,
        "failed_percent": rounded(summary.failed_share()),
        "still_waiting": summary.waiting,
        "sent_per_second": summary.rate.map(rounded),
        "arc_sent_slower_than_planned": summary.fell_behind(plan),
        "times_ms": summary.times.map(times),
        "results": results,
        "over_time": over_time,
    })
}

pub fn page(samples: &[Sample], pick: Pick, offset: usize) -> Value {
    let sort = match pick {
        Pick::Slowest => Sort::SLOWEST,
        Pick::Failed | Pick::InOrder => Sort::IN_ORDER,
    };
    let picked: Vec<&Sample> = rows(samples, &Filter::default(), sort)
        .into_iter()
        .map(|ix| &samples[ix])
        .filter(|sample| pick != Pick::Failed || !sample.outcome.is_success())
        .collect();
    let shown: Vec<Value> = picked
        .iter()
        .skip(offset)
        .take(PAGE)
        .map(|sample| {
            json!({
                "number": sample.number,
                "sent_at_seconds": rounded(sample.sent_at),
                "result": sample.outcome.label(),
                "waiting_ms": rounded(sample.wait_ms),
                "download_ms": rounded(sample.download_ms),
                "total_ms": rounded(sample.total_ms()),
                "size_bytes": sample.size,
                "detail": shortened(&sample.detail),
            })
        })
        .collect();
    let next = offset + shown.len();
    json!({
        "total": picked.len(),
        "next_offset": (next < picked.len()).then_some(next),
        "requests": shown,
    })
}

fn times(times: Times) -> Value {
    json!({
        "fastest": rounded(times.fastest),
        "average": rounded(times.average),
        "p50": rounded(times.p50),
        "p95": rounded(times.p95),
        "p99": rounded(times.p99),
        "slowest": rounded(times.slowest),
    })
}

fn rounded(number: f64) -> f64 {
    (number * 10.).round() / 10.
}

fn shortened(text: &str) -> String {
    text.chars().take(KEPT_DETAIL).collect()
}
