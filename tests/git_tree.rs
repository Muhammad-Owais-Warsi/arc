#[path = "../src/git/changes.rs"]
mod changes;
#[path = "../src/git/tree.rs"]
mod tree;

use std::collections::HashSet;

use changes::{Changes, Section};
use tree::{Row, folder_key, rows, section_key, under};

fn changes(paths: &[&str]) -> Changes {
    let records: String = paths
        .iter()
        .map(|path| format!("1 .M N... 100644 100644 100644 aaa bbb {path}\0"))
        .collect();
    Changes::parse(&records)
}

fn labels(rows: &[Row], changes: &Changes) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Section(section) => format!("[{section:?}]"),
            Row::Folder { label, depth, .. } => format!("{}{label}/", "  ".repeat(*depth)),
            Row::File { index, depth } => format!("{}{}", "  ".repeat(*depth), changes.entries[*index].path.rsplit('/').next().unwrap()),
        })
        .collect()
}

#[test]
fn single_child_folders_fold_into_one_row() {
    let changes = changes(&["packages/core/src/seed/a.py", "packages/core/src/tasks/b.py", "top.json"]);
    let shown = labels(&rows(&changes.entries, &HashSet::new()), &changes);
    assert_eq!(
        shown,
        vec!["[Tracked]", "packages/core/src/", "  seed/", "    a.py", "  tasks/", "    b.py", "top.json"]
    );
}

#[test]
fn folders_come_before_files() {
    let changes = changes(&["tests/z.py", "tests/tasks/a.py"]);
    let shown = labels(&rows(&changes.entries, &HashSet::new()), &changes);
    assert_eq!(shown, vec!["[Tracked]", "tests/", "  tasks/", "    a.py", "  z.py"]);
}

#[test]
fn collapsed_folders_and_sections_hide_their_rows() {
    let changes = changes(&["Auth/a.json", "Auth/b.json", "c.json"]);
    let folded: HashSet<String> = [folder_key(Section::Tracked, "Auth")].into();
    assert_eq!(labels(&rows(&changes.entries, &folded), &changes), vec!["[Tracked]", "Auth/", "c.json"]);
    let folded: HashSet<String> = [section_key(Section::Tracked)].into();
    assert_eq!(labels(&rows(&changes.entries, &folded), &changes), vec!["[Tracked]"]);
}

#[test]
fn files_under_a_folder_are_found_without_lookalikes() {
    let changes = changes(&["Auth/a.json", "Authors/b.json", "Auth/deep/c.json"]);
    let found: Vec<_> = under(&changes.entries, Section::Tracked, Some("Auth")).map(|e| e.path.as_str()).collect();
    assert_eq!(found, vec!["Auth/a.json", "Auth/deep/c.json"]);
    assert_eq!(under(&changes.entries, Section::Tracked, None).count(), 3);
}
