#[path = "../src/git/status.rs"]
mod status;

use std::path::Path;

use status::{Change, GitStatus, parse};

fn status(output: &str) -> GitStatus {
    GitStatus::from_porcelain(Path::new("/repo"), output)
}

#[test]
fn every_kind_of_change_is_read() {
    let found = parse(" M a.json\0?? b.json\0A  c.json\0 D d.json\0UU e.json\0!! out/\0");
    assert_eq!(
        found,
        vec![
            ("a.json".to_string(), Change::Modified),
            ("b.json".to_string(), Change::Untracked),
            ("c.json".to_string(), Change::Added),
            ("d.json".to_string(), Change::Deleted),
            ("e.json".to_string(), Change::Conflict),
            ("out/".to_string(), Change::Ignored),
        ]
    );
}

#[test]
fn a_rename_keeps_the_new_name_and_skips_the_old_one() {
    let found = parse("R  new.json\0old.json\0 M other.json\0");
    assert_eq!(
        found,
        vec![
            ("new.json".to_string(), Change::Modified),
            ("other.json".to_string(), Change::Modified),
        ]
    );
}

#[test]
fn names_with_spaces_survive() {
    let found = parse("?? cookie demo/get list.json\0");
    assert_eq!(found, vec![("cookie demo/get list.json".to_string(), Change::Untracked)]);
}

#[test]
fn files_get_their_own_change() {
    let status = status(" M auth/login.json\0");
    assert_eq!(status.change(Path::new("/repo/auth/login.json"), true), Some(Change::Modified));
    assert_eq!(status.change(Path::new("/repo/auth/other.json"), true), None);
}

#[test]
fn folders_show_their_most_important_change() {
    let status = status(" M auth/a.json\0?? auth/b.json\0 M bulk/c.json\0");
    assert_eq!(status.change(Path::new("/repo/auth"), false), Some(Change::Untracked));
    assert_eq!(status.change(Path::new("/repo/bulk"), false), Some(Change::Modified));
    assert_eq!(status.change(Path::new("/repo"), false), Some(Change::Untracked));
}

#[test]
fn a_conflict_outranks_everything() {
    let status = status("?? a/x.json\0UU a/y.json\0 D a/z.json\0");
    assert_eq!(status.change(Path::new("/repo/a"), false), Some(Change::Conflict));
}

#[test]
fn ignored_folders_cover_what_is_inside_them() {
    let status = status("!! secrets/\0");
    assert_eq!(status.change(Path::new("/repo/secrets"), false), Some(Change::Ignored));
    assert_eq!(status.change(Path::new("/repo/secrets/key.json"), true), Some(Change::Ignored));
    assert_eq!(status.change(Path::new("/repo"), false), None);
}

#[test]
fn ignored_files_do_not_colour_their_folder() {
    let status = status("!! auth/local.json\0");
    assert_eq!(status.change(Path::new("/repo/auth"), false), None);
}

#[test]
fn changes_stop_at_the_repo_root() {
    let status = status("?? a.json\0");
    assert_eq!(status.change(Path::new("/"), false), None);
}

#[test]
fn a_clean_repo_is_empty() {
    assert_eq!(status(""), GitStatus::default());
}
