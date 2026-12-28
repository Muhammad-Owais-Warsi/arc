use serde_json::{Map, Value};

use crate::auth::{Credentials, Placement};
use crate::fs::request::{Body, FormField, KeyValue, RequestFileContent, RequestSettings};
use crate::fs::variable::Variable;

pub enum Imported {
    Collection(Collection),
    Environment(Environment),
}

pub struct Collection {
    pub name: String,
    pub auth: Credentials,
    pub variables: Vec<Variable>,
    pub environments: Vec<Environment>,
    pub children: Vec<Node>,
    pub notes: Vec<Note>,
}

pub enum Node {
    Folder {
        name: String,
        auth: Credentials,
        variables: Vec<Variable>,
        children: Vec<Node>,
    },
    Request(RequestFileContent),
}

#[derive(Debug, PartialEq)]
pub struct Environment {
    pub name: String,
    pub variables: Vec<Variable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub at: String,
    pub what: String,
    pub kind: Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skipped {
    Script,
    Examples(usize),
    Auth(String),
    BinaryBody,
    Assertions,
    Variables,
    Secret,
    Request(String),
    Unreadable,
}

pub fn parse(text: &str) -> Result<Imported, String> {
    let value: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| NOT_POSTMAN.to_string())?;
    if value.get("info").is_some() && value.get("item").is_some() {
        return Ok(Imported::Collection(collection(&value)));
    }
    if value.get("values").is_some_and(Value::is_array) {
        return Ok(Imported::Environment(environment(&value)));
    }
    if value.get("collections").is_some() || value.get("version").is_some() {
        return Err(DATA_DUMP.into());
    }
    if value.get("requests").is_some() && value.get("order").is_some() {
        return Err(OLD_COLLECTION.into());
    }
    Err(NOT_POSTMAN.into())
}

const NOT_POSTMAN: &str = "This isn't a Postman collection, Postman environment or OpenAPI file.";
const DATA_DUMP: &str =
    "This is a Postman data dump in an old format. Export each collection as Collection v2.1 instead.";
const OLD_COLLECTION: &str =
    "This collection uses Postman's old v1 format. Export it again as Collection v2.1.";

fn collection(value: &Value) -> Collection {
    let name = text(value.pointer("/info/name")).unwrap_or_else(|| "Postman Collection".into());
    let mut notes = Vec::new();
    let auth = auth(value.get("auth"), &name, &mut notes).unwrap_or(Credentials::Inherit);
    note_scripts(value, &name, &mut notes);
    let children = items(value.get("item"), &name, &mut notes);
    Collection {
        variables: variables(value.get("variable"), "disabled"),
        environments: Vec::new(),
        name,
        auth,
        children,
        notes,
    }
}

fn environment(value: &Value) -> Environment {
    let scope = text(value.get("_postman_variable_scope"));
    let name = match scope.as_deref() {
        Some("globals") => crate::fs::variable::ALL_ENVIRONMENTS.to_string(),
        _ => text(value.get("name")).unwrap_or_else(|| "Postman Environment".into()),
    };
    Environment {
        name,
        variables: variables(value.get("values"), "enabled"),
    }
}

fn items(list: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> Vec<Node> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| node(item, at, notes))
        .collect()
}

fn node(item: &Value, parent: &str, notes: &mut Vec<Note>) -> Node {
    let name = text(item.get("name")).unwrap_or_else(|| "Untitled".into());
    let at = format!("{parent} / {name}");
    note_scripts(item, &at, notes);
    if item.get("item").is_some() {
        return Node::Folder {
            auth: auth(item.get("auth"), &at, notes).unwrap_or(Credentials::Inherit),
            variables: variables(item.get("variable"), "disabled"),
            children: items(item.get("item"), &at, notes),
            name,
        };
    }
    let examples = item.get("response").and_then(Value::as_array).map_or(0, Vec::len);
    if examples > 0 {
        notes.push(Note {
            at: at.clone(),
            what: plural(examples, "saved example response", "saved example responses"),
            kind: Skipped::Examples(examples),
        });
    }
    let mut request = request(name, item.get("request"), &at, notes);
    request.settings = settings(item.get("protocolProfileBehavior"));
    Node::Request(request)
}

fn request(name: String, request: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> RequestFileContent {
    let request = match request {
        Some(Value::String(url)) => serde_json::json!({ "url": url }),
        Some(value) => value.clone(),
        None => Value::Null,
    };
    let (url, params) = address(request.get("url"));
    RequestFileContent {
        name,
        method: text(request.get("method")).unwrap_or_else(|| "GET".into()).to_uppercase(),
        url,
        params,
        headers: pairs(request.get("header"), "disabled"),
        auth: auth(request.get("auth"), at, notes).unwrap_or(Credentials::Inherit),
        body: body(request.get("body"), at, notes),
        settings: RequestSettings::default(),
        variables: Vec::new(),
    }
}

fn settings(behaviour: Option<&Value>) -> RequestSettings {
    let mut settings = RequestSettings::default();
    let Some(behaviour) = behaviour else {
        return settings;
    };
    if let Some(follow) = behaviour.get("followRedirects").and_then(Value::as_bool) {
        settings.follow_redirects = follow;
    }
    if let Some(strict) = behaviour.get("strictSSL").and_then(Value::as_bool) {
        settings.verify_ssl = strict;
    }
    if let Some(limit) = behaviour.get("maxRedirects").and_then(Value::as_u64) {
        settings.max_redirects = limit.min(u64::from(u32::MAX)) as u32;
    }
    settings
}

fn address(url: Option<&Value>) -> (String, Vec<KeyValue>) {
    match url {
        Some(Value::String(raw)) => split_query(raw, None),
        Some(url @ Value::Object(_)) => {
            let raw = text(url.get("raw")).unwrap_or_else(|| joined(url));
            let listed = url.get("query").map(|query| pairs(Some(query), "disabled"));
            split_query(&raw, listed)
        }
        _ => (String::new(), Vec::new()),
    }
}

fn joined(url: &Value) -> String {
    let part = |key: &str, glue: &str| match url.get(key) {
        Some(Value::Array(parts)) => parts.iter().filter_map(|p| text(Some(p))).collect::<Vec<_>>().join(glue),
        other => text(other).unwrap_or_default(),
    };
    let protocol = text(url.get("protocol")).map(|p| format!("{p}://")).unwrap_or_default();
    let port = text(url.get("port")).map(|p| format!(":{p}")).unwrap_or_default();
    let path = part("path", "/");
    let path = if path.is_empty() { path } else { format!("/{path}") };
    format!("{protocol}{}{port}{path}", part("host", "."))
}

pub fn split_query(raw: &str, listed: Option<Vec<KeyValue>>) -> (String, Vec<KeyValue>) {
    let (base, query) = match raw.split_once('?') {
        Some((base, query)) => (base, Some(query.split('#').next().unwrap_or_default())),
        None => (raw.split('#').next().unwrap_or_default(), None),
    };
    let params = listed.unwrap_or_else(|| {
        query
            .unwrap_or_default()
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                KeyValue {
                    key: key.into(),
                    value: value.into(),
                    active: true,
                }
            })
            .collect()
    });
    (base.to_string(), params)
}

fn body(body: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> Body {
    let empty = Body {
        body_type: "JSON".into(),
        body: String::new(),
        form: Vec::new(),
    };
    let Some(body) = body.filter(|body| !body.is_null()) else {
        return empty;
    };
    match text(body.get("mode")).as_deref() {
        Some("raw") => Body {
            body_type: raw_type(body).into(),
            body: text(body.get("raw")).unwrap_or_default(),
            form: Vec::new(),
        },
        Some("urlencoded") => Body {
            body_type: "Form".into(),
            body: String::new(),
            form: fields(body.get("urlencoded")),
        },
        Some("formdata") => Body {
            body_type: "Multipart".into(),
            body: String::new(),
            form: fields(body.get("formdata")),
        },
        Some("graphql") => Body {
            body_type: "GraphQL".into(),
            body: graphql(body.get("graphql")),
            form: Vec::new(),
        },
        Some("file") => {
            notes.push(Note {
                at: at.into(),
                what: "a binary file body".into(),
                kind: Skipped::BinaryBody,
            });
            empty
        }
        _ => empty,
    }
}

fn raw_type(body: &Value) -> &'static str {
    match body.pointer("/options/raw/language").and_then(Value::as_str) {
        Some("json") => "JSON",
        Some("html") => "HTML",
        Some(_) => "Text",
        None => {
            let raw = body.get("raw").and_then(Value::as_str).unwrap_or_default().trim_start();
            if raw.starts_with('{') || raw.starts_with('[') {
                "JSON"
            } else {
                "Text"
            }
        }
    }
}

fn graphql(graphql: Option<&Value>) -> String {
    let query = graphql.and_then(|g| text(g.get("query"))).unwrap_or_default();
    let variables = graphql
        .and_then(|g| text(g.get("variables")))
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .unwrap_or(Value::Object(Map::new()));
    let payload = serde_json::json!({ "query": query, "variables": variables });
    serde_json::to_string_pretty(&payload).unwrap_or_default()
}

fn fields(list: Option<&Value>) -> Vec<FormField> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|field| {
            let file = text(field.get("type")).as_deref() == Some("file");
            let value = if file {
                match field.get("src") {
                    Some(Value::Array(paths)) => paths.first().and_then(|p| text(Some(p))),
                    other => text(other),
                }
            } else {
                text(field.get("value"))
            };
            FormField {
                key: text(field.get("key")).unwrap_or_default(),
                value: value.unwrap_or_default(),
                active: !flag(field, "disabled"),
                file,
            }
        })
        .collect()
}

fn auth(auth: Option<&Value>, at: &str, notes: &mut Vec<Note>) -> Option<Credentials> {
    let auth = auth.filter(|auth| !auth.is_null())?;
    let kind = text(auth.get("type")).unwrap_or_default();
    let field = |name: &str| auth_field(auth.get(&kind), name);
    Some(match kind.as_str() {
        "noauth" => Credentials::None,
        "inherit" => Credentials::Inherit,
        "bearer" => Credentials::Bearer {
            token: field("token"),
        },
        "basic" => Credentials::Basic {
            username: field("username"),
            password: field("password"),
        },
        "apikey" => Credentials::ApiKey {
            key: field("key"),
            value: field("value"),
            placement: if field("in") == "query" {
                Placement::Query
            } else {
                Placement::Header
            },
        },
        other => {
            notes.push(Note {
                at: at.into(),
                what: format!("{} auth, which Arc doesn't have yet", auth_name(other)),
                kind: Skipped::Auth(auth_name(other)),
            });
            Credentials::None
        }
    })
}

fn auth_field(settings: Option<&Value>, name: &str) -> String {
    match settings {
        Some(Value::Array(list)) => list
            .iter()
            .find(|entry| text(entry.get("key")).as_deref() == Some(name))
            .and_then(|entry| text(entry.get("value")))
            .unwrap_or_default(),
        Some(Value::Object(map)) => text(map.get(name)).unwrap_or_default(),
        _ => String::new(),
    }
}

fn auth_name(kind: &str) -> String {
    match kind {
        "oauth1" => "OAuth 1.0".into(),
        "oauth2" => "OAuth 2.0".into(),
        "awsv4" => "AWS Signature".into(),
        "digest" => "Digest".into(),
        "hawk" => "Hawk".into(),
        "ntlm" => "NTLM".into(),
        "akamai" => "Akamai EdgeGrid".into(),
        "jwt" => "JWT".into(),
        "asap" => "ASAP".into(),
        "edgegrid" => "Akamai EdgeGrid".into(),
        other => other.to_string(),
    }
}

fn note_scripts(item: &Value, at: &str, notes: &mut Vec<Note>) {
    for event in item.get("event").and_then(Value::as_array).into_iter().flatten() {
        let lines = match event.pointer("/script/exec") {
            Some(Value::Array(lines)) => lines.iter().filter_map(Value::as_str).any(|l| !l.trim().is_empty()),
            Some(Value::String(line)) => !line.trim().is_empty(),
            _ => false,
        };
        if !lines {
            continue;
        }
        let what = match text(event.get("listen")).as_deref() {
            Some("prerequest") => "a pre-request script",
            Some("test") => "a test script",
            _ => "a script",
        };
        notes.push(Note {
            at: at.into(),
            what: what.into(),
            kind: Skipped::Script,
        });
    }
}

fn pairs(list: Option<&Value>, switch: &str) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let key = text(entry.get("key"))?;
            let on = if switch == "enabled" {
                entry.get("enabled").and_then(Value::as_bool).unwrap_or(true)
            } else {
                !flag(entry, switch)
            };
            Some(KeyValue {
                key,
                value: text(entry.get("value")).unwrap_or_default(),
                active: on,
            })
        })
        .collect()
}

fn variables(list: Option<&Value>, switch: &str) -> Vec<Variable> {
    let entries = list.and_then(Value::as_array).cloned().unwrap_or_default();
    pairs(list, switch)
        .into_iter()
        .map(|row| {
            let secret = entries.iter().any(|entry| {
                text(entry.get("key")).as_deref() == Some(row.key.as_str())
                    && text(entry.get("type")).as_deref() == Some("secret")
            });
            Variable {
                active: row.active,
                secret,
                ..Variable::new(row.key, row.value)
            }
        })
        .collect()
}

fn flag(entry: &Value, name: &str) -> bool {
    entry.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Null => None,
        Value::Bool(_) | Value::Number(_) => Some(value?.to_string()),
        _ => None,
    }
}

pub fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

pub fn left_out(notes: &[Note]) -> Vec<String> {
    let scripts = notes.iter().filter(|note| note.kind == Skipped::Script).count();
    let examples: usize = notes
        .iter()
        .filter_map(|note| match note.kind {
            Skipped::Examples(count) => Some(count),
            _ => None,
        })
        .sum();
    let binaries = notes.iter().filter(|note| note.kind == Skipped::BinaryBody).count();
    let mut auths: Vec<&str> = notes
        .iter()
        .filter_map(|note| match &note.kind {
            Skipped::Auth(name) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let auth_uses = auths.len();
    auths.sort_unstable();
    auths.dedup();
    let mut lines = Vec::new();
    if scripts > 0 {
        lines.push(plural(scripts, "script", "scripts"));
    }
    if examples > 0 {
        lines.push(plural(examples, "saved example response", "saved example responses"));
    }
    if auth_uses > 0 {
        lines.push(format!(
            "{} auth ({})",
            joined_names(&auths),
            plural(auth_uses, "request", "requests")
        ));
    }
    if binaries > 0 {
        lines.push(plural(binaries, "binary file body", "binary file bodies"));
    }
    let count = |kind: Skipped| notes.iter().filter(|note| note.kind == kind).count();
    let assertions = count(Skipped::Assertions);
    if assertions > 0 {
        lines.push(plural(assertions, "set of assertions", "sets of assertions"));
    }
    let variables = count(Skipped::Variables);
    if variables > 0 {
        lines.push(plural(variables, "set of variables taken from a response", "sets of variables taken from a response"));
    }
    let secrets = count(Skipped::Secret);
    if secrets > 0 {
        lines.push(plural(secrets, "secret value", "secret values"));
    }
    let mut kinds: Vec<&str> = notes
        .iter()
        .filter_map(|note| match &note.kind {
            Skipped::Request(kind) => Some(kind.as_str()),
            _ => None,
        })
        .collect();
    let requests = kinds.len();
    kinds.sort_unstable();
    kinds.dedup();
    if requests > 0 {
        let kinds = joined_names(&kinds);
        lines.push(plural(requests, &format!("{kinds} request"), &format!("{kinds} requests")));
    }
    let unreadable = count(Skipped::Unreadable);
    if unreadable > 0 {
        lines.push(plural(unreadable, "file Arc couldn't read", "files Arc couldn't read"));
    }
    lines
}

pub fn joined_names(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [only] => only.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
