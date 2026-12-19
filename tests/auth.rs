#[path = "../src/auth/credentials.rs"]
mod credentials;

use credentials::{Credentials, Parts, Placement, Scheme};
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
    assert_eq!(bearer.header(), Some(("Authorization".to_string(), "Bearer abc".to_string())));
    let basic = Credentials::Basic {
        username: "user".into(),
        password: "pass".into(),
    };
    assert_eq!(basic.header(), Some(("Authorization".to_string(), "Basic dXNlcjpwYXNz".to_string())));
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
    assert_eq!(filled.header(), Some(("Authorization".to_string(), "Bearer real".to_string())));
}

#[test]
fn every_kind_has_a_label_and_round_trips() {
    for scheme in Scheme::ALL {
        assert!(!scheme.label().is_empty());
        let made = scheme.with(Parts::default());
        assert_eq!(made.scheme(), scheme);
    }
}

fn api_key(key: &str, value: &str, placement: Placement) -> Credentials {
    Credentials::ApiKey {
        key: key.into(),
        value: value.into(),
        placement,
    }
}

#[test]
fn an_api_key_goes_where_it_is_placed() {
    let header = api_key("X-API-Key", "k1", Placement::Header);
    assert_eq!(header.header(), Some(("X-API-Key".to_string(), "k1".to_string())));
    assert_eq!(header.query(), None);
    let query = api_key("api_key", "k1", Placement::Query);
    assert_eq!(query.header(), None);
    assert_eq!(query.query(), Some(("api_key".to_string(), "k1".to_string())));
}

#[test]
fn an_api_key_without_a_name_sends_nothing() {
    assert_eq!(api_key(" ", "k1", Placement::Header).header(), None);
    assert_eq!(api_key("", "k1", Placement::Query).query(), None);
}

#[test]
fn an_api_key_is_saved_and_read_back() {
    let key = api_key("api_key", "{{key}}", Placement::Query);
    let saved = serde_json::to_value(&key).unwrap();
    assert_eq!(
        saved,
        json!({"type": "api_key", "key": "api_key", "value": "{{key}}", "placement": "query"})
    );
    assert_eq!(read(saved), key);
    let filled = key.resolved(|text| text.replace("{{key}}", "real"));
    assert_eq!(filled.query(), Some(("api_key".to_string(), "real".to_string())));
    assert_eq!(filled.secret(), "real");
}

#[test]
fn an_api_key_without_a_placement_goes_in_a_header() {
    let saved = json!({"type": "api_key", "key": "X-API-Key", "value": "k1"});
    assert_eq!(read(saved), api_key("X-API-Key", "k1", Placement::Header));
}
