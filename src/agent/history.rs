use std::path::{Component, Path};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::tools::is_instructions;

pub const UNTITLED: &str = "Untitled Thread";
const UNNAMED: &str = "New session - ";
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;
const MONTH: i64 = 30 * DAY;
const YEAR: i64 = 365 * DAY;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PastThread {
    pub id: String,
    pub agent: String,
    pub title: String,
    pub workspace: Option<String>,
    pub updated: Option<DateTime<Utc>>,
}

impl PastThread {
    pub fn age(&self, now: DateTime<Utc>) -> String {
        let Some(updated) = self.updated else {
            return String::new();
        };
        let seconds = (now - updated).num_seconds();
        let (count, unit) = match seconds {
            ..MINUTE => return "now".into(),
            MINUTE..HOUR => (seconds / MINUTE, "m"),
            HOUR..DAY => (seconds / HOUR, "h"),
            DAY..WEEK => (seconds / DAY, "d"),
            WEEK..MONTH => (seconds / WEEK, "w"),
            MONTH..YEAR => (seconds / MONTH, "mo"),
            _ => (seconds / YEAR, "y"),
        };
        format!("{count}{unit}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    PastWeek,
    Older,
}

impl Period {
    pub fn of(day: Option<NaiveDate>, today: NaiveDate) -> Self {
        match day.map(|day| (today - day).num_days()) {
            Some(..1) => Self::Today,
            Some(1) => Self::Yesterday,
            Some(2..7) => Self::PastWeek,
            _ => Self::Older,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::PastWeek => "Past Week",
            Self::Older => "Older",
        }
    }
}

pub fn parse_threads(page: &Value, agent_folder: &Path, agent: &str) -> Vec<PastThread> {
    page.get("sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|session| parse_thread(session, agent_folder, agent))
        .collect()
}

pub fn newest_first(threads: &mut [PastThread]) {
    threads.sort_by(|left, right| right.updated.cmp(&left.updated));
}

fn parse_thread(session: &Value, agent_folder: &Path, agent: &str) -> Option<PastThread> {
    let field = |key: &str| session.get(key).and_then(Value::as_str);
    let updated = field("updatedAt").and_then(parse_time);
    let title = field("title").unwrap_or_default();
    let created = title.strip_prefix(UNNAMED).and_then(parse_time);
    if was_never_used(created, updated) {
        return None;
    }
    let is_named = !title.is_empty() && !title.starts_with(UNNAMED) && !is_instructions(title);
    Some(PastThread {
        id: field("sessionId")?.to_string(),
        agent: agent.to_string(),
        title: if is_named { title } else { UNTITLED }.to_string(),
        workspace: workspace_of(Path::new(field("cwd")?), agent_folder)?,
        updated,
    })
}

fn workspace_of(folder: &Path, agent_folder: &Path) -> Option<Option<String>> {
    let mut inside = folder.strip_prefix(agent_folder).ok()?.components();
    match (inside.next(), inside.next()) {
        (None, _) => Some(None),
        (Some(Component::Normal(workspace)), None) => Some(Some(workspace.to_str()?.to_string())),
        _ => None,
    }
}

fn was_never_used(created: Option<DateTime<Utc>>, updated: Option<DateTime<Utc>>) -> bool {
    created
        .zip(updated)
        .is_some_and(|(created, updated)| (updated - created).num_seconds() < 1)
}

fn parse_time(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|time| time.to_utc())
}
