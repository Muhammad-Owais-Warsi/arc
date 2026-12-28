use crate::auth::{Credentials, Placement};
use serde_json::Value;

use crate::fs::request::{Body, FormField, KeyValue, RequestSettings};
use crate::fs::variable::Variable;
use crate::import::postman::{Note, Skipped, split_query};

const CONTENT_TYPE: &str = "Content-Type";

#[derive(Default)]
pub struct Level {
    pub name: Option<String>,
    pub auth: Option<Credentials>,
    pub headers: Vec<KeyValue>,
    pub variables: Vec<KeyValue>,
}

pub struct Param {
    pub name: String,
    pub value: String,
    pub active: bool,
    pub path: bool,
}

pub struct Field {
    pub name: String,
    pub value: String,
    pub active: bool,
    pub file: bool,
}

pub enum Payload {
    Empty,
    Raw { kind: String, text: String },
    Form(Vec<Field>),
    Multipart(Vec<Field>),
    GraphQl { query: String, variables: String },
    File,
}

pub fn address(url: &str, params: &[Param]) -> (String, Vec<KeyValue>) {
    let mut filled = url.trim().to_string();
    for param in params.iter().filter(|param| param.path && !param.value.is_empty()) {
        filled = fill_path(&filled, &param.name, &param.value);
    }
    let query: Vec<KeyValue> = params
        .iter()
        .filter(|param| !param.path)
        .map(|param| KeyValue {
            key: param.name.clone(),
            value: param.value.clone(),
            active: param.active,
        })
        .collect();
    let listed = (!query.is_empty()).then_some(query);
    split_query(&filled, listed)
}

fn fill_path(url: &str, name: &str, value: &str) -> String {
    let marker = format!(":{name}");
    let mut filled = String::with_capacity(url.len());
    let mut rest = url;
    while let Some(found) = rest.find(&marker) {
        let after = &rest[found + marker.len()..];
        let whole = after
            .chars()
            .next()
            .is_none_or(|next| matches!(next, '/' | '?' | '#' | '.' | ';'));
        filled.push_str(&rest[..found]);
        filled.push_str(if whole { value } else { &marker });
        rest = after;
    }
    filled.push_str(rest);
    filled
}

pub fn credentials(mode: &str, field: impl Fn(&str) -> String, at: &str, notes: &mut Vec<Note>) -> Credentials {
    match mode {
        "inherit" => Credentials::Inherit,
        "" | "none" => Credentials::None,
        "bearer" => Credentials::Bearer { token: field("token") },
        "basic" => Credentials::Basic {
            username: field("username"),
            password: field("password"),
        },
        "apikey" => Credentials::ApiKey {
            key: field("key"),
            value: field("value"),
            placement: match field("placement").as_str() {
                "query" | "queryparams" => Placement::Query,
                _ => Placement::Header,
            },
        },
        other => {
            let name = auth_name(other);
            notes.push(Note {
                at: at.into(),
                what: format!("{name} auth, which Arc doesn't have yet"),
                kind: Skipped::Auth(name),
            });
            Credentials::None
        }
    }
}

fn auth_name(mode: &str) -> String {
    match mode {
        "awsv4" => "AWS Signature".into(),
        "digest" => "Digest".into(),
        "ntlm" => "NTLM".into(),
        "oauth1" => "OAuth 1.0".into(),
        "oauth2" => "OAuth 2.0".into(),
        "wsse" => "WSSE".into(),
        "akamai-edgegrid" => "Akamai EdgeGrid".into(),
        other => other.to_string(),
    }
}

pub fn body(payload: Payload, at: &str, notes: &mut Vec<Note>) -> Body {
    let simple = |body_type: &str, body: String| Body {
        body_type: body_type.into(),
        body,
        form: Vec::new(),
    };
    match payload {
        Payload::Empty => simple("JSON", String::new()),
        Payload::Raw { kind, text } => simple(raw_type(&kind), text),
        Payload::Form(fields) => Body {
            body_type: "Form".into(),
            body: String::new(),
            form: form(fields),
        },
        Payload::Multipart(fields) => Body {
            body_type: "Multipart".into(),
            body: String::new(),
            form: form(fields),
        },
        Payload::GraphQl { query, variables } => simple("GraphQL", graphql(&query, &variables)),
        Payload::File => {
            notes.push(Note {
                at: at.into(),
                what: "a binary file body".into(),
                kind: Skipped::BinaryBody,
            });
            simple("JSON", String::new())
        }
    }
}

fn raw_type(kind: &str) -> &'static str {
    match kind {
        "json" => "JSON",
        "html" => "HTML",
        _ => "Text",
    }
}

fn form(fields: Vec<Field>) -> Vec<FormField> {
    fields
        .into_iter()
        .map(|field| FormField {
            key: field.name,
            value: field.value,
            active: field.active,
            file: field.file,
        })
        .collect()
}

fn graphql(query: &str, variables: &str) -> String {
    let variables = serde_json::from_str::<serde_json::Value>(variables)
        .ok()
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let payload = serde_json::json!({ "query": query, "variables": variables });
    serde_json::to_string_pretty(&payload).unwrap_or_default()
}

pub fn file_value(value: &str) -> Option<String> {
    let value = without_content_type(value);
    let inner = value.strip_prefix("@file(")?.strip_suffix(')')?;
    Some(inner.split('|').next().unwrap_or_default().trim().to_string())
}

pub fn without_content_type(value: &str) -> &str {
    match value.rfind("@contentType(") {
        Some(start) if value.trim_end().ends_with(')') => value[..start].trim_end(),
        _ => value,
    }
}

pub fn settings(settings: Option<&Value>) -> RequestSettings {
    let mut parsed = RequestSettings::default();
    let Some(settings) = settings else {
        return parsed;
    };
    if let Some(follow) = settings.get("followRedirects").and_then(Value::as_bool) {
        parsed.follow_redirects = follow;
    }
    if let Some(limit) = settings.get("maxRedirects").and_then(Value::as_u64) {
        parsed.max_redirects = limit.min(u64::from(u32::MAX)) as u32;
    }
    if let Some(timeout) = settings.get("timeout").and_then(Value::as_u64) {
        parsed.timeout_ms = timeout;
    }
    parsed
}

pub fn inherit_headers(inherited: &[KeyValue], headers: &mut Vec<KeyValue>) {
    let missing: Vec<KeyValue> = inherited
        .iter()
        .filter(|header| !has_active(headers, &header.key))
        .cloned()
        .collect();
    headers.splice(0..0, missing);
}

pub fn content_type(payload: &Payload) -> Option<&'static str> {
    match payload {
        Payload::Raw { kind, .. } => match kind.as_str() {
            "json" => Some("application/json"),
            "text" => Some("text/plain"),
            "xml" => Some("application/xml"),
            "sparql" => Some("application/sparql-query"),
            _ => None,
        },
        _ => None,
    }
}

pub fn request_headers(own: Vec<KeyValue>, inherited: &[KeyValue], content_type: Option<&str>) -> Vec<KeyValue> {
    let mut headers = own;
    inherit_headers(inherited, &mut headers);
    if let Some(value) = content_type.filter(|_| !has_active(&headers, CONTENT_TYPE)) {
        headers.push(KeyValue {
            key: CONTENT_TYPE.into(),
            value: value.into(),
            active: true,
        });
    }
    headers
}

fn has_active(headers: &[KeyValue], key: &str) -> bool {
    headers
        .iter()
        .any(|header| header.active && header.key.eq_ignore_ascii_case(key))
}

pub fn note(notes: &mut Vec<Note>, at: &str, what: &str, kind: Skipped) {
    notes.push(Note {
        at: at.into(),
        what: what.into(),
        kind,
    });
}

pub fn as_variables(rows: &[KeyValue]) -> Vec<Variable> {
    rows.iter()
        .map(|row| Variable {
            active: row.active,
            ..Variable::new(row.key.clone(), row.value.clone())
        })
        .collect()
}

pub fn secret_variable(key: String, active: bool) -> Variable {
    Variable {
        active,
        ..Variable::new(key, "").hidden()
    }
}
