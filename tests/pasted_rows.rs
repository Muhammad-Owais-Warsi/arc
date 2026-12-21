#[path = "../src/pasted_rows.rs"]
mod pasted_rows;

use pasted_rows::{PastedRow, for_key, for_value, parse};

fn pairs(rows: &[PastedRow]) -> Vec<(&str, &str)> {
    rows.iter()
        .map(|row| (row.key.as_str(), row.value.as_str()))
        .collect()
}

#[test]
fn json_object_becomes_rows() {
    let rows = parse(r#"{"Accept": "application/json", "X-Count": 3, "X-Empty": null, "X-Obj": {"a": 1}}"#).unwrap();
    assert_eq!(
        pairs(&rows),
        vec![
            ("Accept", "application/json"),
            ("X-Count", "3"),
            ("X-Empty", ""),
            ("X-Obj", r#"{"a":1}"#),
        ]
    );
}

#[test]
fn json_array_of_postman_rows_keeps_disabled_and_files() {
    let rows = parse(
        r#"[
            {"key": "a", "value": "1"},
            {"key": "b", "value": "2", "disabled": true},
            {"key": "doc", "type": "file", "src": "C:/report.pdf"},
            ["c", "3"]
        ]"#,
    )
    .unwrap();
    assert_eq!(pairs(&rows), vec![("a", "1"), ("b", "2"), ("doc", "C:/report.pdf"), ("c", "3")]);
    assert!(rows[0].active && !rows[1].active);
    assert!(rows[2].file && !rows[0].file);
}

#[test]
fn env_lines_with_comments_quotes_and_export() {
    let rows = parse(
        "# database\nexport HOST=localhost\nPORT = 5432\nNAME=\"my app\"\n\nURL=http://a.test:8080/x?y=1\n",
    )
    .unwrap();
    assert_eq!(
        pairs(&rows),
        vec![
            ("HOST", "localhost"),
            ("PORT", "5432"),
            ("NAME", "my app"),
            ("URL", "http://a.test:8080/x?y=1"),
        ]
    );
}

#[test]
fn header_lines_and_postman_bulk_edit() {
    let rows = parse("Content-Type: application/json\nAuthorization: Bearer abc==\n//X-Debug:1").unwrap();
    assert_eq!(
        pairs(&rows),
        vec![
            ("Content-Type", "application/json"),
            ("Authorization", "Bearer abc=="),
            ("X-Debug", "1"),
        ]
    );
    assert!(!rows[2].active);
}

#[test]
fn curl_flags_are_understood() {
    let rows = parse("-H 'Accept: text/html' \\\n--header \"X-Id: 7\" \\\n-F 'avatar=@/tmp/me.png' \\\n-F name=Ada").unwrap();
    assert_eq!(
        pairs(&rows),
        vec![("Accept", "text/html"), ("X-Id", "7"), ("avatar", "/tmp/me.png"), ("name", "Ada")]
    );
    assert!(rows[2].file && !rows[3].file);
}

#[test]
fn query_strings_and_urls_are_decoded() {
    assert_eq!(
        pairs(&parse("page=2&q=hello%20world&tag=a+b").unwrap()),
        vec![("page", "2"), ("q", "hello world"), ("tag", "a b")]
    );
    assert_eq!(
        pairs(&parse("https://api.test/users?sort=name&limit=10#top").unwrap()),
        vec![("sort", "name"), ("limit", "10")]
    );
}

#[test]
fn tab_separated_rows_from_a_spreadsheet() {
    assert_eq!(pairs(&parse("a\t1\nb\t2").unwrap()), vec![("a", "1"), ("b", "2")]);
}

#[test]
fn json_lines_without_braces() {
    assert_eq!(
        pairs(&parse("\"a\": \"1\",\n\"b\": \"2\"").unwrap()),
        vec![("a", "1"), ("b", "2")]
    );
}

#[test]
fn key_paste_splits_only_when_there_is_something_to_split() {
    assert!(for_key("Content-Type").is_none());
    assert!(for_key("https://example.com").is_none());
    assert!(for_key("   ").is_none());
    assert_eq!(pairs(&for_key("Accept: */*").unwrap()), vec![("Accept", "*/*")]);
    assert_eq!(pairs(&for_key("a\nb").unwrap()), vec![("a", ""), ("b", "")]);
}

#[test]
fn value_paste_stays_plain_unless_it_holds_many_rows() {
    assert!(for_value("Bearer abc=def").is_none());
    assert!(for_value(r#"{"a": 1, "b": 2}"#).is_none());
    assert!(for_value("a=1&b=2").is_none());
    assert_eq!(pairs(&for_value("a=1\nb=2").unwrap()), vec![("a", "1"), ("b", "2")]);
    assert_eq!(
        pairs(&for_value("{\n  \"a\": 1,\n  \"b\": 2\n}").unwrap()),
        vec![("a", "1"), ("b", "2")]
    );
}
