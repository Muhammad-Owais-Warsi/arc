#[path = "."]
#[allow(dead_code)]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Placement, Scheme};
}

#[path = "../src/agent/history.rs"]
mod history;
#[path = "../src/agent/tool_inputs.rs"]
#[allow(dead_code)]
mod tool_inputs;
#[path = "../src/agent/tools.rs"]
#[allow(dead_code)]
mod tools;

use std::path::Path;

use chrono::{DateTime, NaiveDate};
use history::{PastThread, Period, newest_first};
use serde_json::{Value, json};

fn parse_threads(mut page: Value) -> Vec<PastThread> {
    for session in page["sessions"].as_array_mut().into_iter().flatten() {
        if session.is_object() && session.get("cwd").is_none() {
            session["cwd"] = json!("/arc/.agent/Demo");
        }
    }
    history::parse_threads(&page, Path::new("/arc/.agent"), "opencode")
}

#[test]
fn arcs_own_instructions_are_never_shown_as_a_title() {
    let threads = parse_threads(json!({"sessions": [
        {"sessionId": "copilot", "title": &tools::INSTRUCTIONS[..80], "updatedAt": "2026-12-15T11:09:00.000Z"},
    ]}));
    assert_eq!(threads[0].title, history::UNTITLED);
}

#[test]
fn sessions_that_were_never_used_are_left_out() {
    let threads = parse_threads(json!({"sessions": [
        {"sessionId": "unused", "title": "New session - 2026-12-15T11:08:00.254Z", "updatedAt": "2026-12-15T11:08:00.254Z"},
        {"sessionId": "unused a moment later", "title": "New session - 2026-12-15T11:08:00.254Z", "updatedAt": "2026-12-15T11:08:00.255Z"},
        {"sessionId": "unnamed", "title": "New session - 2026-12-15T11:08:00.254Z", "updatedAt": "2026-12-15T11:09:00.000Z"},
        {"sessionId": "named", "title": "Create a user", "updatedAt": "2026-12-15T10:00:00.000Z"},
    ]}));
    let shown: Vec<(&str, &str)> = threads
        .iter()
        .map(|thread| (thread.id.as_str(), thread.title.as_str()))
        .collect();
    assert_eq!(shown, [("unnamed", "Untitled Thread"), ("named", "Create a user")]);
}

#[test]
fn sparse_and_broken_sessions_do_not_hide_the_rest() {
    let threads = parse_threads(json!({"sessions": [null, {"title": "no id"}, {"sessionId": "bare"}]}));
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].title, "Untitled Thread");
    assert!(parse_threads(json!({})).is_empty());
}

#[test]
fn the_newest_thread_comes_first() {
    let mut threads = parse_threads(json!({"sessions": [
        {"sessionId": "undated", "title": "c"},
        {"sessionId": "old", "title": "a", "updatedAt": "2026-12-14T23:00:00Z"},
        {"sessionId": "new", "title": "b", "updatedAt": "2026-12-15T01:00:00+01:00"},
    ]}));
    newest_first(&mut threads);
    let order: Vec<&str> = threads.iter().map(|thread| thread.id.as_str()).collect();
    assert_eq!(order, ["new", "old", "undated"]);
}

#[test]
fn ages_read_naturally() {
    let now = DateTime::parse_from_rfc3339("2026-12-15T12:00:00Z").unwrap().to_utc();
    for (updated, age) in [
        ("2026-12-15T12:05:00Z", "now"),
        ("2026-12-15T11:59:30Z", "now"),
        ("2026-12-15T11:01:00Z", "59m"),
        ("2026-12-15T09:00:00Z", "3h"),
        ("2026-12-13T12:00:00Z", "2d"),
        ("2026-11-30T12:00:00Z", "2w"),
        ("2026-10-10T12:00:00Z", "2mo"),
        ("2024-12-15T12:00:00Z", "2y"),
        ("whenever", ""),
    ] {
        let threads = parse_threads(json!({"sessions": [{"sessionId": "a", "updatedAt": updated}]}));
        assert_eq!(threads[0].age(now), age);
    }
}

#[test]
fn only_threads_started_from_arc_are_listed() {
    let threads = parse_threads(json!({"sessions": [
        {"sessionId": "a", "title": "ours", "cwd": "/arc/.agent/Shop API"},
        {"sessionId": "b", "title": "no workspace yet", "cwd": "/arc/.agent"},
        {"sessionId": "c", "title": "deeper", "cwd": "/arc/.agent/Demo/inner"},
        {"sessionId": "d", "title": "someone else's project", "cwd": "/code/site"},
    ]}));
    let places: Vec<(&str, Option<&str>)> = threads
        .iter()
        .map(|thread| (thread.id.as_str(), thread.workspace.as_deref()))
        .collect();
    assert_eq!(places, [("a", Some("Shop API")), ("b", None)]);
}

#[test]
fn days_fall_into_the_right_period() {
    let day = |day| NaiveDate::from_ymd_opt(2026, 12, day);
    let today = day(15).unwrap();
    for (updated, period) in [
        (day(16), Period::Today),
        (day(15), Period::Today),
        (day(14), Period::Yesterday),
        (day(13), Period::PastWeek),
        (day(9), Period::PastWeek),
        (day(8), Period::Older),
        (None, Period::Older),
    ] {
        assert_eq!(Period::of(updated, today), period);
    }
}
