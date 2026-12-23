#[path = "../src/command_palette/ranking.rs"]
mod ranking;

use ranking::{fuzzy_match, humanize, is_shown, rank, remember};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| humanize(name)).collect()
}

fn ranked_labels(query: &str, list: &[String], recent: &[String]) -> Vec<String> {
    rank(query, list, recent)
        .into_iter()
        .map(|found| list[found.index].clone())
        .collect()
}

#[test]
fn action_names_read_like_zed() {
    assert_eq!(humanize("arc::ToggleFilePanel"), "arc: toggle file panel");
    assert_eq!(humanize("request::CopyURL"), "request: copy url");
    assert_eq!(humanize("file_panel::CreateFile"), "file panel: create file");
    assert_eq!(humanize("arc::ImportOpenApi"), "arc: import open api");
    assert_eq!(humanize("arc::OpenURLBar"), "arc: open url bar");
}

#[test]
fn only_arcs_own_actions_are_listed() {
    assert!(is_shown("arc::ToggleFilePanel"));
    assert!(is_shown("tabs::NewRequestTab"));
    assert!(!is_shown("input::Backspace"));
    assert!(!is_shown("menu::Confirm"));
    assert!(!is_shown("arc::FinishSetup"));
    assert!(!is_shown("agent::AllowOnce"));
    assert!(!is_shown("command_palette::Toggle"));
}

#[test]
fn letters_must_appear_in_order() {
    assert!(fuzzy_match("tfp", "arc: toggle file panel").is_some());
    assert!(fuzzy_match("pft", "arc: toggle file panel").is_none());
    assert!(fuzzy_match("xyz", "arc: toggle file panel").is_none());
}

#[test]
fn matching_ignores_case_and_spaces() {
    let found = fuzzy_match("New Tab", "tabs: new request tab").unwrap();
    assert_eq!(found.positions.len(), 6);
}

#[test]
fn positions_point_at_the_matched_letters() {
    let label = "arc: toggle file panel";
    let found = fuzzy_match("tfp", label).unwrap();
    let picked: String = found.positions.iter().map(|&at| &label[at..at + 1]).collect();
    assert_eq!(picked, "tfp");
    assert_eq!(found.positions, vec![5, 12, 17]);
}

#[test]
fn word_starts_beat_letters_buried_in_words() {
    let list = names(&["arc::OpenSettings", "arc::ToggleFilePanel", "arc::OpenSettingsFile"]);
    assert_eq!(ranked_labels("tfp", &list, &[])[0], "arc: toggle file panel");
}

#[test]
fn a_closer_match_ranks_first() {
    let list = names(&["arc::OpenSettingsFile", "arc::OpenSettings"]);
    let order = ranked_labels("open settings", &list, &[]);
    assert_eq!(order[0], "arc: open settings");
}

#[test]
fn recent_commands_come_first_with_no_query() {
    let list = names(&["arc::QuitArc", "arc::OpenSettings", "tabs::CloseTab"]);
    let recent = vec!["tabs: close tab".to_string()];
    let order = ranked_labels("", &list, &recent);
    assert_eq!(order, vec!["tabs: close tab", "arc: open settings", "arc: quit arc"]);
}

#[test]
fn recent_commands_break_ties_between_equal_matches() {
    let list = names(&["arc::DockSidebarLeft", "arc::DockSidebarRight"]);
    let recent = vec!["arc: dock sidebar right".to_string()];
    assert_eq!(ranked_labels("dock sidebar", &list, &recent)[0], "arc: dock sidebar right");
}

#[test]
fn remembering_moves_a_command_to_the_front_and_keeps_the_list_short() {
    let mut recent = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    remember(&mut recent, "c", 3);
    assert_eq!(recent, vec!["c", "a", "b"]);
    remember(&mut recent, "d", 3);
    assert_eq!(recent, vec!["d", "c", "a"]);
}
