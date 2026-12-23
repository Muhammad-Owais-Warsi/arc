use serde_json::Value;

use super::edit::{Binding, Change, same_binding, same_chord};
use super::rows::{Row, Source, State};

pub const PROTECTED_ACTIONS: [&str; 3] = ["agent::AllowOnce", "agent::AllowAlways", "agent::Reject"];

pub struct Wanted {
    pub action: String,
    pub args: Option<Value>,
    pub context: String,
    pub keys: Option<String>,
    pub old_keys: Option<String>,
}

pub fn plan(wanted: &Wanted, rows: &[Row], actions: &[String]) -> Result<Change, String> {
    if PROTECTED_ACTIONS.contains(&wanted.action.as_str()) {
        return Err(format!("Agents can't change the keys of {}, which answer their own requests", wanted.action));
    }
    if !actions.contains(&wanted.action) {
        return Err(format!("There is no action called {}. Use list_keybindings to find the name", wanted.action));
    }
    let old = match &wanted.old_keys {
        Some(old_keys) => Some(find_binding(wanted, old_keys, rows)?),
        None => None,
    };
    let new = wanted.keys.as_ref().map(|keys| Binding {
        context: wanted.context.trim().to_string(),
        chord: keys.split_whitespace().collect::<Vec<_>>().join(" "),
        action: wanted.action.clone(),
        args: wanted.args.clone(),
    });
    if let Some(new) = &new
        && rows.iter().any(|row| is_yours(row) && same_binding(&binding_of(row), new))
    {
        return Err("That binding already exists".into());
    }
    match (old, new) {
        (Some(row), Some(new)) => Ok(Change::Edit { old: binding_of(&row), yours: is_yours(&row), new }),
        (Some(row), None) => Ok(Change::Delete { old: binding_of(&row), yours: is_yours(&row) }),
        (None, Some(new)) => Ok(Change::Create(new)),
        (None, None) => Err("Pass keys to add or change a binding, or only old_keys to remove one".into()),
    }
}

pub fn binding_of(row: &Row) -> Binding {
    Binding {
        context: row.context.clone(),
        chord: row.chord.clone().unwrap_or_default(),
        action: row.action.clone(),
        args: row.args.as_deref().and_then(|args| serde_json::from_str(args).ok()),
    }
}

fn find_binding(wanted: &Wanted, old_keys: &str, rows: &[Row]) -> Result<Row, String> {
    rows.iter()
        .filter(|row| row.state != State::Unbound)
        .find(|row| {
            row.action == wanted.action
                && row.context.trim() == wanted.context.trim()
                && row.chord.as_deref().is_some_and(|chord| same_chord(chord, old_keys))
                && binding_of(row).args == wanted.args
        })
        .cloned()
        .ok_or_else(|| match wanted.context.trim() {
            "" => format!("{} has no binding on {old_keys}", wanted.action),
            context => format!("{} has no binding on {old_keys} in {context}", wanted.action),
        })
}

fn is_yours(row: &Row) -> bool {
    row.source == Some(Source::User) && row.chord.is_some()
}
