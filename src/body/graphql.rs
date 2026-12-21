use serde_json::{Map, Value, json};

pub use crate::http::request::GRAPHQL_BODY_TYPE;

pub fn join(query: &str, variables: &str) -> String {
    let variables = match variables.trim() {
        "" => Value::Object(Map::new()),
        text => serde_json::from_str(text).unwrap_or_else(|_| Value::String(variables.to_string())),
    };
    serde_json::to_string_pretty(&json!({ "query": query, "variables": variables })).unwrap_or_default()
}

pub fn split(payload: &str) -> (String, String) {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(payload) else {
        return (payload.to_string(), String::new());
    };
    let query = fields
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let variables = match fields.get("variables") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(raw)) => raw.clone(),
        Some(Value::Object(map)) if map.is_empty() => String::new(),
        Some(value) => serde_json::to_string_pretty(value).unwrap_or_default(),
    };
    (query, variables)
}
