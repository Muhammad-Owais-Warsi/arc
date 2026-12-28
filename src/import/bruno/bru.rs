use super::lang::{Bru, Pair};
use super::request::{
    as_variables, secret_variable,
    Field, Level, Param, Payload, address, body, content_type, credentials, file_value, note, request_headers,
    without_content_type,
};
use crate::fs::request::{KeyValue, RequestFileContent, RequestSettings};
use crate::import::postman::{Environment, Note, Skipped};

const METHODS: [&str; 9] = ["get", "post", "put", "delete", "patch", "options", "head", "connect", "trace"];
const SCRIPTS: [(&str, &str); 3] = [
    ("script:pre-request", "a pre-request script"),
    ("script:post-response", "a post-response script"),
    ("tests", "a test script"),
];

pub fn request(
    text: &str,
    fallback: &str,
    parent: &str,
    inherited: &[KeyValue],
    notes: &mut Vec<Note>,
) -> Option<RequestFileContent> {
    let bru = Bru::parse(text);
    let name = bru.value("meta", "name").filter(|name| !name.is_empty()).unwrap_or(fallback).to_string();
    let at = format!("{parent} / {name}");
    let kind = bru.value("meta", "type").unwrap_or("http");
    if kind == "grpc" || bru.block("grpc").is_some() {
        note(notes, &at, "a gRPC request", Skipped::Request("gRPC".into()));
        return None;
    }
    if kind == "ws" || bru.block("ws").is_some() {
        note(notes, &at, "a WebSocket request", Skipped::Request("WebSocket".into()));
        return None;
    }
    let (method, block) = METHODS
        .iter()
        .find(|method| bru.block(method).is_some())
        .map(|method| (method.to_uppercase(), *method))
        .unwrap_or_else(|| (bru.value("http", "method").unwrap_or("GET").to_uppercase(), "http"));
    let listed: Vec<Param> = [("params:query", false), ("query", false), ("params:path", true)]
        .into_iter()
        .flat_map(|(block, path)| params(bru.pairs(block), path))
        .collect();
    let (url, query) = address(bru.value(block, "url").unwrap_or_default(), &listed);
    let auth_mode = bru.value(block, "auth").unwrap_or("none");
    let auth_block = format!("auth:{auth_mode}");
    let auth = credentials(auth_mode, |field| bru.value(&auth_block, field).unwrap_or_default().to_string(), &at, notes);
    let payload = payload(&bru, bru.value(block, "body").unwrap_or("none"));
    let headers = request_headers(key_values(bru.pairs("headers")), inherited, content_type(&payload));
    let body = body(payload, &at, notes);
    note_extras(&bru, &at, notes);
    let examples = bru.count("example");
    if examples > 0 {
        let what = crate::import::postman::plural(examples, "saved example response", "saved example responses");
        note(notes, &at, &what, Skipped::Examples(examples));
    }
    Some(RequestFileContent {
        name,
        url,
        method,
        params: query,
        headers,
        auth,
        body,
        settings: settings(&bru),
        variables: as_variables(&key_values(bru.pairs("vars:pre-request"))),
    })
}

pub fn level(text: &str, at: &str, notes: &mut Vec<Note>) -> Level {
    let bru = Bru::parse(text);
    let auth = bru.value("auth", "mode").map(|mode| {
        let auth_block = format!("auth:{mode}");
        credentials(mode, |field| bru.value(&auth_block, field).unwrap_or_default().to_string(), at, notes)
    });
    for (block, what) in SCRIPTS {
        if bru.text(block).is_some_and(|script| !script.trim().is_empty()) {
            note(notes, at, what, Skipped::Script);
        }
    }
    Level {
        name: bru.value("meta", "name").filter(|name| !name.is_empty()).map(str::to_string),
        auth,
        headers: key_values(bru.pairs("headers")),
        variables: key_values(bru.pairs("vars:pre-request")),
    }
}

pub fn environment(text: &str, name: &str, notes: &mut Vec<Note>) -> Environment {
    let bru = Bru::parse(text);
    let mut variables = as_variables(&key_values(bru.pairs("vars")));
    let secrets = bru.list("vars:secret");
    for secret in secrets {
        let (active, key) = match secret.strip_prefix('~') {
            Some(key) => (false, key),
            None => (true, secret.as_str()),
        };
        variables.push(secret_variable(key.to_string(), active));
    }
    for _ in secrets {
        note(notes, &format!("environment {name}"), "a secret value", Skipped::Secret);
    }
    Environment {
        name: name.to_string(),
        variables,
    }
}

fn payload(bru: &Bru, mode: &str) -> Payload {
    let text = |block: &str| bru.text(block).unwrap_or_default().to_string();
    match mode {
        "json" | "text" | "xml" | "sparql" => Payload::Raw {
            kind: mode.to_string(),
            text: text(&format!("body:{mode}")),
        },
        "formUrlEncoded" => Payload::Form(fields(bru.pairs("body:form-urlencoded"))),
        "multipartForm" => Payload::Multipart(fields(bru.pairs("body:multipart-form"))),
        "graphql" => Payload::GraphQl {
            query: text("body:graphql"),
            variables: text("body:graphql:vars"),
        },
        "file" => Payload::File,
        _ => Payload::Empty,
    }
}

fn fields(pairs: &[Pair]) -> Vec<Field> {
    pairs
        .iter()
        .map(|pair| {
            let file = file_value(&pair.value);
            Field {
                name: pair.key.clone(),
                file: file.is_some(),
                value: file.unwrap_or_else(|| without_content_type(&pair.value).to_string()),
                active: pair.active,
            }
        })
        .collect()
}

fn params(pairs: &[Pair], path: bool) -> Vec<Param> {
    pairs
        .iter()
        .map(|pair| Param {
            name: pair.key.clone(),
            value: pair.value.clone(),
            active: pair.active,
            path,
        })
        .collect()
}

fn key_values(pairs: &[Pair]) -> Vec<KeyValue> {
    pairs
        .iter()
        .map(|pair| KeyValue {
            key: pair.key.clone(),
            value: pair.value.clone(),
            active: pair.active,
        })
        .collect()
}

fn settings(bru: &Bru) -> RequestSettings {
    let mut settings = RequestSettings::default();
    if let Some(follow) = bru.value("settings", "followRedirects") {
        settings.follow_redirects = follow != "false";
    }
    if let Some(limit) = bru.value("settings", "maxRedirects").and_then(|limit| limit.parse::<u32>().ok()) {
        settings.max_redirects = limit;
    }
    if let Some(timeout) = bru.value("settings", "timeout").and_then(|timeout| timeout.parse::<u64>().ok()) {
        settings.timeout_ms = timeout;
    }
    settings
}

fn note_extras(bru: &Bru, at: &str, notes: &mut Vec<Note>) {
    for (block, what) in SCRIPTS {
        if bru.text(block).is_some_and(|script| !script.trim().is_empty()) {
            note(notes, at, what, Skipped::Script);
        }
    }
    if !bru.pairs("assert").is_empty() {
        note(notes, at, "assertions", Skipped::Assertions);
    }
    if !bru.pairs("vars:post-response").is_empty() {
        note(notes, at, "variables set from the response", Skipped::Variables);
    }
}
