pub mod actions;
mod digest;
mod engine;
pub mod export;
mod format;
pub mod history;
mod model;
mod report;
mod rows;
mod sample;
mod scroll;
mod view;

pub use digest::Pick;
pub use export::Format;
pub use model::StressTesting;
pub use report::Plan;

pub fn past_runs(runs: &[history::RunSummary]) -> serde_json::Value {
    let runs: Vec<serde_json::Value> = runs
        .iter()
        .map(|run| {
            serde_json::json!({
                "id": run.id,
                "started": crate::response::history::when(run.started_at),
                "requests_per_second": run.rate,
                "seconds": run.seconds,
                "requests": run.count,
                "failed": run.failed,
                "p95_ms": run.p95_ms,
                "stopped_early": run.stopped,
                "environment": run.environment,
            })
        })
        .collect();
    serde_json::json!({ "runs": runs })
}

pub fn past_run(run: history::SavedRun) -> serde_json::Value {
    let plan = Plan {
        rate: run.summary.rate,
        seconds: run.summary.seconds,
    };
    let report = report::Report::of(&run.sends, &run.samples, &plan, run.elapsed_seconds);
    let state = match run.summary.stopped {
        true => "stopped early",
        false => "finished",
    };
    let mut described = digest::digest(&report, &plan, state);
    described["started"] = crate::response::history::when(run.summary.started_at).into();
    described["environment"] = run.summary.environment.into();
    described["request"] = format!("{} {}", run.method, run.url).into();
    described
}
