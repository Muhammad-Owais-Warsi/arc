#[path = "../src/fs/file_name.rs"]
mod file_name;

use file_name::{clean, clean_request};

#[test]
fn ordinary_names_are_trimmed_and_kept() {
    assert_eq!(clean("  my api ").unwrap(), "my api");
    assert_eq!(clean("v1.2 users").unwrap(), "v1.2 users");
    assert_eq!(clean("Älteste Aufträge").unwrap(), "Älteste Aufträge");
}

#[test]
fn a_typed_json_ending_is_not_doubled() {
    assert_eq!(clean_request("users.json").unwrap(), "users");
    assert_eq!(clean_request(" users ").unwrap(), "users");
    assert!(clean_request(".json").is_err());
}

#[test]
fn empty_names_are_refused() {
    assert!(clean("").is_err());
    assert!(clean("   ").is_err());
}

#[test]
fn names_cannot_leave_the_folder() {
    for name in ["../up", "a/b", "a\\b", "..", ".", "C:users"] {
        assert!(clean(name).is_err(), "{name}");
    }
}

#[test]
fn names_windows_refuses_are_refused() {
    for name in [
        "what?",
        "a*b",
        "a|b",
        "con",
        "NUL.txt",
        "com1",
        "ends.",
        "tab\there",
    ] {
        assert!(clean(name).is_err(), "{name}");
    }
    for name in ["console", "common", "com10", "nullable"] {
        assert!(clean(name).is_ok(), "{name}");
    }
}

#[test]
fn hidden_and_endless_names_are_refused() {
    assert!(clean(".secret").is_err());
    assert!(clean(&"a".repeat(121)).is_err());
    assert!(clean(&"a".repeat(120)).is_ok());
}
