use serde_json::{Map, Value, json};

use super::postman::{Collection, Node, Note, Skipped};
use crate::auth::{Credentials, Placement};
use crate::fs::request::{Body, FormField, KeyValue, RequestFileContent, RequestSettings};

const METHODS: [&str; 8] = ["get", "post", "put", "patch", "delete", "head", "options", "trace"];
const DEEPEST_SAMPLE: usize = 8;
const BASE_URL: &str = "baseUrl";

pub fn is_openapi(value: &Value) -> bool {
    value.get("openapi").is_some_and(Value::is_string) || value.get("swagger").is_some_and(Value::is_string)
}

pub fn parse(spec: &Value) -> Result<Collection, String> {
    if spec.get("swagger").is_some_and(|v| !v.as_str().unwrap_or_default().starts_with('2')) {
        return Err("Arc reads Swagger 2.0 and OpenAPI 3. This file uses an older Swagger version.".into());
    }
    let paths = spec
        .get("paths")
        .and_then(Value::as_object)
        .ok_or("This OpenAPI file has no paths to import.")?;
    let name = text(spec.pointer("/info/title")).unwrap_or_else(|| "OpenAPI".into());
    let mut reader = Reader {
        spec,
        notes: Vec::new(),
        variables: vec![variable(BASE_URL, &base_url(spec))],
    };
    let auth = reader.auth(spec.get("security"), &name).unwrap_or(Credentials::None);
    let mut folders: Vec<(String, Vec<Node>)> = Vec::new();
    let mut loose = Vec::new();
    for (path, item) in paths {
        let item = reader.resolve(item);
        for method in METHODS {
            let Some(operation) = item.get(method) else {
                continue;
            };
            let request = reader.request(path, method, item, operation);
            match operation.pointer("/tags/0").and_then(Value::as_str) {
                Some(tag) => match folders.iter_mut().find(|(name, _)| name == tag) {
                    Some((_, children)) => children.push(Node::Request(request)),
                    None => folders.push((tag.to_string(), vec![Node::Request(request)])),
                },
                None => loose.push(Node::Request(request)),
            }
        }
    }
    let mut children: Vec<Node> = folders
        .into_iter()
        .map(|(name, children)| Node::Folder {
            name,
            auth: Credentials::Inherit,
            variables: Vec::new(),
            children,
        })
        .collect();
    children.extend(loose);
    Ok(Collection {
        name,
        auth,
        variables: reader
            .variables
            .into_iter()
            .map(|row| crate::fs::variable::Variable::new(row.key, row.value))
            .collect(),
        environments: Vec::new(),
        children,
        notes: reader.notes,
    })
}

struct Reader<'a> {
    spec: &'a Value,
    notes: Vec<Note>,
    variables: Vec<KeyValue>,
}

impl<'a> Reader<'a> {
    fn resolve(&self, value: &'a Value) -> &'a Value {
        let mut value = value;
        for _ in 0..DEEPEST_SAMPLE {
            let Some(target) = value.get("$ref").and_then(Value::as_str) else {
                break;
            };
            match target.strip_prefix('#').and_then(|pointer| self.spec.pointer(pointer)) {
                Some(found) => value = found,
                None => break,
            }
        }
        value
    }

    fn request(&mut self, path: &str, method: &str, item: &'a Value, operation: &'a Value) -> RequestFileContent {
        let name = text(operation.get("summary"))
            .or_else(|| text(operation.get("operationId")))
            .unwrap_or_else(|| format!("{} {path}", method.to_uppercase()));
        let at = format!("{} {path}", method.to_uppercase());
        let parameters = self.parameters(item, operation);
        let mut url = format!("{{{{{BASE_URL}}}}}{path}");
        let mut params = Vec::new();
        let mut headers = Vec::new();
        for parameter in &parameters {
            let key = text(parameter.get("name")).unwrap_or_default();
            let value = self.parameter_value(parameter);
            let row = KeyValue {
                active: parameter.get("required").and_then(Value::as_bool).unwrap_or(false),
                key: key.clone(),
                value: value.clone(),
            };
            match text(parameter.get("in")).as_deref() {
                Some("path") => {
                    let filled = if value.is_empty() { format!("{{{{{key}}}}}") } else { value };
                    url = url.replace(&format!("{{{key}}}"), &filled);
                }
                Some("query") => params.push(row),
                Some("header") if !is_reserved_header(&key) => headers.push(row),
                _ => {}
            }
        }
        let (body, content_type) = self.body(operation, &parameters, &at);
        if let Some(content_type) = content_type {
            headers.push(KeyValue {
                key: "Content-Type".into(),
                value: content_type,
                active: true,
            });
        }
        let auth = match operation.get("security") {
            Some(security) => self.auth(Some(security), &at).unwrap_or(Credentials::None),
            None => Credentials::Inherit,
        };
        RequestFileContent {
            name,
            url,
            method: method.to_uppercase(),
            params,
            headers,
            auth,
            body,
            settings: RequestSettings::default(),
            variables: Vec::new(),
        }
    }

    fn parameters(&self, item: &'a Value, operation: &'a Value) -> Vec<&'a Value> {
        let mut parameters: Vec<&Value> = Vec::new();
        let listed = [item.get("parameters"), operation.get("parameters")];
        for parameter in listed.into_iter().flatten().filter_map(Value::as_array).flatten() {
            let parameter = self.resolve(parameter);
            let same = |kept: &&Value| kept.get("name") == parameter.get("name") && kept.get("in") == parameter.get("in");
            match parameters.iter().position(|kept| same(kept)) {
                Some(index) => parameters[index] = parameter,
                None => parameters.push(parameter),
            }
        }
        parameters
    }

    fn parameter_value(&self, parameter: &Value) -> String {
        let example = parameter
            .get("example")
            .or_else(|| parameter.pointer("/examples").and_then(|all| self.first_example(all)))
            .or_else(|| parameter.get("default"))
            .or_else(|| parameter.pointer("/schema/example"))
            .or_else(|| parameter.pointer("/schema/default"))
            .or_else(|| parameter.pointer("/schema/enum/0"))
            .or_else(|| parameter.pointer("/enum/0"));
        example.map(plain).unwrap_or_default()
    }

    fn first_example(&self, examples: &'a Value) -> Option<&'a Value> {
        let first = examples.as_object()?.values().next()?;
        self.resolve(first).get("value")
    }

    fn body(&mut self, operation: &'a Value, parameters: &[&'a Value], at: &str) -> (Body, Option<String>) {
        if let Some(request_body) = operation.get("requestBody") {
            let request_body = self.resolve(request_body);
            if let Some(content) = request_body.get("content").and_then(Value::as_object) {
                return self.content_body(content, at);
            }
        }
        if let Some(parameter) = parameters.iter().find(|p| text(p.get("in")).as_deref() == Some("body")) {
            let sample = self.sample(parameter.get("schema").unwrap_or(&Value::Null), 0);
            return (raw("JSON", pretty(&sample)), Some("application/json".into()));
        }
        let form: Vec<&Value> = parameters
            .iter()
            .copied()
            .filter(|p| text(p.get("in")).as_deref() == Some("formData"))
            .collect();
        if form.is_empty() {
            return (raw("JSON", String::new()), None);
        }
        let multipart = form.iter().any(|p| text(p.get("type")).as_deref() == Some("file"))
            || consumes(operation, self.spec).iter().any(|kind| kind.starts_with("multipart/"));
        let fields = form
            .iter()
            .map(|p| FormField {
                key: text(p.get("name")).unwrap_or_default(),
                value: self.parameter_value(p),
                active: true,
                file: text(p.get("type")).as_deref() == Some("file"),
            })
            .collect();
        (form_body(multipart, fields), None)
    }

    fn content_body(&mut self, content: &'a Map<String, Value>, at: &str) -> (Body, Option<String>) {
        let pick = |wanted: fn(&str) -> bool| content.iter().find(|(kind, _)| wanted(kind));
        if let Some((kind, media)) = pick(|kind| kind.contains("json")) {
            let example = self.media_example(media);
            return (raw("JSON", pretty(&example)), Some(kind.clone()));
        }
        if let Some((kind, media)) = pick(|kind| kind == "application/x-www-form-urlencoded" || kind.starts_with("multipart/")) {
            let multipart = kind.starts_with("multipart/");
            let schema = self.resolve(media.get("schema").unwrap_or(&Value::Null));
            let fields = self
                .properties(schema)
                .into_iter()
                .map(|(key, property)| {
                    let file = matches!(text(property.get("format")).as_deref(), Some("binary" | "base64"));
                    FormField {
                        value: if file { String::new() } else { plain(&self.sample(property, 1)) },
                        key,
                        active: true,
                        file,
                    }
                })
                .collect();
            return (form_body(multipart, fields), None);
        }
        if let Some((kind, media)) = pick(|kind| kind.starts_with("text/") || kind.contains("xml")) {
            let example = self.media_example(media);
            let text = example.as_str().map(str::to_string).unwrap_or_else(|| pretty(&example));
            let format = if kind == "text/html" { "HTML" } else { "Text" };
            return (raw(format, text), Some(kind.clone()));
        }
        if !content.is_empty() {
            self.notes.push(Note {
                at: at.into(),
                what: "a binary file body".into(),
                kind: Skipped::BinaryBody,
            });
        }
        (raw("JSON", String::new()), None)
    }

    fn media_example(&self, media: &'a Value) -> Value {
        media
            .get("example")
            .or_else(|| media.get("examples").and_then(|all| self.first_example(all)))
            .cloned()
            .unwrap_or_else(|| self.sample(media.get("schema").unwrap_or(&Value::Null), 0))
    }

    fn properties(&self, schema: &'a Value) -> Vec<(String, &'a Value)> {
        let mut found = Vec::new();
        for part in schema.get("allOf").and_then(Value::as_array).into_iter().flatten() {
            found.extend(self.properties(self.resolve(part)));
        }
        for (key, property) in schema.get("properties").and_then(Value::as_object).into_iter().flatten() {
            found.push((key.clone(), self.resolve(property)));
        }
        found
    }

    fn sample(&self, schema: &'a Value, depth: usize) -> Value {
        let schema = self.resolve(schema);
        if depth > DEEPEST_SAMPLE {
            return Value::Null;
        }
        if let Some(known) = schema.get("example").or_else(|| schema.get("default")).or_else(|| schema.pointer("/enum/0")) {
            return known.clone();
        }
        if let Some(choice) = schema.pointer("/oneOf/0").or_else(|| schema.pointer("/anyOf/0")) {
            return self.sample(choice, depth + 1);
        }
        let kind = match schema.get("type") {
            Some(Value::Array(kinds)) => kinds.iter().filter_map(Value::as_str).find(|k| *k != "null"),
            other => other.and_then(Value::as_str),
        };
        let has_properties = schema.get("properties").is_some() || schema.get("allOf").is_some();
        match kind {
            Some("array") => json!([self.sample(schema.get("items").unwrap_or(&Value::Null), depth + 1)]),
            Some("string") => json!(string_sample(text(schema.get("format")).as_deref())),
            Some("integer") | Some("number") => json!(0),
            Some("boolean") => json!(false),
            Some("object") | None if has_properties => Value::Object(
                self.properties(schema)
                    .into_iter()
                    .map(|(key, property)| (key, self.sample(property, depth + 1)))
                    .collect(),
            ),
            Some("object") => json!({}),
            _ => Value::Null,
        }
    }

    fn auth(&mut self, security: Option<&Value>, at: &str) -> Option<Credentials> {
        let requirements = security?.as_array()?;
        let Some(first) = requirements.first().and_then(Value::as_object) else {
            return Some(Credentials::None);
        };
        let scheme_name = first.keys().next()?;
        let schemes = self
            .spec
            .pointer("/components/securitySchemes")
            .or_else(|| self.spec.get("securityDefinitions"))?;
        let scheme = self.resolve(schemes.get(scheme_name)?);
        let kind = text(scheme.get("type")).unwrap_or_default();
        let http = text(scheme.get("scheme")).unwrap_or_default().to_lowercase();
        Some(match (kind.as_str(), http.as_str()) {
            ("http", "bearer") => Credentials::Bearer {
                token: self.secret("bearerToken"),
            },
            ("http", "basic") | ("basic", _) => Credentials::Basic {
                username: self.secret("username"),
                password: self.secret("password"),
            },
            ("apiKey", _) if text(scheme.get("in")).as_deref() == Some("cookie") => {
                self.skip(at, "API key in a cookie");
                Credentials::None
            }
            ("apiKey", _) => Credentials::ApiKey {
                key: text(scheme.get("name")).unwrap_or_default(),
                value: self.secret("apiKey"),
                placement: if text(scheme.get("in")).as_deref() == Some("query") {
                    Placement::Query
                } else {
                    Placement::Header
                },
            },
            ("oauth2", _) | ("openIdConnect", _) => Credentials::Bearer {
                token: self.secret("accessToken"),
            },
            (other, _) => {
                self.skip(at, if other == "http" { &http } else { other });
                Credentials::None
            }
        })
    }

    fn secret(&mut self, name: &str) -> String {
        if !self.variables.iter().any(|kept| kept.key == name) {
            self.variables.push(variable(name, ""));
        }
        format!("{{{{{name}}}}}")
    }

    fn skip(&mut self, at: &str, scheme: &str) {
        let name = match scheme {
            "digest" => "Digest".to_string(),
            "mutualTLS" => "Mutual TLS".to_string(),
            other => other.to_string(),
        };
        self.notes.push(Note {
            at: at.into(),
            what: format!("{name} auth, which Arc doesn't have yet"),
            kind: Skipped::Auth(name),
        });
    }
}

fn base_url(spec: &Value) -> String {
    if let Some(server) = spec.pointer("/servers/0") {
        let mut url = text(server.get("url")).unwrap_or_default();
        for (name, choice) in server.get("variables").and_then(Value::as_object).into_iter().flatten() {
            let value = text(choice.get("default")).unwrap_or_default();
            url = url.replace(&format!("{{{name}}}"), &value);
        }
        return url.trim_end_matches('/').to_string();
    }
    let Some(host) = text(spec.get("host")) else {
        return text(spec.get("basePath")).unwrap_or_default().trim_end_matches('/').to_string();
    };
    let scheme = text(spec.pointer("/schemes/0")).unwrap_or_else(|| "https".into());
    let base = text(spec.get("basePath")).unwrap_or_default();
    format!("{scheme}://{host}{base}").trim_end_matches('/').to_string()
}

fn consumes(operation: &Value, spec: &Value) -> Vec<String> {
    operation
        .get("consumes")
        .or_else(|| spec.get("consumes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|kind| text(Some(kind)))
        .collect()
}

fn is_reserved_header(name: &str) -> bool {
    ["accept", "content-type", "authorization"].contains(&name.to_lowercase().as_str())
}

fn string_sample(format: Option<&str>) -> &'static str {
    match format {
        Some("date-time") => "2025-01-01T00:00:00Z",
        Some("date") => "2025-01-01",
        Some("email") => "user@example.com",
        Some("uuid") => "00000000-0000-0000-0000-000000000000",
        Some("uri" | "url") => "https://example.com",
        _ => "string",
    }
}

fn raw(format: &str, text: String) -> Body {
    Body {
        body_type: format.into(),
        body: text,
        form: Vec::new(),
    }
}

fn form_body(multipart: bool, form: Vec<FormField>) -> Body {
    Body {
        body_type: if multipart { "Multipart" } else { "Form" }.into(),
        body: String::new(),
        form,
    }
}

fn variable(key: &str, value: &str) -> KeyValue {
    KeyValue {
        key: key.into(),
        value: value.into(),
        active: true,
    }
}

fn pretty(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Bool(_) | Value::Number(_) => Some(value?.to_string()),
        _ => None,
    }
}
