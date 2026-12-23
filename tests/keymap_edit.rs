#[path = "../src/keymap/edit.rs"]
mod edit;

use edit::{Binding, Broken, add_binding, add_unbind, remove_binding, same_binding, same_chord};
use serde_json::json;

const STARTER: &str = "// Arc keymap\n//\n// A note\n[\n  {\n    \"bindings\": {\n      // \"ctrl-shift-enter\": \"request::SendRequest\"\n    }\n  }\n]\n";

fn binding(context: &str, chord: &str, action: &str) -> Binding {
    Binding {
        context: context.into(),
        chord: chord.into(),
        action: action.into(),
        args: None,
    }
}

fn parse(text: &str) -> serde_json::Value {
    let without_comments: String = text
        .lines()
        .map(|line| match line.trim_start().starts_with("//") {
            true => "",
            false => line,
        })
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str(&without_comments).expect("still valid JSON")
}

#[test]
fn adding_keeps_comments_and_appends_a_section() {
    let text = add_binding(STARTER, &binding("FilePanel", "ctrl-k n", "file_panel::NewFile")).unwrap();
    assert!(text.starts_with("// Arc keymap\n//\n// A note\n["));
    assert!(text.contains("// \"ctrl-shift-enter\""));
    assert_eq!(
        parse(&text)[1],
        json!({ "context": "FilePanel", "bindings": { "ctrl-k n": "file_panel::NewFile" } })
    );
}

#[test]
fn a_binding_without_context_leaves_context_out() {
    let text = add_binding("[]", &binding("", "ctrl-g", "theme::ToggleMode")).unwrap();
    assert_eq!(parse(&text), json!([{ "bindings": { "ctrl-g": "theme::ToggleMode" } }]));
}

#[test]
fn arguments_are_written_with_the_action() {
    let mut with_args = binding("", "alt-1", "tabs::ActivateTab");
    with_args.args = Some(json!(0));
    let text = add_binding("[]", &with_args).unwrap();
    assert_eq!(parse(&text)[0]["bindings"]["alt-1"], json!(["tabs::ActivateTab", 0]));
}

#[test]
fn adding_after_a_section_without_a_comma_adds_one() {
    let first = "[\n  { \"bindings\": { \"ctrl-a\": \"x::A\" } }\n]";
    let text = add_binding(first, &binding("", "ctrl-b", "x::B")).unwrap();
    assert_eq!(parse(&text).as_array().unwrap().len(), 2);
}

#[test]
fn adding_after_a_trailing_comma_keeps_it_valid() {
    let first = "[\n  { \"bindings\": { \"ctrl-a\": \"x::A\" } },\n  // later\n]";
    let text = add_binding(first, &binding("", "ctrl-b", "x::B")).unwrap();
    assert!(text.contains("// later"));
    assert_eq!(parse(&text).as_array().unwrap().len(), 2);
}

#[test]
fn unbinding_writes_the_unbind_section() {
    let text = add_unbind("[]", "RequestPlayground", "ctrl-s", "request::SaveRequest").unwrap();
    assert_eq!(
        parse(&text)[0],
        json!({ "context": "RequestPlayground", "unbind": { "ctrl-s": ["gpui::Unbind", "request::SaveRequest"] } })
    );
}

#[test]
fn removing_takes_out_only_that_binding() {
    let text = "[\n  {\n    \"context\": \"Editor\",\n    \"bindings\": {\n      \"ctrl-a\": \"x::A\",\n      \"ctrl-b\": \"x::B\"\n    }\n  }\n]";
    let removed = remove_binding(text, "Editor", "ctrl-a", "x::A").unwrap().unwrap();
    assert_eq!(parse(&removed)[0]["bindings"], json!({ "ctrl-b": "x::B" }));
    let removed = remove_binding(text, "Editor", "ctrl-b", "x::B").unwrap().unwrap();
    assert_eq!(parse(&removed)[0]["bindings"], json!({ "ctrl-a": "x::A" }));
}

#[test]
fn removing_matches_context_and_action() {
    let text = "[{ \"bindings\": { \"ctrl-a\": [\"x::A\", 1] } }]";
    assert_eq!(remove_binding(text, "Editor", "ctrl-a", "x::A").unwrap(), None);
    assert_eq!(remove_binding(text, "", "ctrl-a", "x::B").unwrap(), None);
    let removed = remove_binding(text, "", "ctrl-a", "x::A").unwrap().unwrap();
    assert_eq!(parse(&removed), json!([]));
}

#[test]
fn a_broken_file_is_reported_not_rewritten() {
    assert_eq!(add_binding("[ { \"bindings\": ", &binding("", "a", "x::A")), Err(Broken));
    assert_eq!(remove_binding("not json", "", "a", "x::A"), Err(Broken));
}

#[test]
fn chords_compare_by_strokes() {
    assert!(same_chord("ctrl-k  ctrl-s", "ctrl-k ctrl-s"));
    assert!(!same_chord("ctrl-k", "ctrl-k ctrl-s"));
}

#[test]
fn editing_your_binding_replaces_it() {
    let text = add_binding("[]", &binding("", "ctrl-g", "theme::ToggleMode")).unwrap();
    let change = edit::Change::Edit {
        old: binding("", "ctrl-g", "theme::ToggleMode"),
        yours: true,
        new: binding("", "ctrl-shift-g", "theme::ToggleMode"),
    };
    let text = edit::apply(&text, &change).unwrap();
    let sections = parse(&text);
    let all = sections.as_array().unwrap();
    assert!(all.iter().all(|section| section["bindings"].get("ctrl-g").is_none()));
    assert!(all.iter().any(|section| section["bindings"]["ctrl-shift-g"] == json!("theme::ToggleMode")));
}

#[test]
fn editing_a_default_unbinds_the_old_keys() {
    let change = edit::Change::Edit {
        old: binding("", "ctrl-k ctrl-t", "arc::ThemeChange"),
        yours: false,
        new: binding("", "ctrl-t", "arc::ThemeChange"),
    };
    let sections = parse(&edit::apply("[]", &change).unwrap());
    assert_eq!(sections[0]["unbind"]["ctrl-k ctrl-t"], json!(["gpui::Unbind", "arc::ThemeChange"]));
    assert_eq!(sections[1]["bindings"]["ctrl-t"], json!("arc::ThemeChange"));
}

#[test]
fn deleting_yours_removes_and_deleting_a_default_unbinds() {
    let text = add_binding("[]", &binding("FilePanel", "alt-x", "file_panel::TrashItem")).unwrap();
    let mine = edit::Change::Delete { old: binding("FilePanel", "alt-x", "file_panel::TrashItem"), yours: true };
    assert_eq!(parse(&edit::apply(&text, &mine).unwrap()), json!([]));
    let default = edit::Change::Delete { old: binding("FilePanel", "f2", "file_panel::RenameItem"), yours: false };
    assert_eq!(
        parse(&edit::apply("[]", &default).unwrap())[0]["unbind"]["f2"],
        json!(["gpui::Unbind", "file_panel::RenameItem"])
    );
}

#[test]
fn same_binding_ignores_spacing_but_not_context_or_action() {
    let base = binding("", "ctrl-k ctrl-r", "arc::ThemeChange");
    assert!(same_binding(&base, &binding(" ", "ctrl-k  ctrl-r", "arc::ThemeChange")));
    assert!(!same_binding(&base, &binding("Editor", "ctrl-k ctrl-r", "arc::ThemeChange")));
    assert!(!same_binding(&base, &binding("", "ctrl-k ctrl-r", "arc::QuitArc")));
    assert!(!same_binding(&base, &binding("", "ctrl-k r", "arc::ThemeChange")));
}

#[test]
fn removing_the_last_binding_drops_its_section() {
    let one = add_binding(STARTER, &binding("", "ctrl-k ctrl-q", "arc::ThemeChange")).unwrap();
    let two = add_binding(&one, &binding("", "ctrl-k ctrl-y", "arc::ThemeChange")).unwrap();
    let removed = remove_binding(&two, "", "ctrl-k ctrl-q", "arc::ThemeChange").unwrap().unwrap();
    assert!(!removed.contains("ctrl-k ctrl-q"));
    assert!(removed.contains("ctrl-k ctrl-y"));
    assert!(!removed.replace(char::is_whitespace, "").contains("\"bindings\":{}"));
    parse(&removed);
}

#[test]
fn deleting_your_replacement_brings_the_default_back() {
    let edit = edit::Change::Edit {
        old: binding("", "ctrl-k ctrl-t", "arc::ThemeChange"),
        yours: false,
        new: binding("", "ctrl-k ctrl-e", "arc::ThemeChange"),
    };
    let edited = edit::apply(STARTER, &edit).unwrap();
    assert!(edited.contains("gpui::Unbind"));
    let delete = edit::Change::Delete { old: binding("", "ctrl-k ctrl-e", "arc::ThemeChange"), yours: true };
    let deleted = edit::apply(&edited, &delete).unwrap();
    assert!(!deleted.contains("ctrl-k ctrl-e"));
    assert!(!deleted.contains("gpui::Unbind"));
    assert!(deleted.contains("// A note"));
    parse(&deleted);
}

#[test]
fn the_default_stays_off_while_another_binding_of_yours_remains() {
    let edit = edit::Change::Edit {
        old: binding("", "ctrl-k ctrl-t", "arc::ThemeChange"),
        yours: false,
        new: binding("", "ctrl-k ctrl-e", "arc::ThemeChange"),
    };
    let edited = edit::apply(STARTER, &edit).unwrap();
    let both = add_binding(&edited, &binding("", "ctrl-k ctrl-q", "arc::ThemeChange")).unwrap();
    let delete = edit::Change::Delete { old: binding("", "ctrl-k ctrl-e", "arc::ThemeChange"), yours: true };
    let deleted = edit::apply(&both, &delete).unwrap();
    assert!(deleted.contains("gpui::Unbind"));
    assert!(deleted.contains("ctrl-k ctrl-q"));
}
