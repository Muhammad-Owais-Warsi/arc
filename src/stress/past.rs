use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

use super::{Progress, StressTesting};
use crate::response::history::{now_millis, when};
use crate::settings::model::AppSettings;
use crate::stress::format;
use crate::stress::history::{self, RunSummary, SavedRun};
use crate::stress::report::{Plan, Report};
use crate::stress::rows::Filter;
use crate::stress::sample::Sample;

#[derive(Clone)]
pub(in crate::stress) struct Snapshot {
    plan: Plan,
    sends: Vec<f64>,
    samples: Vec<Sample>,
    elapsed: Duration,
    progress: Progress,
}

impl Snapshot {
    fn of(run: SavedRun) -> Self {
        Self {
            plan: Plan {
                rate: run.summary.rate,
                seconds: run.summary.seconds,
            },
            sends: run.sends,
            samples: run.samples,
            elapsed: Duration::from_secs_f64(run.elapsed_seconds.max(0.)),
            progress: match run.summary.stopped {
                true => Progress::Stopped,
                false => Progress::Finished,
            },
        }
    }

    fn report(&self) -> Report {
        Report::of(&self.sends, &self.samples, &self.plan, self.elapsed.as_secs_f64())
    }
}

pub(in crate::stress) struct Baseline {
    pub plan: Plan,
    pub report: Report,
}

impl StressTesting {
    fn history_file(&self, cx: &App) -> Option<PathBuf> {
        let source = self
            .source
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .and_then(|source| source.read(cx).path());
        source
            .or_else(|| Some(self.path.clone()).filter(|path| !path.is_empty()))
            .map(PathBuf::from)
            .filter(|path| path.is_file())
    }

    fn keep(cx: &App) -> usize {
        AppSettings::global(cx).playground.request_playground.stress_history
    }

    pub(in crate::stress) fn keeps_history(&self, cx: &App) -> bool {
        Self::keep(cx) > 0 && self.history_file(cx).is_some()
    }

    pub(in crate::stress) fn history(&self) -> &[RunSummary] {
        &self.history
    }

    pub(in crate::stress) fn viewing(&self) -> Option<&RunSummary> {
        self.viewing.as_ref()
    }

    pub(in crate::stress) fn baseline(&self) -> Option<&Baseline> {
        self.baseline.as_ref()
    }

    pub fn load_history(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.history_file(cx) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let (runs, latest) = cx
                .background_executor()
                .spawn(async move { (history::list(&file), history::latest(&file)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.history = runs;
                if let Some(run) = latest.filter(|_| this.progress == Progress::Unstarted) {
                    this.display(Snapshot::of(run));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::stress) fn record(&mut self, cx: &mut Context<Self>) {
        let keep = Self::keep(cx);
        let Some(file) = self.history_file(cx) else {
            return;
        };
        if keep == 0 || self.samples.is_empty() {
            return;
        }
        let request = self.request(cx);
        let run = SavedRun {
            summary: RunSummary {
                started_at: self.began_at,
                environment: crate::fs::env::read_active(),
                rate: self.plan.rate,
                seconds: self.plan.seconds,
                count: self.report.summary.count,
                failed: self.report.summary.failed,
                p95_ms: self.report.summary.times.map(|times| times.p95),
                stopped: self.progress == Progress::Stopped,
                ..RunSummary::default()
            },
            method: request.method.clone(),
            url: request.url.clone(),
            elapsed_seconds: self.elapsed.as_secs_f64(),
            sends: self.sends.clone(),
            samples: self.samples.clone(),
        };
        cx.spawn(async move |this, cx| {
            let runs = cx
                .background_executor()
                .spawn(async move { history::add(&file, run, keep) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.history = runs;
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::stress) fn began(&mut self) {
        self.began_at = now_millis();
        self.viewing = None;
        self.latest = None;
        self.past = None;
        self.baseline = None;
    }

    pub(in crate::stress) fn show_past(&mut self, summary: RunSummary, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        let Some(file) = self.history_file(cx) else {
            return;
        };
        let id = summary.id;
        cx.spawn(async move |this, cx| {
            let run = cx
                .background_executor()
                .spawn(async move { history::load(&file, id) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(run) = run else {
                    return;
                };
                let is_latest = this.history.first().is_some_and(|newest| newest.id == id);
                if is_latest && this.viewing.is_some() {
                    this.back_to_latest(cx);
                    return;
                }
                if is_latest {
                    return;
                }
                if this.latest.is_none() {
                    this.latest = Some(this.snapshot());
                }
                let past = Snapshot::of(run);
                this.past = Some(past.clone());
                this.baseline = None;
                this.viewing = Some(summary);
                this.display(past);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::stress) fn back_to_latest(&mut self, cx: &mut Context<Self>) {
        self.viewing = None;
        self.past = None;
        self.baseline = None;
        if let Some(latest) = self.latest.take() {
            self.display(latest);
        }
        cx.notify();
    }

    pub(in crate::stress) fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        let (Some(past), Some(latest)) = (self.past.clone(), self.latest.clone()) else {
            return;
        };
        match self.baseline.take() {
            Some(_) => self.display(past),
            None => {
                self.baseline = Some(Baseline {
                    plan: past.plan,
                    report: past.report(),
                });
                self.display(latest);
            }
        }
        cx.notify();
    }

    pub(in crate::stress) fn clear_history(&mut self, cx: &mut Context<Self>) {
        if let Some(file) = self.history_file(cx) {
            cx.background_executor()
                .spawn(async move { history::clear(&file) })
                .detach();
        }
        if self.viewing.is_some() {
            self.back_to_latest(cx);
        }
        self.history.clear();
        cx.notify();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            plan: self.plan,
            sends: self.sends.clone(),
            samples: self.samples.clone(),
            elapsed: self.elapsed,
            progress: self.progress,
        }
    }

    fn display(&mut self, snapshot: Snapshot) {
        self.plan = snapshot.plan;
        self.sends = snapshot.sends;
        self.samples = snapshot.samples;
        self.elapsed = snapshot.elapsed;
        self.progress = snapshot.progress;
        self.inspected = None;
        self.filter = Filter::default();
        self.refresh();
    }
}

pub(in crate::stress) fn run_label(run: &RunSummary) -> String {
    let mut parts = vec![
        when(run.started_at),
        format!("{}/s for {} s", run.rate, run.seconds),
    ];
    if let Some(p95) = run.p95_ms {
        parts.push(format!("p95 {}", format::time(p95)));
    }
    if run.failed > 0 {
        let share = crate::stress::report::share(run.failed, run.count);
        parts.push(format!("{} failed", format::percent(share)));
    }
    if run.stopped {
        parts.push("Stopped".into());
    }
    if !run.environment.is_empty() {
        parts.push(run.environment.clone());
    }
    parts.join(" \u{b7} ")
}
