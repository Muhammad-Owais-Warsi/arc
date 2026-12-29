#[path = "../src/agent/approval.rs"]
mod approval;
#[path = "../src/agent/redact.rs"]
mod redact;
mod fs {
    #[path = "../../src/fs/variable.rs"]
    pub mod variable;
}

use std::collections::HashSet;

use approval::{Concern, Outgoing, concerns, host_from_variable, host_of};
use redact::{HIDDEN, Mask, mask, request_for_agent, restore};
use serde_json::json;

fn outgoing(method: &str, host: &str, known: &[&str]) -> Outgoing {
    Outgoing {
        method: method.into(),
        host: host.into(),
        known_hosts: known.iter().map(|host| host.to_string()).collect(),
    }
}

#[test]
fn reading_from_the_saved_host_needs_no_approval() {
    assert!(concerns(&outgoing("GET", "api.test", &["api.test"]), &HashSet::new()).is_empty());
}

#[test]
fn a_plain_get_to_an_unfamiliar_host_is_asked_about() {
    let found = concerns(&outgoing("GET", "evil.test", &["api.test"]), &HashSet::new());
    assert_eq!(found, vec![Concern::NewHost("evil.test".into())]);
}

#[test]
fn every_method_that_can_change_data_is_asked_about() {
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        assert_eq!(concerns(&outgoing(method, "a", &["a"]), &HashSet::new()).len(), 1, "{method}");
    }
}

#[test]
fn an_allowance_covers_only_that_method_on_that_host() {
    let allowed: HashSet<_> = concerns(&outgoing("POST", "a", &["a"]), &HashSet::new()).into_iter().collect();
    assert!(concerns(&outgoing("POST", "a", &["a"]), &allowed).is_empty());
    assert_eq!(concerns(&outgoing("DELETE", "a", &["a"]), &allowed).len(), 1);
    assert_eq!(concerns(&outgoing("POST", "b", &["b"]), &allowed).len(), 1);
}

#[test]
fn a_host_glued_onto_a_variable_is_a_different_host() {
    let with_scheme = |_: &str| Some("https://api.test/v1".to_string());
    let bare = |_: &str| Some("api.test".to_string());
    let api = Some("api.test".to_string());
    assert_eq!(host_from_variable("{{base}}/x", with_scheme), api);
    assert_eq!(host_from_variable("https://{{base}}/x", bare), api);
    assert_eq!(host_from_variable("https://evil.test/{{base}}", bare), None);
    assert_ne!(host_from_variable("https://{{base}}.evil.test/x", bare), host_of("https://api.test.evil.test/x"));
    assert_eq!(host_of("https://api.test@evil.test/"), Some("evil.test".into()));
    assert_eq!(host_of("http://localhost:3000/a"), Some("localhost:3000".into()));
}

#[test]
fn literal_secrets_are_hidden_but_variables_stay_readable() {
    let shown = request_for_agent(json!({
        "url": "https://a.test/x?api_key=abcd&page=2",
        "headers": [
            {"key": "Authorization", "value": "Bearer abc123"},
            {"key": "X-Api-Key", "value": "{{api_key}}"},
            {"key": "Accept", "value": "text/plain"}
        ],
        "params": [{"key": "access_token", "value": "zzz"}],
        "auth": {"auth_type": "Bearer", "username": "", "password": "", "token": "Bearer {{token}} extra"},
        "body": {"form": [{"key": "password", "value": "hunter2"}]}
    }));
    assert_eq!(shown["url"], format!("https://a.test/x?api_key={HIDDEN}&page=2"));
    assert_eq!(shown["headers"][0]["value"], HIDDEN);
    assert_eq!(shown["headers"][1]["value"], "{{api_key}}");
    assert_eq!(shown["headers"][2]["value"], "text/plain");
    assert_eq!(shown["params"][0]["value"], HIDDEN);
    assert_eq!(shown["auth"]["token"], HIDDEN);
    assert_eq!(shown["body"]["form"][0]["value"], HIDDEN);
}

#[test]
fn variable_values_echoed_by_a_server_turn_back_into_names() {
    let masks: Vec<Mask> = [Mask::variable("token", "s3cr+t/\"x"), Mask::basic("user", "pass")]
        .into_iter()
        .flatten()
        .collect();
    let echoed = r#"{"a":"s3cr+t/\"x","b":"s3cr%2Bt%2F%22x","c":"Basic dXNlcjpwYXNz"}"#;
    let hidden = mask(echoed, &masks);
    assert!(!hidden.contains("s3cr"), "{hidden}");
    assert!(!hidden.contains("dXNlcjpwYXNz"), "{hidden}");
    assert!(hidden.contains("{{token}}"));
}

#[test]
fn short_everyday_values_are_not_masked() {
    assert_eq!(Mask::variable("page", "1"), None);
    assert_eq!(Mask::variable("mode", "test"), None);
}

#[test]
fn hidden_values_sent_back_are_restored() {
    let mut value = HIDDEN.to_string();
    restore(&mut value, Some("real"));
    assert_eq!(value, "real");
    let mut changed = "new".to_string();
    restore(&mut changed, Some("real"));
    assert_eq!(changed, "new");
}
