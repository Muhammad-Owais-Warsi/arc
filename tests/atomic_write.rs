#[path = "../src/fs/atomic.rs"]
mod atomic;

use std::fs;
use std::path::PathBuf;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("arc-atomic-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .expect("list scratch")
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn number(text: &str) -> Option<u32> {
    text.parse().ok()
}

#[test]
fn a_new_file_is_created() {
    let scratch = Scratch::new("create");
    let path = scratch.file("a.json");
    atomic::write(&path, "one").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one");
}

#[test]
fn an_existing_file_is_replaced_and_nothing_is_left_behind() {
    let scratch = Scratch::new("replace");
    let path = scratch.file("a.json");
    fs::write(&path, "a much longer original").unwrap();
    atomic::write(&path, "short").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "short");
    assert_eq!(scratch.names(), vec!["a.json"]);
}

#[test]
fn a_reader_holding_the_file_keeps_the_complete_old_version() {
    use std::io::Read;
    let scratch = Scratch::new("reader");
    let path = scratch.file("a.json");
    fs::write(&path, "old version").unwrap();
    let mut reader = fs::File::open(&path).unwrap();
    atomic::write(&path, "new").unwrap();
    let mut seen = String::new();
    reader.read_to_string(&mut seen).unwrap();
    assert_eq!(seen, "old version");
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
}

#[test]
fn a_failed_write_keeps_the_original_and_cleans_up() {
    let scratch = Scratch::new("failed");
    let path = scratch.file("occupied");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("inner"), "kept").unwrap();
    assert!(atomic::write(&path, "new").is_err());
    assert_eq!(fs::read_to_string(path.join("inner")).unwrap(), "kept");
    assert_eq!(scratch.names(), vec!["occupied"]);
}

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn a_read_only_file_is_refused() {
    let scratch = Scratch::new("readonly");
    let path = scratch.file("a.json");
    fs::write(&path, "locked").unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).unwrap();
    let result = atomic::write(&path, "new");
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "locked");
}

#[test]
fn a_missing_file_loads_as_nothing() {
    let scratch = Scratch::new("missing");
    let loaded = atomic::load_or_preserve(&scratch.file("a.json"), number).unwrap();
    assert!(loaded.value.is_none() && loaded.preserved.is_none());
}

#[test]
fn a_readable_file_loads_in_place() {
    let scratch = Scratch::new("readable");
    let path = scratch.file("a.json");
    fs::write(&path, "42").unwrap();
    let loaded = atomic::load_or_preserve(&path, number).unwrap();
    assert_eq!(loaded.value, Some(42));
    assert_eq!(scratch.names(), vec!["a.json"]);
}

#[test]
fn a_damaged_file_is_kept_under_another_name() {
    let scratch = Scratch::new("damaged");
    let path = scratch.file("a.json");
    fs::write(&path, "{ \"half\": ").unwrap();
    let loaded = atomic::load_or_preserve(&path, number).unwrap();
    let kept = loaded.preserved.expect("kept copy");
    assert!(loaded.value.is_none() && !path.exists());
    assert_eq!(fs::read_to_string(kept).unwrap(), "{ \"half\": ");
}

#[test]
fn an_unreadable_path_is_an_error_not_an_empty_document() {
    let scratch = Scratch::new("unreadable");
    let path = scratch.file("a.json");
    fs::create_dir(&path).unwrap();
    assert!(atomic::load_or_preserve(&path, number).is_err());
    assert!(path.exists());
}
