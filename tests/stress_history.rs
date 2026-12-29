#[path = "."]
mod fs {
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
}

#[path = "."]
mod stress {
    #[path = "../src/stress/history.rs"]
    pub mod history;
    #[path = "../src/stress/sample.rs"]
    pub mod sample;
}

use fs::{history as responses, shelf};
use stress::history::{self, RunSummary, SavedRun};
use stress::sample::{Outcome, Sample};

fn sample(number: usize, status: u16, detail: &str) -> Sample {
    Sample {
        number,
        sent_at: number as f64 * 0.1,
        outcome: Outcome::Answered(status),
        wait_ms: 20.,
        download_ms: 1.,
        size: 10,
        detail: detail.into(),
    }
}

fn run(started_at: i64, rate: usize, samples: Vec<Sample>) -> SavedRun {
    SavedRun {
        summary: RunSummary {
            started_at,
            environment: "Prod".into(),
            rate,
            seconds: 2,
            count: samples.len(),
            ..RunSummary::default()
        },
        method: "GET".into(),
        url: "http://127.0.0.1/users".into(),
        elapsed_seconds: 2.,
        sends: samples.iter().map(|sample| sample.sent_at).collect(),
        samples,
    }
}

#[test]
fn stress_runs_are_kept_beside_responses_follow_moves_and_cut_long_details() {
    let home = std::env::temp_dir().join(format!("arc-stress-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    unsafe { std::env::set_var("ARC_HOME", &home) };
    let request = home.join("Shop").join("Users").join("Get user.json");

    assert!(history::list(&request).is_empty());
    history::add(&request, run(1_000, 5, vec![sample(1, 200, "")]), 2);
    history::add(&request, run(1_000, 10, vec![sample(1, 500, "secret-failure-text")]), 2);
    let kept = history::add(&request, run(2_000, 20, vec![sample(1, 200, ""), sample(2, 200, "")]), 2);
    assert_eq!(kept.iter().map(|run| run.rate).collect::<Vec<_>>(), [20, 10]);
    assert_eq!(kept[1].id, 1_001);
    assert_eq!(history::latest(&request).unwrap().samples.len(), 2);
    assert_eq!(history::load(&request, kept[1].id).unwrap().samples[0].outcome, Outcome::Answered(500));

    let mut stored = Vec::new();
    for entry in walk(&home.join("local").join("history")) {
        stored.extend(std::fs::read(entry).unwrap());
    }
    assert!(!String::from_utf8_lossy(&stored).contains("secret-failure-text"));

    responses::add(&request, responses::Saved::default(), 3);
    responses::clear(&request);
    assert_eq!(history::list(&request).len(), 2);

    shelf::moved(&home.join("Shop"), &home.join("Store"));
    let moved = home.join("Store").join("Users").join("Get user.json");
    assert!(history::list(&request).is_empty());
    assert_eq!(history::list(&moved).len(), 2);

    history::clear(&moved);
    assert!(history::list(&moved).is_empty());
    assert!(!home.join("local").join("history").read_dir().unwrap().any(|_| true));

    let request = home.join("Get.json");
    let detail = "x".repeat(4096);
    let samples = (1..=1000).map(|number| sample(number, 500, &detail)).collect();
    history::add(&request, run(1_000, 500, samples), 5);
    let saved = history::latest(&request).unwrap();
    assert!(saved.summary.cut);
    assert_eq!(saved.samples.len(), 1000);
    assert!(saved.samples[0].detail.len() == 4096);
    assert!(saved.samples[999].detail.is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

fn walk(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => files.extend(walk(&path)),
            false => files.push(path),
        }
    }
    files
}
