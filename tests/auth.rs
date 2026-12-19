#[path = "../src/auth/credentials.rs"]
mod credentials;

use credentials::{Credentials, Scheme};
use serde_json::json;

fn read(saved: serde_json::Value) -> Credentials {
    serde_json::from_value(saved).unwrap()
}

#[test]
fn files_saved_by_earlier_versions_still_open() {
    let bearer = json!({"auth_type": "Bearer", "username": "", "password": "", "token": "t1"});
    assert_eq!(read(bearer), Credentials::Bearer { token: "t1".into() });
    let basic = json!({"auth_type": "Basic", "username": "u", "password": "p", "token": "old"});
    assert_eq!(
        read(basic),
        Credentials::Basic {
            username: "u".into(),
            password: "p".into()
        }
    );
    let none = json!({"auth_type": "None", "username": "", "password": "", "token": "left over"});
    assert_eq!(read(none), Credentials::None);
}

#[test]
fn only_the_chosen_kind_is_saved() {
    let saved = serde_json::to_value(Credentials::Bearer { token: "t1".into() }).unwrap();
    assert_eq!(saved, json!({"type": "bearer", "token": "t1"}));
    assert_eq!(read(saved), Credentials::Bearer { token: "t1".into() });
    assert_eq!(serde_json::to_value(Credentials::None).unwrap(), json!({"type": "none"}));
}

#[test]
fn unknown_or_missing_kinds_mean_no_auth() {
    assert_eq!(read(json!({})), Credentials::None);
    assert_eq!(read(json!({"type": "hawk", "token": "x"})), Credentials::None);
}

#[test]
fn auth_becomes_one_authorization_header() {
    let bearer = Credentials::Bearer { token: "abc".into() };
    assert_eq!(bearer.header(), Some(("Authorization", "Bearer abc".into())));
    let basic = Credentials::Basic {
        username: "user".into(),
        password: "pass".into(),
    };
    assert_eq!(basic.header(), Some(("Authorization", "Basic dXNlcjpwYXNz".into())));
}

#[test]
fn empty_auth_sends_nothing() {
    assert_eq!(Credentials::None.header(), None);
    assert_eq!(Credentials::Bearer { token: String::new() }.header(), None);
    let empty = Credentials::Basic {
        username: String::new(),
        password: String::new(),
    };
    assert_eq!(empty.header(), None);
}

#[test]
fn variables_are_filled_before_the_header_is_made() {
    let bearer = Credentials::Bearer { token: "{{token}}".into() };
    let filled = bearer.resolved(|text| text.replace("{{token}}", "real"));
    assert_eq!(filled.header(), Some(("Authorization", "Bearer real".into())));
}

#[test]
fn every_kind_has_a_label_and_round_trips() {
    for scheme in Scheme::ALL {
        assert!(!scheme.label().is_empty());
        let made = scheme.with("u".into(), "p".into(), "t".into());
        assert_eq!(made.scheme(), scheme);
    }
}
