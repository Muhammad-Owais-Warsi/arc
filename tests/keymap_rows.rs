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

#[path = "../src/keymap/rows.rs"]
mod rows;

use rows::{Row, Source, State, chord_text, mark, matches_keys, matches_name, sort};

fn row(action: &str, chord: Option<&str>, source: Option<Source>) -> Row {
    Row {
        action: action.into(),
        args: None,
        chord: chord.map(Into::into),
        context: String::new(),
        source,
        ..Row::default()
    }
}

fn typed(strokes: &[&str]) -> Vec<String> {
    strokes.iter().map(|stroke| stroke.to_string()).collect()
}

#[test]
fn user_rows_come_first_then_defaults_then_unbound() {
    let mut rows = vec![
        row("tabs::CloseTab", None, None),
        row("arc::OpenSettings", Some("ctrl-,"), Some(Source::Default)),
        row("request::SendRequest", Some("ctrl-enter"), Some(Source::User)),
        row("arc::OpenDocs", Some("f1"), Some(Source::Default)),
    ];
    sort(&mut rows);
    let order: Vec<&str> = rows.iter().map(|row| row.action.as_str()).collect();
    assert_eq!(order, ["request::SendRequest", "arc::OpenDocs", "arc::OpenSettings", "tabs::CloseTab"]);
}

#[test]
fn titles_read_like_the_palette() {
    let mut tab = row("tabs::ActivateTab", Some("alt-1"), Some(Source::Default));
    assert_eq!(tab.title(), "tabs: activate tab");
    tab.args = Some("0".into());
    assert_eq!(tab.title(), "tabs: activate tab 0");
}

#[test]
fn name_search_is_fuzzy() {
    let send = row("request::SendRequest", Some("ctrl-enter"), Some(Source::Default));
    assert!(matches_name(&send, ""));
    assert!(matches_name(&send, "send req"));
    assert!(matches_name(&send, "SendRequest"));
    assert!(!matches_name(&send, "theme"));
}

#[test]
fn keystroke_search_finds_strokes_anywhere_unless_exact() {
    let keymap = row("arc::OpenKeymap", Some("ctrl-k ctrl-s"), Some(Source::Default));
    assert!(matches_keys(&keymap, &typed(&[]), false));
    assert!(matches_keys(&keymap, &typed(&["ctrl-s"]), false));
    assert!(matches_keys(&keymap, &typed(&["ctrl-k", "ctrl-s"]), true));
    assert!(!matches_keys(&keymap, &typed(&["ctrl-s"]), true));
    assert!(!matches_keys(&row("tabs::CloseTab", None, None), &typed(&["ctrl-w"]), false));
}

#[test]
fn chords_are_shown_per_system() {
    assert_eq!(chord_text("ctrl-k ctrl-s", false), "Ctrl-K Ctrl-S");
    assert_eq!(chord_text("ctrl-shift-p", false), "Ctrl-Shift-P");
    assert_eq!(chord_text("cmd-k cmd-s", true), "⌘K ⌘S");
    assert_eq!(chord_text("ctrl--", false), "Ctrl--");
}

#[test]
fn your_binding_overrides_a_default_on_the_same_keys() {
    let mut rows = vec![
        row("arc::QuitArc", Some("ctrl-q"), Some(Source::Default)),
        row("theme::ToggleMode", Some("ctrl-q"), Some(Source::User)),
    ];
    mark(&mut rows);
    assert_eq!(rows[0].state, State::Overridden("theme: toggle mode".into()));
    assert_eq!(rows[1].state, State::Normal);
}

#[test]
fn two_of_your_bindings_on_the_same_keys_conflict() {
    let mut rows = vec![
        row("arc::QuitArc", Some("ctrl-q"), Some(Source::User)),
        row("theme::ToggleMode", Some("ctrl-q"), Some(Source::User)),
        row("arc::OpenSettings", Some("ctrl-,"), Some(Source::User)),
    ];
    mark(&mut rows);
    assert_eq!(rows[0].state, State::Conflict);
    assert_eq!(rows[1].state, State::Conflict);
    assert_eq!(rows[2].state, State::Normal);
}

#[test]
fn other_contexts_do_not_clash() {
    let mut rows = vec![
        row("arc::QuitArc", Some("ctrl-q"), Some(Source::Default)),
        Row { context: "FilePanel".into(), ..row("theme::ToggleMode", Some("ctrl-q"), Some(Source::User)) },
    ];
    mark(&mut rows);
    assert_eq!(rows[0].state, State::Normal);
}
