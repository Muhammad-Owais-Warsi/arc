use std::collections::HashSet;

use gpui_kit::{App, KeyBinding, OperatingSystem, Unbind};

use super::USER_META;
use super::rows::{Row, Source, State, mark, sort};
use crate::command_palette::ranking::is_shown;

pub fn rows(cx: &App) -> Vec<Row> {
    let os = cx.platform_info().os;
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let unbound: Vec<(String, String, String)> = keymap
        .bindings()
        .filter_map(|binding| {
            let target = binding.action().as_any().downcast_ref::<Unbind>()?;
            Some((chord(binding, os), context(binding), target.0.to_string()))
        })
        .collect();
    let mut rows: Vec<Row> = keymap
        .bindings()
        .filter(|binding| !disables(binding))
        .map(|binding| row(binding, os))
        .map(|mut row| {
            let is_unbound = row.source != Some(Source::User)
                && unbound.iter().any(|(keys, context, action)| {
                    Some(keys) == row.chord.as_ref() && *context == row.context && *action == row.action
                });
            if is_unbound {
                row.state = State::Unbound;
            }
            row
        })
        .collect();
    mark(&mut rows);
    let bound: HashSet<String> = rows.iter().map(|row| row.action.clone()).collect();
    rows.extend(
        cx.all_action_names()
            .iter()
            .filter(|name| is_shown(name) && !bound.contains(**name))
            .map(|name| Row {
                action: name.to_string(),
                args: None,
                chord: None,
                context: String::new(),
                source: None,
                state: State::Normal,
            }),
    );
    sort(&mut rows);
    rows
}

pub fn action_names(cx: &App) -> Vec<String> {
    let mut names: Vec<String> = cx
        .all_action_names()
        .iter()
        .filter(|name| is_shown(name))
        .map(|name| name.to_string())
        .collect();
    names.sort();
    names
}

fn disables(binding: &KeyBinding) -> bool {
    gpui_kit::is_no_action(binding.action()) || binding.action().as_any().is::<Unbind>()
}

fn row(binding: &KeyBinding, os: OperatingSystem) -> Row {
    let source = match binding.meta() {
        Some(meta) if meta == USER_META => Source::User,
        _ => Source::Default,
    };
    Row {
        action: binding.action().name().to_string(),
        args: binding.action_input().map(|input| input.to_string()),
        chord: Some(chord(binding, os)),
        context: context(binding),
        source: Some(source),
        state: State::Normal,
    }
}

fn chord(binding: &KeyBinding, os: OperatingSystem) -> String {
    binding
        .keystrokes()
        .iter()
        .map(|stroke| stroke.unparse(os))
        .collect::<Vec<_>>()
        .join(" ")
}

fn context(binding: &KeyBinding) -> String {
    binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default()
}
