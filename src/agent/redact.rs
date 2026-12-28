use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

pub const HIDDEN: &str = "<hidden by Arc>";

const SHORTEST_SECRET: usize = 4;
const SHORTEST_PLAIN: usize = 8;

const SECRET_HEADERS: &[&str] = &["authorization", "cookie", "x-auth", "x-csrf"];
const SECRET_WORDS: &[&str] = &["token", "secret", "password", "passwd", "apikey", "api_key", "api-key"];

pub fn is_secret_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    SECRET_HEADERS
        .iter()
        .chain(SECRET_WORDS)
        .any(|word| name.contains(word))
}

fn is_only_variables(value: &str) -> bool {
    let mut rest = value;
    let mut literal = String::new();
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((_, remaining)) = after.split_once("}}") else {
            return false;
        };
        literal.push_str(before);
        rest = remaining;
    }
    literal.push_str(rest);
    let literal = literal.trim().to_ascii_lowercase();
    value.contains("{{") && matches!(literal.as_str(), "" | "bearer" | "basic" | "token")
}

pub fn shown(name: &str, value: &str) -> String {
    if value.is_empty() || !is_secret_name(name) || is_only_variables(value) {
        value.to_string()
    } else {
        HIDDEN.to_string()
    }
}

fn shown_url(url: &str) -> String {
    let Some((address, query)) = url.split_once('?') else {
        return url.to_string();
    };
    let pairs: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) => format!("{name}={}", shown(name, value)),
            None => pair.to_string(),
        })
        .collect();
    format!("{address}?{}", pairs.join("&"))
}

fn text_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn request_for_agent(mut content: Value) -> Value {
    content["url"] = json!(shown_url(text_at(&content, "url")));
    for section in ["/headers", "/params", "/body/form"] {
        let rows = content.pointer_mut(section).and_then(Value::as_array_mut);
        for row in rows.into_iter().flatten() {
            row["value"] = json!(shown(text_at(row, "key"), text_at(row, "value")));
        }
    }
    let variables = content.pointer_mut("/variables").and_then(Value::as_array_mut);
    for row in variables.into_iter().flatten() {
        let secret = row.get("secret").and_then(Value::as_bool).unwrap_or(false);
        let value = match secret {
            true => HIDDEN.to_string(),
            false => shown(text_at(row, "key"), text_at(row, "value")),
        };
        row["value"] = json!(value);
    }
    for field in ["password", "token"] {
        if let Some(value) = content.pointer_mut(&format!("/auth/{field}")) {
            *value = json!(shown("password", value.as_str().unwrap_or_default()));
        }
    }
    content
}

pub fn restore(edited: &mut String, kept: Option<&str>) {
    if let Some(kept) = kept.filter(|_| edited == HIDDEN) {
        *edited = kept.to_string();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    value: String,
    label: String,
}

impl Mask {
    pub fn variable(name: &str, value: &str) -> Option<Self> {
        let shortest = if is_secret_name(name) {
            SHORTEST_SECRET
        } else {
            SHORTEST_PLAIN
        };
        (value.len() >= shortest).then(|| Self {
            value: value.to_string(),
            label: format!("{{{{{name}}}}}"),
        })
    }

    pub fn literal(value: &str) -> Option<Self> {
        (value.len() >= SHORTEST_SECRET).then(|| Self {
            value: value.to_string(),
            label: HIDDEN.to_string(),
        })
    }

    pub fn basic(username: &str, password: &str) -> Option<Self> {
        let pair = STANDARD.encode(format!("{username}:{password}"));
        (!password.is_empty())
            .then(|| Self::literal(&pair))
            .flatten()
    }

    fn spellings(&self) -> Vec<String> {
        let escaped = json!(self.value).to_string();
        let mut spellings = vec![
            self.value.clone(),
            escaped.trim_matches('"').to_string(),
            url::form_urlencoded::byte_serialize(self.value.as_bytes()).collect(),
        ];
        spellings.dedup();
        spellings
    }
}

pub fn mask(text: &str, masks: &[Mask]) -> String {
    let mut ordered: Vec<&Mask> = masks.iter().collect();
    ordered.sort_by_key(|mask| std::cmp::Reverse(mask.value.len()));
    let mut masked = text.to_string();
    for mask in ordered {
        for spelling in mask.spellings() {
            masked = masked.replace(&spelling, &mask.label);
        }
    }
    masked
}
