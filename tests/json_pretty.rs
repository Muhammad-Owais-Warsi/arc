#[path = "../src/response/json_pretty.rs"]
mod json_pretty;

use json_pretty::{has_long_lines, pretty};

#[test]
fn nested_objects_and_arrays_are_indented() {
    assert_eq!(
        pretty(r#"{"a":1,"b":[true,null,{"c":"d"}]}"#).unwrap(),
        "{\n  \"a\": 1,\n  \"b\": [\n    true,\n    null,\n    {\n      \"c\": \"d\"\n    }\n  ]\n}"
    );
}

#[test]
fn keys_keep_their_order() {
    assert_eq!(pretty(r#"{"z":1,"a":2}"#).unwrap(), "{\n  \"z\": 1,\n  \"a\": 2\n}");
}

#[test]
fn empty_containers_stay_on_one_line() {
    assert_eq!(pretty("{ \"a\" : [ ] , \"b\" : { } }").unwrap(), "{\n  \"a\": [],\n  \"b\": {}\n}");
}

#[test]
fn strings_are_copied_as_they_are() {
    let text = r#"["a \"quoted\" , { word","\\",  "é ✓"]"#;
    assert_eq!(pretty(text).unwrap(), "[\n  \"a \\\"quoted\\\" , { word\",\n  \"\\\\\",\n  \"é ✓\"\n]");
}

#[test]
fn numbers_are_copied_as_they_are() {
    assert_eq!(pretty("[1.0e5,-0.50]").unwrap(), "[\n  1.0e5,\n  -0.50\n]");
}

#[test]
fn already_pretty_text_comes_out_the_same() {
    let text = "{\n  \"a\": [\n    1,\n    2\n  ]\n}";
    assert_eq!(pretty(text).unwrap(), text);
}

#[test]
fn scalars_at_the_top_are_fine() {
    assert_eq!(pretty(" 42 ").unwrap(), "42");
    assert_eq!(pretty("\"hi\"").unwrap(), "\"hi\"");
}

#[test]
fn broken_json_is_refused() {
    for text in ["{\"a\":1", "[1,]", "{\"a\" \"b\"}", "[1 2]", "{\"a\":1]", "[\"open", "hello", "", "{1:2}", "[1]]", "{,}", "{\"a\"}", "{\"a\",1}", "{\"a\":1:2}", "[\"a\":1]", "{\"a\":1,}"] {
        assert_eq!(pretty(text), None, "{text}");
    }
}

#[test]
fn long_lines_are_found() {
    assert!(has_long_lines("short\nthis line is longer", 10));
    assert!(!has_long_lines("short\nlines", 10));
}
