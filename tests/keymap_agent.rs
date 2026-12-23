#[path = "."]
mod command_palette {
    #[path = "../src/command_palette/ranking.rs"]
    pub mod ranking;
}

#[path = "."]
mod ui {
    #[path = "../src/ui/shortcut.rs"]
    pub mod shortcut;
}

#[path = "."]
mod keymap {
    #[path = "../src/keymap/edit.rs"]
    pub mod edit;
    #[path = "../src/keymap/rows.rs"]
    pub mod rows;
    #[path = "../src/keymap/agent_change.rs"]
    pub mod agent_change;
}

use keymap::agent_change::{Wanted, plan};
use keymap::edit::Change;
use keymap::rows::{Row, Source, State};

fn row(action: &str, chord: &str, source: Source, state: State) -> Row {
    Row {
        action: action.into(),
        chord: Some(chord.into()),
        source: Some(source),
        state,
        ..Row::default()
    }
}

fn wanted(action: &str, keys: Option<&str>, old_keys: Option<&str>) -> Wanted {
    Wanted {
        action: action.into(),
        args: None,
        context: String::new(),
        keys: keys.map(str::to_string),
        old_keys: old_keys.map(str::to_string),
    }
}

fn actions() -> Vec<String> {
    ["arc::ThemeChange", "arc::QuitArc", "agent::AllowAlways"].map(String::from).to_vec()
}

#[test]
fn changing_a_default_edits_it_as_not_yours() {
    let rows = vec![row("arc::ThemeChange", "ctrl-k ctrl-t", Source::Default, State::Normal)];
    let change = plan(&wanted("arc::ThemeChange", Some("ctrl-k  ctrl-e"), Some("ctrl-k ctrl-t")), &rows, &actions()).unwrap();
    match change {
        Change::Edit { old, yours, new } => {
            assert_eq!(old.chord, "ctrl-k ctrl-t");
            assert!(!yours);
            assert_eq!(new.chord, "ctrl-k ctrl-e");
        }
        _ => panic!("expected an edit"),
    }
}

#[test]
fn removing_your_binding_deletes_it() {
    let rows = vec![row("arc::ThemeChange", "ctrl-k ctrl-e", Source::User, State::Normal)];
    let change = plan(&wanted("arc::ThemeChange", None, Some("ctrl-k ctrl-e")), &rows, &actions()).unwrap();
    assert!(matches!(change, Change::Delete { yours: true, .. }));
}

#[test]
fn new_keys_alone_add_a_binding() {
    let change = plan(&wanted("arc::QuitArc", Some("ctrl-shift-q"), None), &[], &actions()).unwrap();
    assert!(matches!(change, Change::Create(binding) if binding.chord == "ctrl-shift-q"));
}

#[test]
fn approval_actions_are_refused() {
    let error = plan(&wanted("agent::AllowAlways", Some("enter"), None), &[], &actions()).err().unwrap();
    assert!(error.contains("answer their own requests"));
}

#[test]
fn unknown_actions_and_missing_bindings_are_reported() {
    assert!(plan(&wanted("arc::Nope", Some("ctrl-y"), None), &[], &actions()).is_err());
    let rows = vec![row("arc::ThemeChange", "ctrl-k ctrl-t", Source::Default, State::Normal)];
    let error = plan(&wanted("arc::ThemeChange", Some("ctrl-y"), Some("ctrl-k ctrl-q")), &rows, &actions()).err().unwrap();
    assert!(error.contains("no binding on ctrl-k ctrl-q"));
}

#[test]
fn turned_off_defaults_and_duplicates_are_not_changed() {
    let rows = vec![
        row("arc::ThemeChange", "ctrl-k ctrl-t", Source::Default, State::Unbound),
        row("arc::ThemeChange", "ctrl-k ctrl-e", Source::User, State::Normal),
    ];
    assert!(plan(&wanted("arc::ThemeChange", Some("ctrl-y"), Some("ctrl-k ctrl-t")), &rows, &actions()).is_err());
    let error = plan(&wanted("arc::ThemeChange", Some("ctrl-k ctrl-e"), None), &rows, &actions()).err().unwrap();
    assert_eq!(error, "That binding already exists");
}

#[test]
fn nothing_to_do_is_an_error() {
    assert!(plan(&wanted("arc::ThemeChange", None, None), &[], &actions()).is_err());
}
