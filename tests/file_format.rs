#[path = "../src/fs/format.rs"]
mod format;

use format::{CURRENT, UPGRADES, Upgrade, guard, is_newer, stamp, upgrade, version_of};
use serde_json::{Value, json};

#[test]
fn files_without_a_version_are_version_one() {
    assert_eq!(version_of(&json!({"name": "Get users"})), 1);
    assert_eq!(version_of(&json!({"version": "two"})), 1);
    assert_eq!(version_of(&json!({"version": 0})), 1);
    assert_eq!(version_of(&json!({"version": 3})), 3);
}

#[test]
fn only_later_formats_count_as_newer() {
    assert!(!is_newer(&json!({})));
    assert!(!is_newer(&json!({"version": CURRENT})));
    assert!(is_newer(&json!({"version": CURRENT + 1})));
}

#[test]
fn saving_puts_the_current_version_first_once() {
    let stamped = stamp(json!({"name": "Get users", "version": 7, "url": "/users"}));
    let keys: Vec<&String> = stamped.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["version", "name", "url"]);
    assert_eq!(stamped["version"], json!(CURRENT));
    assert_eq!(stamp(json!([1, 2])), json!([1, 2]));
}

#[test]
fn every_format_after_the_first_has_an_upgrade() {
    assert_eq!(UPGRADES.len() as u64, CURRENT - 1);
}

#[test]
fn upgrades_run_from_the_files_version_onwards() {
    fn rename_url(value: &mut Value) {
        let url = value["address"].take();
        value["url"] = url;
        value["version"] = json!(2);
    }
    fn add_scripts(value: &mut Value) {
        value["scripts"] = json!([]);
        value["version"] = json!(3);
    }
    let steps: &[Upgrade] = &[rename_url, add_scripts];
    let old = upgrade(json!({"address": "/users"}), steps);
    assert_eq!(old, json!({"address": null, "url": "/users", "scripts": [], "version": 3}));
    let middle = upgrade(json!({"version": 2, "url": "/a"}), steps);
    assert_eq!(middle, json!({"version": 3, "url": "/a", "scripts": []}));
    let newest = upgrade(json!({"version": 3}), steps);
    assert_eq!(newest, json!({"version": 3}));
}

#[test]
fn newer_files_on_disk_are_not_saved_over() {
    let folder = std::env::temp_dir().join(format!("arc-format-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let newer = folder.join("newer.json");
    let current = folder.join("current.json");
    std::fs::write(&newer, format!("{{\"version\": {}}}", CURRENT + 1)).unwrap();
    std::fs::write(&current, "{\"name\": \"x\"}").unwrap();
    let refused = guard(&newer, "request").unwrap_err().to_string();
    assert!(refused.contains("newer version of Arc"));
    assert!(guard(&current, "request").is_ok());
    assert!(guard(&folder.join("missing.json"), "request").is_ok());
    std::fs::remove_dir_all(&folder).unwrap();
}
