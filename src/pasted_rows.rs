use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastedRow {
    pub key: String,
    pub value: String,
    pub active: bool,
    pub file: bool,
}

impl PastedRow {
    fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            active: true,
            file: false,
        }
    }
}

pub fn for_key(text: &str) -> Option<Vec<PastedRow>> {
    let rows = parse(text)?;
    let split = rows.len() > 1 || rows.iter().any(|row| !row.value.is_empty() || !row.active);
    split.then_some(rows)
}

pub fn for_value(text: &str) -> Option<Vec<PastedRow>> {
    if !text.trim().contains('\n') {
        return None;
    }
    parse(text).filter(|rows| rows.len() > 1)
}

pub fn parse(text: &str) -> Option<Vec<PastedRow>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let rows = from_json(text)
        .or_else(|| from_query(text))
        .unwrap_or_else(|| from_lines(text));
    (!rows.is_empty()).then_some(rows)
}

fn from_json(text: &str) -> Option<Vec<PastedRow>> {
    if !text.starts_with('{') && !text.starts_with('[') {
        return None;
    }
    match serde_json::from_str::<Value>(text).ok()? {
        Value::Object(map) => Some(
            map.into_iter()
                .map(|(key, value)| PastedRow::new(key, plain(&value)))
                .collect(),
        ),
        Value::Array(items) => {
            let rows: Vec<PastedRow> = items.iter().filter_map(from_json_item).collect();
            (rows.len() == items.len()).then_some(rows)
        }
        _ => None,
    }
}

fn from_json_item(item: &Value) -> Option<PastedRow> {
    match item {
        Value::Array(pair) if pair.len() == 2 => Some(PastedRow::new(plain(&pair[0]), plain(&pair[1]))),
        Value::Object(map) => {
            let key = map.get("key").or_else(|| map.get("name"))?;
            let value = map.get("value").map(plain).unwrap_or_default();
            let active = !map
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && map.get("active").and_then(Value::as_bool).unwrap_or(true)
                && map.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let file = map.get("type").and_then(Value::as_str) == Some("file");
            let value = if file {
                map.get("src").map(plain).unwrap_or(value)
            } else {
                value
            };
            Some(PastedRow {
                key: plain(key),
                value,
                active,
                file,
            })
        }
        _ => None,
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn from_query(text: &str) -> Option<Vec<PastedRow>> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let query = match text.split_once('?') {
        Some((_, query)) => query,
        None if text.contains('&') => text,
        None => return None,
    };
    let query = query.split('#').next().unwrap_or_default();
    let rows: Vec<PastedRow> = url::form_urlencoded::parse(query.as_bytes())
        .map(|(key, value)| PastedRow::new(key, value))
        .collect();
    (!rows.is_empty()).then_some(rows)
}

fn from_lines(text: &str) -> Vec<PastedRow> {
    text.lines()
        .map(|line| line.trim().trim_end_matches('\\').trim())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(from_line)
        .collect()
}

fn from_line(line: &str) -> Option<PastedRow> {
    let (line, active) = match line.strip_prefix("//") {
        Some(rest) => (rest.trim(), false),
        None => (line, true),
    };
    let line = line.strip_prefix("export ").map(str::trim).unwrap_or(line);
    let (line, flag) = without_flag(line);
    let form = flag == Some(Flag::Form);
    let line = if flag.is_some() { unquote(line) } else { line };
    if line.is_empty() {
        return None;
    }
    let (key, value) = match split_at_separator(line) {
        Some((key, value)) => (key.trim(), unquote(value.trim().trim_end_matches(','))),
        None => (line, ""),
    };
    if key.is_empty() {
        return None;
    }
    let file = form && value.starts_with('@');
    let value = if file { &value[1..] } else { value };
    Some(PastedRow {
        key: unquote(key).to_string(),
        value: value.to_string(),
        active,
        file,
    })
}

const HEADER_FLAGS: [&str; 2] = ["-H", "--header"];
const FORM_FLAGS: [&str; 2] = ["-F", "--form"];
const DATA_FLAGS: [&str; 5] = [
    "-d",
    "--data",
    "--data-raw",
    "--data-urlencode",
    "--data-binary",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flag {
    Form,
    Other,
}

fn without_flag(line: &str) -> (&str, Option<Flag>) {
    let Some((flag, rest)) = line.split_once(char::is_whitespace) else {
        return (line, None);
    };
    if FORM_FLAGS.contains(&flag) {
        (rest.trim(), Some(Flag::Form))
    } else if HEADER_FLAGS.contains(&flag) || DATA_FLAGS.contains(&flag) {
        (rest.trim(), Some(Flag::Other))
    } else {
        (line, None)
    }
}

fn split_at_separator(line: &str) -> Option<(&str, &str)> {
    let at = line.char_indices().find_map(|(at, c)| {
        let separator = c == '=' || c == '\t' || (c == ':' && !line[at..].starts_with("://"));
        separator.then_some(at)
    })?;
    Some((&line[..at], &line[at + 1..]))
}

fn unquote(text: &str) -> &str {
    let quoted = text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')));
    if quoted { &text[1..text.len() - 1] } else { text }
}
