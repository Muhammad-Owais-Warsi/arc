use gpui_kit::*;
use serde_json::json;

use super::bridge::{Reply, confirm, on_panel};
use super::panel_model::AgentPanel;
use super::tools::{ChangeKeybinding, ListKeybindings};
use crate::keymap::agent_change::{PROTECTED_ACTIONS, Wanted, plan};
use crate::keymap::edit::{Change, apply};
use crate::keymap::rows::{Row, State, chord_text, matches_keys, matches_name};
use crate::keymap::{read_user_keymap, table, write_user_keymap};

const MOST_ROWS: usize = 150;
const BROKEN_FILE: &str = "keymap.json has a mistake, so Arc can't change it. Ask the user to fix it with Edit in JSON";

pub(super) fn list_keybindings(list: ListKeybindings, cx: &App) -> Reply {
    let typed: Vec<String> = list.keys.as_deref().unwrap_or_default().split_whitespace().map(str::to_string).collect();
    let query = list.search.unwrap_or_default();
    let matching: Vec<Row> = table::rows(cx)
        .into_iter()
        .filter(|row| matches_name(row, &query))
        .filter(|row| typed.is_empty() || matches_keys(row, &typed, false))
        .collect();
    let shown: Vec<_> = matching.iter().take(MOST_ROWS).map(describe).collect();
    Ok(json!({
        "bindings": shown,
        "more": matching.len().saturating_sub(MOST_ROWS),
        "not_changeable_by_agents": PROTECTED_ACTIONS,
    })
    .to_string())
}

pub(super) async fn change_keybinding(
    panel: &WeakEntity<AgentPanel>,
    change: ChangeKeybinding,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (wanted, planned, title) = on_panel(panel, cx, |_, _, cx| {
        let wanted = wanted_from(change, cx.platform_info().os)?;
        let rows = table::rows(cx);
        let planned = plan(&wanted, &rows, &table::action_names(cx))?;
        let title = rows
            .iter()
            .find(|row| row.action == wanted.action)
            .map(Row::title)
            .unwrap_or_else(|| wanted.action.clone());
        Ok((wanted, planned, title))
    })?;
    let detail = match wanted.context.trim() {
        "" => format!("{title}\n{}", summary(&planned)),
        context => format!("{title} in {context}\n{}", summary(&planned)),
    };
    confirm(panel, "Change a key binding?".into(), detail, cx).await?;
    on_panel(panel, cx, |_, _, cx| {
        let text = apply(&read_user_keymap(), &planned).map_err(|_| BROKEN_FILE.to_string())?;
        write_user_keymap(&text, cx).map_err(|error| error.to_string())?;
        Ok(json!({ "changed": summary(&planned) }).to_string())
    })
}

fn wanted_from(change: ChangeKeybinding, os: OperatingSystem) -> Result<Wanted, String> {
    let context = change.context.unwrap_or_default();
    if !context.trim().is_empty() && KeyBindingContextPredicate::parse(&context).is_err() {
        return Err(format!("The context {context} can't be read"));
    }
    for keys in [&change.keys, &change.old_keys].into_iter().flatten() {
        check_keys(keys, os)?;
    }
    Ok(Wanted {
        action: change.action,
        args: change.arguments,
        context,
        keys: change.keys,
        old_keys: change.old_keys,
    })
}

fn check_keys(keys: &str, os: OperatingSystem) -> Result<(), String> {
    let strokes: Vec<&str> = keys.split_whitespace().collect();
    if strokes.is_empty() || strokes.len() > 3 {
        return Err(format!("{keys:?} should be one to three keystrokes, such as \"ctrl-k ctrl-t\""));
    }
    for stroke in strokes {
        if Keystroke::parse_with_os(stroke, os).is_err() {
            return Err(format!("{stroke} is not a keystroke Arc understands"));
        }
    }
    Ok(())
}

fn summary(change: &Change) -> String {
    let keys = |chord: &str| chord_text(chord, cfg!(target_os = "macos"));
    match change {
        Change::Create(new) => format!("Add {}", keys(&new.chord)),
        Change::Edit { old, new, .. } => format!("{} → {}", keys(&old.chord), keys(&new.chord)),
        Change::Delete { old, .. } => format!("Remove {}", keys(&old.chord)),
    }
}

fn describe(row: &Row) -> serde_json::Value {
    json!({
        "action": row.action,
        "arguments": row.args,
        "keys": row.chord,
        "context": row.context,
        "source": row.source.map(|source| source.label()),
        "state": state_text(&row.state),
    })
}

fn state_text(state: &State) -> String {
    match state {
        State::Normal => "active".into(),
        State::Overridden(by) => format!("overridden by the user's binding of {by}"),
        State::Unbound => "turned off by the user's keymap".into(),
        State::Conflict => "conflicts with another of the user's bindings".into(),
    }
}
