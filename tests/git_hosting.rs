#[path = "../src/git/hosting.rs"]
mod hosting;

use hosting::{Host, Hosting};

#[test]
fn reads_every_remote_shape() {
    for remote in [
        "https://github.com/Muhammad-Owais-Warsi/arc.git",
        "https://github.com/Muhammad-Owais-Warsi/arc",
        "https://token@github.com/Muhammad-Owais-Warsi/arc.git/",
        "git@github.com:Muhammad-Owais-Warsi/arc.git",
        "ssh://git@github.com:22/Muhammad-Owais-Warsi/arc.git",
        "  GitHub.com:Muhammad-Owais-Warsi/arc ",
    ] {
        let hosting = Hosting::from_remote(remote).unwrap_or_else(|| panic!("{remote}"));
        assert_eq!(hosting.host, Host::GitHub);
        assert_eq!(hosting.page, "https://github.com/Muhammad-Owais-Warsi/arc", "{remote}");
    }
}

#[test]
fn never_leaks_credentials_into_links() {
    let hosting = Hosting::from_remote("https://me:secret@github.com/me/arc.git").unwrap();
    assert!(!hosting.page.contains("secret"));
}

#[test]
fn builds_pages() {
    let github = Hosting::from_remote("git@github.com:me/arc.git").unwrap();
    assert_eq!(github.branch("feature/x y"), "https://github.com/me/arc/tree/feature/x%20y");
    assert_eq!(github.commit("abc123"), "https://github.com/me/arc/commit/abc123");
    assert_eq!(github.new_pull_request("fix#1"), "https://github.com/me/arc/compare/fix%231?expand=1");
    let gitlab = Hosting::from_remote("https://gitlab.com/group/sub/arc.git").unwrap();
    assert_eq!(gitlab.page, "https://gitlab.com/group/sub/arc");
    assert_eq!(gitlab.commit("abc"), "https://gitlab.com/group/sub/arc/-/commit/abc");
    assert_eq!(gitlab.pull_request_label(), "Create Merge Request");
}

#[test]
fn ignores_other_hosts_and_local_paths() {
    for remote in ["", "C:/repos/arc.git", "file:///C:/repos/arc.git", "https://example.com/me/arc", "git@github.com:arc"] {
        assert_eq!(Hosting::from_remote(remote), None, "{remote}");
    }
}
