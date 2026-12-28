use serde_json::Value;

use super::open::text;
use crate::fs::variable::Variable;
use super::request::{
    as_variables, secret_variable,
    Field, Level, Param, Payload, address, body, content_type, credentials, note, request_headers, settings,
};
use crate::auth::Credentials;
use crate::fs::request::{KeyValue, RequestFileContent};
use crate::import::postman::{Environment, Note, Skipped, plural};

pub fn is_export(value: &Value) -> bool {
    value.get("info").is_none()
        && value.get("version").is_some()
        && value.get("items").is_some_and(Value::is_array)
}

pub fn is_environment(value: &Value) -> bool {
    value.pointer("/info/type").and_then(Value::as_str) == Some("bruno-environment")
}

pub fn kind(item: &Value) -> &str {
    match item.get("type").and_then(Value::as_str).unwrap_or_default() {
        "http" | "http-request" => "http",
        "graphql" | "graphql-request" => "graphql",
        "grpc" | "grpc-request" => "grpc",
        "ws" | "ws-request" | "websocket" | "websocket-request" => "websocket",
        other => other,
    }
}

pub fn request(item: &Value, parent: &str, inherited: &[KeyValue], notes: &mut Vec<Note>) -> Option<RequestFileContent> {
    let name = text(item.get("name"));
    let name = if name.is_empty() { "Untitled".to_string() } else { name };
    let at = format!("{parent} / {name}");
    match kind(item) {
        "http" | "graphql" => {}
        "grpc" => {
            note(notes, &at, "a gRPC request", Skipped::Request("gRPC".into()));
            return None;
        }
        "websocket" => {
            note(notes, &at, "a WebSocket request", Skipped::Request("WebSocket".into()));
            return None;
        }
        _ => return None,
    }
    let request = item.get("request").cloned().unwrap_or(Value::Null);
    let (url, query) = address(&text(request.get("url")), &params(request.get("params")));
    let auth = auth(request.get("auth"), &at, notes).unwrap_or(Credentials::None);
    let payload = payload(request.get("body"));
    let headers = request_headers(key_values(request.get("headers")), inherited, content_type(&payload));
    let body = body(payload, &at, notes);
    note_extras(&request, &at, notes);
    let examples = item.get("examples").and_then(Value::as_array).map_or(0, Vec::len);
    if examples > 0 {
        let what = plural(examples, "saved example response", "saved example responses");
        note(notes, &at, &what, Skipped::Examples(examples));
    }
    let method = text(request.get("method"));
    Some(RequestFileContent {
        name,
        url,
        method: if method.is_empty() { "GET".into() } else { method.to_uppercase() },
        params: query,
        headers,
        auth,
        body,
        settings: settings(item.get("settings")),
        variables: as_variables(&key_values(item.pointer("/request/vars/req"))),
    })
}

pub fn level(item: &Value, at: &str, notes: &mut Vec<Note>) -> Level {
    let request = item.pointer("/root/request").cloned().unwrap_or(Value::Null);
    for (key, what) in [("req", "a pre-request script"), ("res", "a post-response script")] {
        if !text(request.pointer(&format!("/script/{key}"))).trim().is_empty() {
            note(notes, at, what, Skipped::Script);
        }
    }
    if !text(request.get("tests")).trim().is_empty() {
        note(notes, at, "a test script", Skipped::Script);
    }
    Level {
        name: None,
        auth: auth(request.get("auth"), at, notes),
        headers: key_values(request.get("headers")),
        variables: key_values(request.pointer("/vars/req")),
    }
}

pub fn environment(value: &Value, notes: &mut Vec<Note>) -> Environment {
    let name = text(value.get("name"));
    let name = if name.is_empty() { "Bruno Environment".to_string() } else { name };
    let variables = value
        .get("variables")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| {
            let secret = entry.get("secret").and_then(Value::as_bool).unwrap_or(false);
            if secret {
                note(notes, &format!("environment {name}"), "a secret value", Skipped::Secret);
            }
            let key = text(entry.get("name"));
            match secret {
                true => secret_variable(key, enabled(entry)),
                false => Variable {
                    active: enabled(entry),
                    ..Variable::new(key, text(entry.get("value")))
                },
            }
        })
        .collect();
    Environment { name, variables }
}

fn auth(auth: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> Option<Credentials> {
    let auth = auth.filter(|auth| auth.is_object())?;
    let mode = auth.get("mode").and_then(Value::as_str).unwrap_or("none");
    let fields = auth.get(mode).cloned().unwrap_or(Value::Null);
    Some(credentials(mode, |field| text(fields.get(field)), at, notes))
}

fn payload(body: Option<&Value>) -> Payload {
    let Some(body) = body.filter(|body| body.is_object()) else {
        return Payload::Empty;
    };
    let mode = text(body.get("mode"));
    match mode.as_str() {
        "json" | "text" | "xml" | "sparql" => Payload::Raw {
            text: text(body.get(mode.as_str())),
            kind: mode,
        },
        "formUrlEncoded" => Payload::Form(fields(body.get("formUrlEncoded"))),
        "multipartForm" => Payload::Multipart(fields(body.get("multipartForm"))),
        "graphql" => Payload::GraphQl {
            query: text(body.pointer("/graphql/query")),
            variables: text(body.pointer("/graphql/variables")),
        },
        "file" => Payload::File,
        _ => Payload::Empty,
    }
}

fn fields(list: Option<&Value>) -> Vec<Field> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| {
            let value = match entry.get("value") {
                Some(Value::Array(paths)) => paths.first().map(|path| text(Some(path))).unwrap_or_default(),
                other => text(other),
            };
            Field {
                name: text(entry.get("name")),
                value,
                active: enabled(entry),
                file: text(entry.get("type")) == "file",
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
            active: enabled(entry),
            path: text(entry.get("type")) == "path",
        })
        .collect()
}

fn key_values(list: Option<&Value>) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| KeyValue {
            key: text(entry.get("name")),
            value: text(entry.get("value")),
            active: enabled(entry),
        })
        .collect()
}

fn note_extras(request: &Value, at: &str, notes: &mut Vec<Note>) {
    for (key, what) in [("req", "a pre-request script"), ("res", "a post-response script")] {
        if !text(request.pointer(&format!("/script/{key}"))).trim().is_empty() {
            note(notes, at, what, Skipped::Script);
        }
    }
    if !text(request.get("tests")).trim().is_empty() {
        note(notes, at, "a test script", Skipped::Script);
    }
    let listed = |pointer: &str| request.pointer(pointer).and_then(Value::as_array).is_some_and(|list| !list.is_empty());
    if listed("/assertions") {
        note(notes, at, "assertions", Skipped::Assertions);
    }
    if listed("/vars/res") {
        note(notes, at, "variables set from the response", Skipped::Variables);
    }
}

fn enabled(entry: &Value) -> bool {
    entry.get("enabled").and_then(Value::as_bool).unwrap_or(true)
}
