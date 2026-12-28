use serde_json::Value;

use crate::fs::variable::Variable;
use super::request::{
    as_variables, secret_variable,
    Field, Level, Param, Payload, address, body, content_type, credentials, note, request_headers, settings,
};
use crate::fs::request::{KeyValue, RequestFileContent};
use crate::import::postman::{Environment, Note, Skipped, plural};

pub fn kind(item: &Value) -> &str {
    item.pointer("/info/type")
        .or_else(|| item.get("type"))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub fn name(item: &Value) -> Option<String> {
    item.pointer("/info/name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

pub fn request(
    item: &Value,
    fallback: &str,
    parent: &str,
    inherited: &[KeyValue],
    notes: &mut Vec<Note>,
) -> Option<RequestFileContent> {
    let name = name(item).unwrap_or_else(|| fallback.to_string());
    let at = format!("{parent} / {name}");
    let kind = kind(item);
    let section = match kind {
        "http" | "graphql" => item.get(kind).cloned().unwrap_or(Value::Null),
        "grpc" => {
            note(notes, &at, "a gRPC request", Skipped::Request("gRPC".into()));
            return None;
        }
        "websocket" => {
            note(notes, &at, "a WebSocket request", Skipped::Request("WebSocket".into()));
            return None;
        }
        _ => return None,
    };
    let params = params(section.get("params"));
    let (url, query) = address(&text(section.get("url")), &params);
    let auth = auth(section.get("auth"), &at, notes).unwrap_or(crate::auth::Credentials::None);
    let payload = match kind {
        "graphql" => Payload::GraphQl {
            query: raw_text(section.pointer("/body/query")),
            variables: raw_text(section.pointer("/body/variables")),
        },
        _ => payload(section.get("body")),
    };
    let headers = request_headers(key_values(section.get("headers")), inherited, content_type(&payload));
    let body = body(payload, &at, notes);
    note_runtime(item.get("runtime"), &at, notes);
    let examples = item.get("examples").and_then(Value::as_array).map_or(0, Vec::len);
    if examples > 0 {
        let what = plural(examples, "saved example response", "saved example responses");
        note(notes, &at, &what, Skipped::Examples(examples));
    }
    let method = section.get("method").and_then(Value::as_str).unwrap_or(match kind {
        "graphql" => "POST",
        _ => "GET",
    });
    Some(RequestFileContent {
        name,
        url,
        method: method.to_uppercase(),
        params: query,
        headers,
        auth,
        body,
        settings: settings(item.get("settings")),
        variables: as_variables(&key_values(item.pointer("/runtime/variables"))),
    })
}

pub fn level(item: &Value, at: &str, notes: &mut Vec<Note>) -> Level {
    let request = item.get("request").cloned().unwrap_or(Value::Null);
    for script in request.get("scripts").and_then(Value::as_array).into_iter().flatten() {
        if !text(script.get("code")).trim().is_empty() {
            note(notes, at, script_name(script), Skipped::Script);
        }
    }
    Level {
        name: name(item),
        auth: auth(request.get("auth"), at, notes),
        headers: key_values(request.get("headers")),
        variables: key_values(request.get("variables")),
    }
}

pub fn environment(value: &Value, fallback: &str, notes: &mut Vec<Note>) -> Environment {
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_string();
    let entries = value.get("variables").and_then(Value::as_array).cloned().unwrap_or_default();
    let variables = entries
        .iter()
        .map(|entry| {
            let secret = entry.get("secret").and_then(Value::as_bool).unwrap_or(false);
            if secret {
                note(notes, &format!("environment {name}"), "a secret value", Skipped::Secret);
            }
            let key = text(entry.get("name"));
            match secret {
                true => secret_variable(key, !flag(entry, "disabled")),
                false => Variable {
                    active: !flag(entry, "disabled"),
                    ..Variable::new(key, variable_value(entry.get("value")))
                },
            }
        })
        .collect();
    Environment { name, variables }
}

pub fn auth(auth: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> Option<crate::auth::Credentials> {
    match auth? {
        Value::String(mode) => Some(credentials(mode, |_| String::new(), at, notes)),
        Value::Object(fields) => {
            let mode = fields.get("type").and_then(Value::as_str).unwrap_or("none");
            Some(credentials(mode, |field| text(fields.get(field)), at, notes))
        }
        _ => None,
    }
}

fn payload(body: Option<&Value>) -> Payload {
    let Some(body) = body.filter(|body| body.is_object()) else {
        return Payload::Empty;
    };
    let kind = text(body.get("type"));
    match kind.as_str() {
        "json" | "text" | "xml" | "sparql" => Payload::Raw {
            text: raw_text(body.get("data")),
            kind,
        },
        "form-urlencoded" => Payload::Form(fields(body.get("data"))),
        "multipart-form" => Payload::Multipart(fields(body.get("data"))),
        "file" => Payload::File,
        _ => Payload::Empty,
    }
}

fn fields(list: Option<&Value>) -> Vec<Field> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| {
            let file = text(entry.get("type")) == "file";
            let value = match entry.get("value") {
                Some(Value::Array(paths)) => paths.first().map(|path| text(Some(path))).unwrap_or_default(),
                other => text(other),
            };
            Field {
                name: text(entry.get("name")),
                value,
                active: !flag(entry, "disabled"),
                file,
            }
        })
        .collect()
}

fn params(list: Option<&Value>) -> Vec<Param> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| Param {
            name: text(entry.get("name")),
            value: text(entry.get("value")),
            active: !flag(entry, "disabled"),
            path: text(entry.get("type")) == "path",
        })
        .collect()
}

pub fn key_values(list: Option<&Value>) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| KeyValue {
            key: text(entry.get("name")),
            value: variable_value(entry.get("value")),
            active: !flag(entry, "disabled"),
        })
        .collect()
}

fn variable_value(value: Option<&Value>) -> String {
    match value {
        Some(typed @ Value::Object(_)) => text(typed.get("data")),
        other => text(other),
    }
}

fn note_runtime(runtime: Option<&Value>, at: &str, notes: &mut Vec<Note>) {
    let Some(runtime) = runtime else {
        return;
    };
    for script in runtime.get("scripts").and_then(Value::as_array).into_iter().flatten() {
        if !text(script.get("code")).trim().is_empty() {
            note(notes, at, script_name(script), Skipped::Script);
        }
    }
    let listed = |key: &str| runtime.get(key).and_then(Value::as_array).is_some_and(|list| !list.is_empty());
    if listed("assertions") {
        note(notes, at, "assertions", Skipped::Assertions);
    }
    if listed("actions") {
        note(notes, at, "variables set from the response", Skipped::Variables);
    }
}

fn script_name(script: &Value) -> &'static str {
    match script.get("type").and_then(Value::as_str) {
        Some("before-request") => "a pre-request script",
        Some("after-response") => "a post-response script",
        Some("tests") => "a test script",
        _ => "a script",
    }
}

fn flag(entry: &Value, name: &str) -> bool {
    entry.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn raw_text(value: Option<&Value>) -> String {
    match value {
        Some(structured @ (Value::Object(_) | Value::Array(_))) => {
            serde_json::to_string_pretty(structured).unwrap_or_default()
        }
        other => text(other),
    }
}

pub fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(_) | Value::Number(_)) => value.map(Value::to_string).unwrap_or_default(),
        _ => String::new(),
    }
}
