#[path = "../src/body/graphql.rs"]
#[allow(dead_code)]
mod graphql;

mod http {
    pub mod request {
        pub const GRAPHQL_BODY_TYPE: &str = "GraphQL";
    }
}

use graphql::{join, split};
use serde_json::{Value, json};

#[test]
fn a_query_and_its_variables_become_one_payload() {
    let payload: Value = serde_json::from_str(&join("{ user(id: $id) { name } }", r#"{"id": 7}"#)).unwrap();
    assert_eq!(payload, json!({"query": "{ user(id: $id) { name } }", "variables": {"id": 7}}));
}

#[test]
fn empty_variables_are_an_empty_object() {
    let payload: Value = serde_json::from_str(&join("{ me { id } }", "  ")).unwrap();
    assert_eq!(payload["variables"], json!({}));
}

#[test]
fn half_typed_variables_survive_a_save() {
    let saved = join("{ me { id } }", r#"{"id": "#);
    assert_eq!(split(&saved), ("{ me { id } }".to_string(), r#"{"id": "#.to_string()));
}

#[test]
fn splitting_gives_back_what_was_joined() {
    let variables = "{\n  \"first\": 5\n}";
    assert_eq!(split(&join("{ products { id } }", variables)), ("{ products { id } }".into(), variables.into()));
    assert_eq!(split(&join("{ a }", "")), ("{ a }".into(), String::new()));
}

#[test]
fn a_body_that_is_not_a_payload_stays_as_the_query() {
    assert_eq!(split("{ products { id } }"), ("{ products { id } }".into(), String::new()));
}
