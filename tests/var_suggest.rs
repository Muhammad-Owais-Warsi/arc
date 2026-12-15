#[path = "../src/fs/var_suggest.rs"]
mod var_suggest;

use var_suggest::suggest;

fn names() -> Vec<String> {
    ["base_url", "json_url", "api_key", "token"]
        .iter()
        .map(|n| n.to_string())
        .collect()
}

#[test]
fn an_open_brace_offers_every_variable() {
    let text = "{{";
    let found = suggest(text, text.len(), &names()).expect("suggestions");
    assert_eq!(found.span, 0..2);
    assert_eq!(found.matches, vec!["api_key", "base_url", "json_url", "token"]);
}

#[test]
fn a_partial_name_narrows_the_list() {
    let text = "https://{{js";
    let found = suggest(text, text.len(), &names()).expect("suggestions");
    assert_eq!(found.matches, vec!["json_url"]);
    assert_eq!(&text[found.span.clone()], "{{js");
}

#[test]
fn a_prefix_match_outranks_a_substring_match() {
    let names: Vec<String> = ["my_json", "json_url", "base_url"]
        .iter()
        .map(|n| n.to_string())
        .collect();
    let text = "{{json";
    let found = suggest(text, text.len(), &names).expect("suggestions");
    assert_eq!(found.matches, vec!["json_url", "my_json"]);
}

#[test]
fn a_substring_still_matches_when_no_name_starts_with_it() {
    let text = "{{url";
    let found = suggest(text, text.len(), &names()).expect("suggestions");
    assert_eq!(found.matches, vec!["base_url", "json_url"]);
}

#[test]
fn matching_ignores_case() {
    let text = "{{API";
    let found = suggest(text, text.len(), &names()).expect("suggestions");
    assert_eq!(found.matches, vec!["api_key"]);
}

#[test]
fn a_closed_variable_offers_nothing() {
    let text = "{{json_url}}";
    assert_eq!(suggest(text, text.len(), &names()), None);
}

#[test]
fn text_outside_braces_offers_nothing() {
    let text = "https://example.com";
    assert_eq!(suggest(text, text.len(), &names()), None);
}

#[test]
fn an_unknown_partial_offers_nothing() {
    let text = "{{zzz";
    assert_eq!(suggest(text, text.len(), &names()), None);
}

#[test]
fn the_caret_position_decides_the_span() {
    let text = "{{json}}/path";
    assert_eq!(suggest(text, text.len(), &names()), None);
    let found = suggest(text, 6, &names()).expect("suggestions");
    assert_eq!(found.span, 0..8);
    assert_eq!(found.matches, vec!["json_url"]);
}

#[test]
fn a_second_brace_pair_wins_over_an_earlier_one() {
    let text = "{{base_url}}/x/{{js";
    let found = suggest(text, text.len(), &names()).expect("suggestions");
    assert_eq!(&text[found.span.clone()], "{{js");
}

#[test]
fn an_auto_closed_pair_is_replaced_rather_than_doubled() {
    let text = "{\"a\": {{ba}}}";
    let caret = text.find("ba").unwrap() + 2;
    let found = suggest(text, caret, &names()).expect("suggestions");
    assert_eq!(&text[found.span], "{{ba}}");
}

#[test]
fn completing_inside_a_name_replaces_the_whole_name() {
    let text = "{{base_old}}/users";
    let found = suggest(text, "{{base".len(), &names()).expect("suggestions");
    assert_eq!(&text[found.span], "{{base_old}}");
}

#[test]
fn a_later_variable_is_never_swallowed() {
    let text = "{{ba {{token}}";
    let found = suggest(text, "{{ba".len(), &names()).expect("suggestions");
    assert_eq!(&text[found.span], "{{ba");
}

#[test]
fn the_objects_own_brace_is_kept() {
    let text = "{\"a\": {{ba}";
    let found = suggest(text, text.len() - 1, &names()).expect("suggestions");
    assert_eq!(&text[found.span], "{{ba");
}
