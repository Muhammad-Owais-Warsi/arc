#[allow(dead_code)]
mod git {
    #[path = "../../src/git/askpass.rs"]
    pub mod askpass;
    #[path = "../../src/git/changes.rs"]
    pub mod changes;
    #[path = "../../src/git/diff.rs"]
    pub mod diff;
    #[path = "../../src/git/hosting.rs"]
    pub mod hosting;
    #[path = "../../src/git/hunks.rs"]
    pub mod hunks;
    #[path = "../../src/git/repo.rs"]
    pub mod repo;
    #[path = "../../src/git/status.rs"]
    pub mod status;
}

use std::path::{Path, PathBuf};
use std::process::Command;

use git::hunks::Change;
use git::repo::Repo;

const BEFORE: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\n";
const AFTER: &str = "one\nTWO\nthree\nfour\nfive\nsix\nseven\neight\nnine\nTEN\n";

fn shell(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn repo_with_two_changes(name: &str) -> (PathBuf, Repo) {
    let dir = std::env::temp_dir().join(format!("arc-hunks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    shell(&dir, &["init", "-q", "-b", "main"]);
    shell(&dir, &["config", "core.autocrlf", "false"]);
    std::fs::write(dir.join("notes"), BEFORE).unwrap();
    shell(&dir, &["add", "-A"]);
    shell(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "start"]);
    std::fs::write(dir.join("notes"), AFTER).unwrap();
    let repo = Repo::open(&dir).unwrap();
    (dir, repo)
}

fn found(repo: &Repo) -> Vec<Change> {
    repo.uncommitted().unwrap().changes.into_iter().map(|(change, _)| change).collect()
}

fn staged_flags(repo: &Repo) -> Vec<bool> {
    repo.uncommitted().unwrap().changes.into_iter().map(|(_, staged)| staged).collect()
}

#[test]
fn each_edit_is_its_own_change() {
    let (dir, repo) = repo_with_two_changes("split");
    let found = found(&repo);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].new_start, found[1].new_start), (2, 10));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn staging_one_change_leaves_the_other_unstaged() {
    let (dir, repo) = repo_with_two_changes("stage");
    let found = found(&repo);
    repo.stage_change(&found[0]).unwrap();
    let staged = shell(&dir, &["diff", "--cached", "-U0"]);
    assert!(staged.contains("+TWO") && !staged.contains("+TEN"));
    assert_eq!(staged_flags(&repo), vec![true, false]);
    repo.unstage_change(&found[0]).unwrap();
    assert!(shell(&dir, &["diff", "--cached"]).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn restoring_one_change_reverts_only_those_lines() {
    let (dir, repo) = repo_with_two_changes("restore");
    let found = found(&repo);
    repo.restore_change(&found[1]).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), AFTER.replace("TEN", "ten"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn restoring_a_staged_change_also_takes_it_out_of_the_index() {
    let (dir, repo) = repo_with_two_changes("restore-staged");
    let found = found(&repo);
    repo.stage_change(&found[0]).unwrap();
    repo.restore_change(&found[0]).unwrap();
    assert!(shell(&dir, &["diff", "--cached"]).is_empty());
    assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), AFTER.replace("TWO", "two"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nothing_is_staged_until_a_change_is_added() {
    let (dir, repo) = repo_with_two_changes("flags");
    assert_eq!(staged_flags(&repo), vec![false, false]);
    shell(&dir, &["add", "notes"]);
    assert_eq!(staged_flags(&repo), vec![true, true]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_new_file_is_unstaged_until_added() {
    let (dir, repo) = repo_with_two_changes("new");
    std::fs::write(dir.join("fresh"), "hello\n").unwrap();
    let flag = |repo: &Repo| repo.uncommitted().unwrap().changes.into_iter().find(|(change, _)| change.path == "fresh").map(|(_, staged)| staged);
    assert_eq!(flag(&repo), Some(false));
    shell(&dir, &["add", "fresh"]);
    assert_eq!(flag(&repo), Some(true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn environment_values_are_never_listed_or_staged() {
    let (dir, repo) = repo_with_two_changes("secrets");
    std::fs::create_dir_all(dir.join(".arc")).unwrap();
    std::fs::write(dir.join(".arc/environments.json"), "{\"value\": \"password\"}\n").unwrap();
    let listed = |repo: &Repo| repo.changes().unwrap().entries.iter().any(|entry| entry.path.ends_with("environments.json"));
    assert!(!listed(&repo));
    repo.stage_all().unwrap();
    repo.stage(&[".arc".to_string()]).unwrap();
    assert!(!shell(&dir, &["diff", "--cached", "--name-only"]).contains("environments.json"));
    assert!(found(&repo).iter().all(|change| !change.path.ends_with("environments.json")));
    let _ = std::fs::remove_dir_all(dir);
}

fn unborn_repo(name: &str) -> (PathBuf, Repo) {
    let dir = std::env::temp_dir().join(format!("arc-unborn-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    shell(&dir, &["init", "-q", "-b", "main"]);
    shell(&dir, &["config", "core.autocrlf", "false"]);
    std::fs::write(dir.join("here.json"), BEFORE).unwrap();
    shell(&dir, &["add", "here.json"]);
    std::fs::write(dir.join("here.json"), AFTER).unwrap();
    let repo = Repo::open(&dir).unwrap();
    (dir, repo)
}

fn unborn_changes(repo: &Repo) -> Vec<Change> {
    repo.uncommitted().unwrap().changes.into_iter().map(|(change, _)| change).collect()
}

#[test]
fn staging_an_edited_new_file_brings_the_index_up_to_date() {
    let (dir, repo) = unborn_repo("stage");
    let change = unborn_changes(&repo).remove(0);
    repo.stage_change(&change).unwrap();
    assert_eq!(shell(&dir, &["diff", "--name-only"]), "");
    assert_eq!(shell(&dir, &["show", ":here.json"]), AFTER);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unstaging_a_new_file_takes_it_out_of_the_index() {
    let (dir, repo) = unborn_repo("unstage");
    let change = unborn_changes(&repo).remove(0);
    repo.unstage_change(&change).unwrap();
    assert_eq!(shell(&dir, &["ls-files", "--cached"]), "");
    assert_eq!(std::fs::read_to_string(dir.join("here.json")).unwrap(), AFTER);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn staging_an_edit_on_top_of_a_staged_one_stages_the_new_lines() {
    let (dir, repo) = repo_with_two_changes("layered");
    shell(&dir, &["add", "notes"]);
    std::fs::write(dir.join("notes"), AFTER.replace("TWO", "Two")).unwrap();
    let first = found(&repo).into_iter().find(|change| change.new_start == 2).unwrap();
    repo.stage_change(&first).unwrap();
    assert_eq!(shell(&dir, &["diff", "--name-only"]), "");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn restoring_an_edit_on_top_of_a_staged_one_goes_back_to_the_commit() {
    let (dir, repo) = repo_with_two_changes("layered-restore");
    shell(&dir, &["add", "notes"]);
    std::fs::write(dir.join("notes"), AFTER.replace("TWO", "Two")).unwrap();
    let first = found(&repo).into_iter().find(|change| change.new_start == 2).unwrap();
    repo.restore_change(&first).unwrap();
    let text = std::fs::read_to_string(dir.join("notes")).unwrap();
    assert_eq!(text, BEFORE.replace("ten", "TEN"));
    assert_eq!(shell(&dir, &["show", ":notes"]), BEFORE.replace("ten", "TEN"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_branch_with_no_commits_yet_is_still_listed() {
    let (dir, repo) = unborn_repo("branches");
    shell(&dir, &["switch", "-q", "-c", "new"]);
    let names: Vec<(String, bool)> = repo.branches().unwrap().into_iter().map(|branch| (branch.name, branch.current)).collect();
    assert_eq!(names, vec![("new".to_string(), true)]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn creating_a_branch_before_the_first_commit_keeps_the_current_one() {
    let (dir, repo) = unborn_repo("create");
    assert!(repo.create_branch("other").is_err());
    assert_eq!(shell(&dir, &["symbolic-ref", "--short", "HEAD"]).trim(), "main");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn after_the_first_commit_nothing_is_left_uncommitted() {
    let (dir, repo) = unborn_repo("first-commit");
    assert_eq!(unborn_changes(&repo).len(), 1);
    shell(&dir, &["add", "-A"]);
    shell(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "first"]);
    assert!(unborn_changes(&repo).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
