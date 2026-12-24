#[path = "../src/response/json_paint.rs"]
mod json_paint;

use json_paint::{Folds, Paint, paint};

fn painted(text: &str) -> Vec<(&str, Paint)> {
    paint(text)
        .into_iter()
        .map(|(range, kind)| (&text[range], kind))
        .collect()
}

fn folds(chunks: &[&str]) -> Vec<(usize, usize)> {
    let mut folds = Folds::default();
    for chunk in chunks {
        folds.feed(chunk);
    }
    folds.finish()
}

#[test]
fn a_key_is_a_property_and_its_value_a_string() {
    assert_eq!(
        painted(r#"  "name": "Ada","#),
        vec![
            ("  ", Paint::Plain),
            (r#""name""#, Paint::Property),
            (":", Paint::Punctuation),
            (" ", Paint::Plain),
            (r#""Ada""#, Paint::String),
            (",", Paint::Punctuation),
        ]
    );
}

#[test]
fn numbers_booleans_and_null_get_their_own_colours() {
    assert_eq!(
        painted("[-1.5e3, true, false, null]"),
        vec![
            ("[", Paint::Punctuation),
            ("-1.5e3", Paint::Number),
            (",", Paint::Punctuation),
            (" ", Paint::Plain),
            ("true", Paint::Boolean),
            (",", Paint::Punctuation),
            (" ", Paint::Plain),
            ("false", Paint::Boolean),
            (",", Paint::Punctuation),
            (" ", Paint::Plain),
            ("null", Paint::Null),
            ("]", Paint::Punctuation),
        ]
    );
}

#[test]
fn an_escaped_quote_stays_inside_the_string() {
    assert_eq!(
        painted(r#""say \"hi\" {now}""#),
        vec![(r#""say \"hi\" {now}""#, Paint::String)]
    );
}

#[test]
fn a_key_spaced_from_its_colon_is_still_a_property() {
    assert_eq!(painted(r#""id" :1"#)[0], (r#""id""#, Paint::Property));
}

#[test]
fn an_unclosed_string_ends_at_the_line_end() {
    assert_eq!(
        painted("\"open\n1"),
        vec![
            ("\"open", Paint::String),
            ("\n", Paint::Plain),
            ("1", Paint::Number)
        ]
    );
}

#[test]
fn the_runs_cover_every_byte_in_order() {
    let text = "{\n  \"a\": [1, {\"b\": \"x\"}],\n  ünïcode: 2\n}";
    let runs = paint(text);
    let mut at = 0;
    for (range, _) in &runs {
        assert_eq!(range.start, at);
        at = range.end;
    }
    assert_eq!(at, text.len());
}

#[test]
fn a_fold_keeps_its_closing_bracket_visible() {
    assert_eq!(folds(&["{\n  \"a\": 1,\n  \"b\": 2\n}"]), vec![(0, 3)]);
}

#[test]
fn a_block_of_two_lines_has_no_fold() {
    assert_eq!(folds(&["{\n}"]), vec![]);
    assert_eq!(folds(&["[\n  1\n]"]), vec![(0, 2)]);
}

#[test]
fn nested_blocks_fold_on_their_own_lines() {
    let text = "{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": 3\n}";
    assert_eq!(folds(&[text]), vec![(0, 6), (1, 4)]);
}

#[test]
fn brackets_inside_strings_are_ignored() {
    assert_eq!(folds(&["{\n  \"a\": \"{[\",\n  \"b\": 1\n}"]), vec![(0, 3)]);
}

#[test]
fn a_line_that_opens_two_blocks_folds_the_outer_one() {
    assert_eq!(folds(&["[{\n  \"a\": 1,\n  \"b\": 2\n}]"]), vec![(0, 3)]);
}

#[test]
fn folds_read_across_chunk_boundaries() {
    assert_eq!(
        folds(&["{\n  \"a\": \"x\\", "\"y\",\n  \"b\": 1\n", "}"]),
        vec![(0, 3)]
    );
}
