#[path = "../src/git/diff.rs"]
mod diff;

use diff::new_file_patch;

#[test]
fn a_new_file_is_one_added_hunk() {
    assert_eq!(
        new_file_patch("Users/remove", "{\r\n}\r\n"),
        "diff --git a/Users/remove b/Users/remove\nnew file mode 100644\n--- /dev/null\n+++ b/Users/remove\n@@ -0,0 +1,2 @@\n+{\n+}\n"
    );
}

#[test]
fn an_empty_new_file_has_no_hunk() {
    assert!(!new_file_patch("empty", "").contains("@@"));
}

mod between_texts {
    use super::diff::{Mark, between, counts, unified};

    #[test]
    fn finds_the_changed_lines() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
        let new = "a\nb\nC\nd\ne\nf\ng\nh\ni\nj\nk\n";
        let hunks = between(old, new).unwrap();
        assert_eq!(counts(&hunks), (2, 1));
        assert_eq!(hunks.len(), 2);
        let marks: Vec<_> = hunks[0].lines.iter().map(|line| (line.mark, line.text.as_str())).collect();
        assert_eq!(
            marks,
            [
                (Mark::Same, "a"),
                (Mark::Same, "b"),
                (Mark::Removed, "c"),
                (Mark::Added, "C"),
                (Mark::Same, "d"),
                (Mark::Same, "e"),
                (Mark::Same, "f"),
            ]
        );
        assert!(unified(&hunks).starts_with("@@ -1 +1 @@\n a\n b\n-c\n+C\n"));
    }

    #[test]
    fn same_text_has_no_hunks() {
        assert!(between("x\ny\n", "x\ny\n").unwrap().is_empty());
        assert_eq!(counts(&between("", "one\ntwo\n").unwrap()), (2, 0));
    }

    #[test]
    fn refuses_huge_files() {
        let huge = "x\n".repeat(5000);
        assert!(between(&huge, "").is_none());
    }
}
