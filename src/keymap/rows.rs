use std::cmp::Ordering;

use crate::command_palette::ranking::{fuzzy_match, humanize};
use crate::ui::shortcut::{Keys, shortcut_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    User,
    Default,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Default => "Default",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Normal,
    Overridden(String),
    Unbound,
    Conflict,
}

impl State {
    pub fn is_dimmed(&self) -> bool {
        matches!(self, Self::Overridden(_) | Self::Unbound)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub action: String,
    pub args: Option<String>,
    pub chord: Option<String>,
    pub context: String,
    pub source: Option<Source>,
    pub state: State,
}

impl Row {
    pub fn title(&self) -> String {
        match &self.args {
            Some(args) => format!("{} {args}", humanize(&self.action)),
            None => humanize(&self.action),
        }
    }

    pub fn keys_text(&self, is_mac: bool) -> String {
        self.chord
            .as_deref()
            .map(|chord| chord_text(chord, is_mac))
            .unwrap_or_default()
    }
}

pub fn mark(rows: &mut [Row]) {
    let users: Vec<Row> = rows.iter().filter(|row| row.source == Some(Source::User)).cloned().collect();
    for row in rows.iter_mut().filter(|row| row.state == State::Normal && row.chord.is_some()) {
        let clashes = users.iter().filter(|user| clashes_with(user, row));
        match row.source {
            Some(Source::User) => {
                if clashes.filter(|user| user.action != row.action || user.args != row.args).count() > 0 {
                    row.state = State::Conflict;
                }
            }
            _ => {
                if let Some(user) = clashes.last() {
                    row.state = State::Overridden(user.title());
                }
            }
        }
    }
}

fn clashes_with(user: &Row, row: &Row) -> bool {
    user.chord == row.chord && user.context == row.context
}

pub fn sort(rows: &mut [Row]) {
    rows.sort_by(|left, right| {
        rank(left)
            .cmp(&rank(right))
            .then_with(|| left.action.cmp(&right.action))
            .then_with(|| compare_chords(left, right))
    });
}

fn rank(row: &Row) -> (bool, Option<Source>) {
    (row.chord.is_none(), row.source)
}

fn compare_chords(left: &Row, right: &Row) -> Ordering {
    left.chord.cmp(&right.chord).then_with(|| left.context.cmp(&right.context))
}

pub fn matches_name(row: &Row, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || fuzzy_match(query, &row.title()).is_some() || fuzzy_match(query, &row.action).is_some()
}

pub fn matches_keys(row: &Row, typed: &[String], exact: bool) -> bool {
    if typed.is_empty() {
        return true;
    }
    let Some(chord) = &row.chord else {
        return false;
    };
    let strokes: Vec<&str> = chord.split_whitespace().collect();
    let typed: Vec<&str> = typed.iter().map(String::as_str).collect();
    if exact {
        return strokes == typed;
    }
    strokes.windows(typed.len()).any(|window| window == typed.as_slice())
}

pub fn chord_text(chord: &str, is_mac: bool) -> String {
    let strokes: Vec<Keys> = chord.split_whitespace().map(stroke_keys).collect();
    shortcut_text(&strokes, is_mac)
}

pub fn stroke_keys(stroke: &str) -> Keys {
    let mut keys = Keys {
        control: false,
        alt: false,
        shift: false,
        platform: false,
        key: String::new(),
    };
    let mut rest = stroke;
    while let Some((held, after)) = rest.split_once('-') {
        if after.is_empty() {
            break;
        }
        match held {
            "ctrl" => keys.control = true,
            "alt" => keys.alt = true,
            "shift" => keys.shift = true,
            "cmd" | "win" | "super" | "platform" => keys.platform = true,
            _ => break,
        }
        rest = after;
    }
    keys.key = rest.to_string();
    keys
}
