#[path = "../src/git/hunks.rs"]
mod hunks;

use hunks::{Change, Side, changes};

const PATCH: &str = "diff --git a/Users/list b/Users/list\nindex 1..2 100644\n--- a/Users/list\n+++ b/Users/list\n@@ -2 +2 @@ {\n-  \"method\": \"GET\",\r\n+  \"method\": \"POST\",\r\n@@ -5,0 +6,2 @@\n+  a\n+  b\ndiff --git a/Old b/Old\ndeleted file mode 100644\n--- a/Old\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-x\n-y\n";

#[test]
fn every_hunk_becomes_its_own_change_with_its_file_header() {
    let found = changes(PATCH);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].path, "Users/list");
    assert_eq!(
        found[0].patch,
        "diff --git a/Users/list b/Users/list\nindex 1..2 100644\n--- a/Users/list\n+++ b/Users/list\n@@ -2 +2 @@ {\n-  \"method\": \"GET\",\r\n+  \"method\": \"POST\",\r\n"
    );
    assert!(found[1].patch.starts_with("diff --git a/Users/list"));
    assert!(found[1].patch.ends_with("@@ -5,0 +6,2 @@\n+  a\n+  b\n"));
}

#[test]
fn ranges_default_to_one_line_and_read_counts() {
    let found = changes(PATCH);
    assert_eq!((found[0].old_start, found[0].old_len, found[0].new_start, found[0].new_len), (2, 1, 2, 1));
    assert_eq!((found[1].old_start, found[1].old_len, found[1].new_start, found[1].new_len), (5, 0, 6, 2));
}

#[test]
fn a_deleted_file_is_named_by_its_old_path() {
    assert_eq!(changes(PATCH)[2].path, "Old");
}

#[test]
fn the_first_line_is_the_first_removed_line_or_else_the_first_added_one() {
    let found = changes(PATCH);
    assert_eq!(found[0].first_line(), (Side::Old, 2));
    assert_eq!(found[1].first_line(), (Side::New, 6));
    assert_eq!(found[2].first_line(), (Side::Old, 1));
}

#[test]
fn a_change_covers_only_its_own_lines() {
    let found = changes(PATCH);
    assert!(found[1].covers(Side::New, 6));
    assert!(found[1].covers(Side::New, 7));
    assert!(!found[1].covers(Side::New, 8));
    assert!(!found[1].covers(Side::Old, 5));
    assert!(found[2].covers(Side::Old, 1));
}

#[test]
fn text_without_hunks_has_no_changes() {
    assert!(changes("").is_empty());
    assert!(changes("diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n").is_empty());
}

#[test]
fn changes_touch_only_when_their_new_lines_meet_in_the_same_file() {
    let at = |path: &str, new_start, new_len| Change { path: path.into(), patch: String::new(), old_start: 1, old_len: 1, new_start, new_len };
    assert!(at("a", 2, 3).touches(&at("a", 4, 1)));
    assert!(!at("a", 2, 3).touches(&at("a", 5, 1)));
    assert!(!at("a", 2, 3).touches(&at("b", 2, 3)));
    assert!(at("a", 4, 0).touches(&at("a", 4, 0)));
}
