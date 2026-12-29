use std::path::Path;

use serde::{Deserialize, Serialize};

use super::sample::Sample;
use crate::fs::shelf::{STRESS_RUNS, Shelved};

pub const DEFAULT_KEPT: usize = 10;
pub const KEEP_CHOICES: [usize; 4] = [0, 5, 10, 20];
const LARGEST_KEPT_DETAILS: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    pub id: u64,
    pub started_at: i64,
    #[serde(default)]
    pub environment: String,
    pub rate: usize,
    pub seconds: u64,
    pub count: usize,
    pub failed: usize,
    pub p95_ms: Option<f64>,
    pub stopped: bool,
    #[serde(default)]
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedRun {
    pub summary: RunSummary,
    pub method: String,
    pub url: String,
    pub elapsed_seconds: f64,
    pub sends: Vec<f64>,
    pub samples: Vec<Sample>,
}

impl Shelved for RunSummary {
    fn id(&self) -> u64 {
        self.id
    }

    fn set_id(&mut self, id: u64) {
        self.id = id;
    }

    fn started_at(&self) -> i64 {
        self.started_at
    }
}

pub fn list(request: &Path) -> Vec<RunSummary> {
    STRESS_RUNS.list(request)
}

pub fn load(request: &Path, id: u64) -> Option<SavedRun> {
    STRESS_RUNS.load(request, id)
}

pub fn latest(request: &Path) -> Option<SavedRun> {
    let newest = list(request).into_iter().next()?;
    load(request, newest.id)
}

pub fn add(request: &Path, run: SavedRun, keep: usize) -> Vec<RunSummary> {
    let run = trimmed(run);
    let summary = run.summary.clone();
    STRESS_RUNS.add(request, summary, keep, move |summary| SavedRun {
        summary: summary.clone(),
        ..run
    })
}

pub fn clear(request: &Path) {
    STRESS_RUNS.clear(request);
}

fn trimmed(mut run: SavedRun) -> SavedRun {
    let mut kept = 0;
    for sample in &mut run.samples {
        kept += sample.detail.len();
        if kept > LARGEST_KEPT_DETAILS && !sample.detail.is_empty() {
            sample.detail.clear();
            run.summary.cut = true;
        }
    }
    run
}
