#![allow(dead_code)]

#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{AUTHORIZATION, Credentials, Parts, Placement, Scheme};
}

#[path = "."]
mod env {
    #[path = "../src/env/environment.rs"]
    pub mod environment;
    pub use environment::Environment;
}

#[path = "."]
mod fs {
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/scope.rs"]
    pub mod scope;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/format.rs"]
    pub mod format;
    #[path = "../src/fs/env.rs"]
    pub mod env;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/request.rs"]
    pub mod request;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
}

#[path = "../src/agent/preview.rs"]
mod preview;
#[path = "../src/agent/redact.rs"]
mod redact;

use fs::request::{Body, FormField, RequestFileContent};
use preview::facts;

fn lookup(name: &str) -> Option<String> {
    match name {
        "base_url" => Some("https://shop.test".into()),
        "api_token" => Some("very-secret".into()),
        _ => None,
    }
}

fn request(body_type: &str, body: &str) -> RequestFileContent {
    RequestFileContent {
        url: "{{base_url}}/books".into(),
        body: Body {
            body_type: body_type.into(),
            body: body.into(),
            form: Vec::new(),
        },
        ..Default::default()
    }
}

#[test]
fn the_body_and_the_variables_in_use_are_shown() {
    let mut content = request("JSON", r#"{"title": "{{title}}"}"#);
    content.auth = auth::Credentials::Bearer {
        token: "{{api_token}}".into(),
    };
    let found = facts(&content, "local", lookup);
    assert_eq!(found[0].label, "Body (JSON)");
    assert_eq!(found[0].text, r#"{"title": "{{title}}"}"#);
    assert_eq!(found[0].note, "1 line");
    assert_eq!(found[1].label, "Environment: local");
    assert_eq!(found[1].note, "1 not set");
    assert!(found[1].is_incomplete);
    assert_eq!(
        found[1].text,
        "api_token = ••••••\nbase_url = https://shop.test\ntitle is not set"
    );
}

#[test]
fn a_request_without_variables_has_nothing_to_open() {
    let mut content = request("JSON", "");
    content.url = "https://shop.test".into();
    let found = facts(&content, "local", lookup);
    assert_eq!(found[0].note, "not used");
    assert_eq!(found[0].text, "");
    assert!(!found[0].is_incomplete);
}

#[test]
fn an_empty_body_is_left_out_and_a_long_one_is_cut() {
    assert_eq!(facts(&request("JSON", "  "), "local", lookup).len(), 1);
    let long = facts(&request("Text", &"é".repeat(4010)), "", lookup);
    assert_eq!(long.len(), 1);
    assert!(long[0].text.ends_with("… and 10 more characters"));
}

#[test]
fn only_the_form_fields_being_sent_are_shown() {
    let field = |key: &str, value: &str, active: bool, file: bool| FormField {
        key: key.into(),
        value: value.into(),
        active,
        file,
    };
    let mut content = request("Multipart", "");
    content.body.form = vec![
        field("title", "Dune", true, false),
        field("cover", "C:/dune.png", true, true),
        field("draft", "yes", false, false),
    ];
    let found = facts(&content, "", lookup);
    assert_eq!(found[0].text, "title = Dune\ncover = file C:/dune.png");
}
