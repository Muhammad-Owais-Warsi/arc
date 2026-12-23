#[path = "../src/git/changes.rs"]
mod changes;

use changes::{Branch, Changes, CommitScope, Kind, Section, Staging, Sync, parse_branches};

const HEADERS: &str = "# branch.oid 1234abcd\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -0\0";

fn letter(entry: &changes::Entry) -> char {
    match (entry.section, entry.kind()) {
        (Section::Conflict, _) => '!',
        (Section::Untracked, _) => 'U',
        (_, Kind::Added) => 'A',
        (_, Kind::Modified) => 'M',
        (_, Kind::Deleted) => 'D',
        (_, Kind::Renamed) => 'R',
    }
}

fn parsed(records: &str) -> Changes {
    Changes::parse(&format!("{HEADERS}{records}"))
}

#[test]
fn the_branch_header_is_read() {
    let branch = parsed("").branch;
    assert_eq!(branch.name.as_deref(), Some("main"));
    assert_eq!(branch.upstream.as_deref(), Some("origin/main"));
    assert_eq!((branch.ahead, branch.behind), (2, 0));
    assert!(!branch.unborn);
}

#[test]
fn staged_and_unstaged_halves_are_kept_apart() {
    let changes = parsed(
        "1 M. N... 100644 100644 100644 aaa bbb Auth/login.json\0\
         1 .M N... 100644 100644 100644 aaa bbb Auth/logout.json\0\
         1 MM N... 100644 100644 100644 aaa bbb Users/list.json\0",
    );
    let staging: Vec<_> = changes.entries.iter().map(|e| (e.path.as_str(), e.staging())).collect();
    assert_eq!(
        staging,
        vec![
            ("Auth/login.json", Staging::Staged),
            ("Auth/logout.json", Staging::Unstaged),
            ("Users/list.json", Staging::Partly),
        ]
    );
}

#[test]
fn paths_with_spaces_survive() {
    let changes = parsed("1 .M N... 100644 100644 100644 aaa bbb Cookie Demo/1 Log In.json\0? New Folder/get me.json\0");
    let paths: Vec<_> = changes.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, vec!["Cookie Demo/1 Log In.json", "New Folder/get me.json"]);
}

#[test]
fn renames_keep_the_new_path_and_skip_the_old_one() {
    let changes = parsed("2 R. N... 100644 100644 100644 aaa bbb R100 new.json\0old.json\0? other.json\0");
    assert_eq!(changes.entries.len(), 2);
    assert_eq!(changes.entries[0].path, "new.json");
    assert_eq!(changes.entries[0].staged, Some(Kind::Renamed));
}

#[test]
fn sections_are_ordered_conflicts_then_tracked_then_new() {
    let changes = parsed(
        "? b.json\0\
         1 .D N... 100644 100644 000000 aaa aaa a.json\0\
         u UU N... 100644 100644 100644 100644 aaa bbb ccc c.json\0",
    );
    let order: Vec<_> = changes.entries.iter().map(|e| (e.section, letter(e))).collect();
    assert_eq!(order, vec![(Section::Conflict, '!'), (Section::Tracked, 'D'), (Section::Untracked, 'U')]);
}

#[test]
fn letters_match_the_change() {
    let changes = parsed(
        "1 A. N... 000000 100644 100644 000 bbb added.json\0\
         1 .M N... 100644 100644 100644 aaa bbb modified.json\0",
    );
    let letters: Vec<_> = changes.entries.iter().map(|e| letter(e)).collect();
    assert_eq!(letters, vec!['A', 'M']);
}

#[test]
fn commit_scope_prefers_staged_then_tracked() {
    let staged = parsed("1 M. N... 100644 100644 100644 aaa bbb a.json\0? b.json\0");
    assert_eq!(staged.commit_scope(), Some(CommitScope::Staged(1)));
    let tracked = parsed("1 .M N... 100644 100644 100644 aaa bbb a.json\0? b.json\0");
    assert_eq!(tracked.commit_scope(), Some(CommitScope::Tracked(1)));
    let only_new = parsed("? b.json\0");
    assert_eq!(only_new.commit_scope(), None);
}

#[test]
fn conflicts_block_committing() {
    let changes = parsed("u UU N... 100644 100644 100644 100644 aaa bbb ccc c.json\0");
    assert_eq!(changes.commit_scope(), None);
}

#[test]
fn all_staged_needs_every_entry_staged() {
    assert!(parsed("1 M. N... 100644 100644 100644 aaa bbb a.json\0").all_staged());
    assert!(!parsed("1 M. N... 100644 100644 100644 aaa bbb a.json\0? b.json\0").all_staged());
    assert!(!parsed("").all_staged());
}

#[test]
fn sync_follows_the_branch_state() {
    let branch = |upstream: Option<&str>, ahead, behind| Branch {
        name: Some("main".into()),
        unborn: false,
        upstream: upstream.map(String::from),
        ahead,
        behind,
    };
    assert_eq!(branch(None, 0, 0).sync(), Some(Sync::Publish));
    assert_eq!(branch(Some("origin/main"), 0, 0).sync(), Some(Sync::Fetch));
    assert_eq!(branch(Some("origin/main"), 3, 0).sync(), Some(Sync::Push(3)));
    assert_eq!(branch(Some("origin/main"), 3, 2).sync(), Some(Sync::Pull(2)));
}

#[test]
fn a_fresh_repo_or_detached_head_has_no_sync() {
    let fresh = Changes::parse("# branch.oid (initial)\0# branch.head main\0");
    assert!(fresh.branch.unborn);
    assert_eq!(fresh.branch.sync(), None);
    let detached = Changes::parse("# branch.oid abc\0# branch.head (detached)\0");
    assert_eq!(detached.branch.name, None);
    assert_eq!(detached.branch.sync(), None);
}

#[test]
fn branches_are_listed_with_the_current_one_marked() {
    let branches = parse_branches("*\0main\0Ada\08 minutes ago\0Add columns\n \0feature/login\0Bo\02 days ago\0Fix login\n");
    let names: Vec<(&str, bool)> = branches.iter().map(|branch| (branch.name.as_str(), branch.current)).collect();
    assert_eq!(names, vec![("main", true), ("feature/login", false)]);
    assert_eq!((branches[1].author.as_str(), branches[1].when.as_str(), branches[1].subject.as_str()), ("Bo", "2 days ago", "Fix login"));
}

mod real_git {
    use super::changes::{Changes, Section, Staging};
    use super::letter;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=arc-test", "-c", "user.email=arc-test@example.invalid", "-c", "core.quotePath=false"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("arc-git-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Cookie Demo")).unwrap();
        dir
    }

    #[test]
    fn real_git_output_is_understood() {
        let dir = scratch();
        git(&dir, &["init", "--quiet", "--initial-branch=main"]);
        std::fs::write(dir.join("kept.json"), "{}").unwrap();
        std::fs::write(dir.join("Cookie Demo/1 Log In.json"), "{}").unwrap();
        std::fs::write(dir.join("old name.json"), "{\"a\":1}").unwrap();
        git(&dir, &["add", "--all"]);
        git(&dir, &["commit", "--quiet", "-m", "start"]);

        std::fs::write(dir.join("kept.json"), "{\"changed\":true}").unwrap();
        std::fs::write(dir.join("Cookie Demo/1 Log In.json"), "{\"staged\":true}").unwrap();
        git(&dir, &["add", "Cookie Demo/1 Log In.json"]);
        git(&dir, &["mv", "old name.json", "new name.json"]);
        std::fs::write(dir.join("brand new.json"), "{}").unwrap();

        let output = git(&dir, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"]);
        let changes = Changes::parse(&output);
        let seen: Vec<_> = changes
            .entries
            .iter()
            .map(|e| (e.path.as_str(), e.section, e.staging(), letter(e)))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("Cookie Demo/1 Log In.json", Section::Tracked, Staging::Staged, 'M'),
                ("kept.json", Section::Tracked, Staging::Unstaged, 'M'),
                ("new name.json", Section::Tracked, Staging::Staged, 'R'),
                ("brand new.json", Section::Untracked, Staging::Unstaged, 'U'),
            ]
        );
        assert_eq!(changes.branch.name.as_deref(), Some("main"));
        assert!(!changes.branch.unborn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

mod lines_and_history {
    use super::changes::{Changes, Lines, Tick, ago, line_count, parse_log, parse_numstat, tick_of};

    #[test]
    fn numstat_counts_lines_and_follows_renames() {
        let counts = parse_numstat("3\t1\tAuth/login.json\0-\t-\tlogo.png\0002\t0\t\0old.json\0new.json\0");
        assert_eq!(counts["Auth/login.json"], Lines { added: 3, removed: 1 });
        assert_eq!(counts["logo.png"], Lines::default());
        assert_eq!(counts["new.json"], Lines { added: 2, removed: 0 });
        assert!(!counts.contains_key("old.json"));
    }

    #[test]
    fn staged_and_unstaged_lines_add_up() {
        let mut changes = Changes::parse("1 MM N... 100644 100644 100644 aaa bbb a.json\0? b.json\0");
        let staged = parse_numstat("2\t1\ta.json\0");
        let unstaged = parse_numstat("1\t1\ta.json\0");
        changes.count_lines(&staged, &unstaged);
        assert_eq!(changes.entries[0].lines, Lines { added: 3, removed: 2 });
        assert_eq!(changes.total_lines(), Lines { added: 3, removed: 2 });
    }

    #[test]
    fn a_new_file_counts_its_lines() {
        assert_eq!(line_count("{\n  \"a\": 1\n}\n"), 3);
        assert_eq!(line_count(""), 0);
    }

    #[test]
    fn ticks_roll_up_to_folders() {
        let changes = Changes::parse(
            "1 M. N... 100644 100644 100644 aaa bbb a.json\0\
             1 .M N... 100644 100644 100644 aaa bbb b.json\0",
        );
        assert_eq!(tick_of(&changes.entries[..1]), Tick::On);
        assert_eq!(tick_of(&changes.entries[1..]), Tick::Off);
        assert_eq!(tick_of(&changes.entries), Tick::Mixed);
    }

    #[test]
    fn staging_and_unstaging_flip_the_halves() {
        let mut changes = Changes::parse("1 .M N... 100644 100644 100644 aaa bbb a.json\0? b.json\0");
        changes.entries.iter_mut().for_each(|entry| entry.stage());
        assert!(changes.all_staged());
        changes.entries.iter_mut().for_each(|entry| entry.unstage());
        assert!(changes.entries.iter().all(|entry| entry.tick() == Tick::Off));
    }

    #[test]
    fn the_log_is_read() {
        let log = parse_log("abc\0Add login\0Sam\01700000000\x1e\ndef\0Start\0Sam\01690000000\x1e\n");
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].subject, "Add login");
        assert_eq!(log[1].time, 1690000000);
    }

    #[test]
    fn times_read_like_people_say_them() {
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(60), "1 minute ago");
        assert_eq!(ago(7200), "2 hours ago");
        assert_eq!(ago(3 * 86400), "3 days ago");
        assert_eq!(ago(400 * 86400), "1 year ago");
    }
}

mod remote_urls {
    use super::changes::remote_url;

    #[test]
    fn accepts_the_usual_shapes() {
        for url in [
            "https://github.com/me/arc.git",
            "  git@github.com:me/arc.git ",
            "ssh://git@host/me/arc",
            "file:///C:/repos/arc.git",
        ] {
            assert_eq!(remote_url(url).as_deref(), Some(url.trim()));
        }
    }

    #[test]
    fn rejects_names_and_half_typed_text() {
        for typed in ["", "arc", "https://", "github.com/me/arc", "git@github.com:", "https://x y"] {
            assert_eq!(remote_url(typed), None, "{typed}");
        }
    }
}
