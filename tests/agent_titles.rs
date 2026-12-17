#[path = "."]
mod fs {
    #[allow(dead_code)]
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
}
#[path = "../src/agent/titles.rs"]
mod titles;

use std::path::PathBuf;

use titles::Titles;

fn titles_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("arc-titles-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("agent").join("titles.json")
}

#[test]
fn a_given_title_survives_a_restart() {
    let path = titles_file("restart");
    let mut titles = Titles::load(path.clone());
    titles.give("one", "Login “flow”").unwrap();
    titles.give("two", "Orders").unwrap();
    titles.give("one", "Sign in").unwrap();

    let titles = Titles::load(path);
    assert_eq!(titles.of("one"), Some("Sign in"));
    assert_eq!(titles.of("two"), Some("Orders"));
    assert_eq!(titles.of("three"), None);
}

#[test]
fn a_deleted_thread_leaves_no_title_behind() {
    let path = titles_file("deleted");
    let mut titles = Titles::load(path.clone());
    titles.give("one", "Orders").unwrap();
    titles.forget("one").unwrap();
    titles.forget("never there").unwrap();
    assert_eq!(Titles::load(path).of("one"), None);
}

#[test]
fn a_damaged_file_is_set_aside_and_titles_still_work() {
    let path = titles_file("damaged");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json").unwrap();
    let mut titles = Titles::load(path.clone());
    assert_eq!(titles.of("one"), None);
    titles.give("one", "Orders").unwrap();
    assert_eq!(Titles::load(path.clone()).of("one"), Some("Orders"));
    let kept = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
    assert_eq!(kept, 2);
}
