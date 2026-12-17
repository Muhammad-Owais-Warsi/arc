use std::collections::BTreeSet;

use super::redact::is_secret_name;
use crate::fs::env::all_variable_spans;
use crate::fs::request::{Body, RequestFileContent};

const LONGEST_BODY: usize = 4000;
const CONCEALED: &str = "••••••";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FactKind {
    Body,
    Environment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub kind: FactKind,
    pub label: String,
    pub note: String,
    pub is_incomplete: bool,
    pub text: String,
}

pub fn facts(
    content: &RequestFileContent,
    environment: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Vec<Fact> {
    let body = body_text(&content.body).map(|text| Fact {
        kind: FactKind::Body,
        label: format!("Body ({})", content.body.body_type),
        note: counted(text.lines().count(), "line"),
        is_incomplete: false,
        text: shortened(&text),
    });
    let variables: Vec<(String, Option<String>)> = used_variables(content)
        .into_iter()
        .map(|name| {
            let value = lookup(&name);
            (name, value)
        })
        .collect();
    let missing = variables.iter().filter(|(_, value)| value.is_none()).count();
    let environment = (!environment.is_empty()).then(|| Fact {
        kind: FactKind::Environment,
        label: format!("Environment: {environment}"),
        note: match (variables.len(), missing) {
            (0, _) => "not used".into(),
            (used, 0) => counted(used, "variable"),
            (_, missing) => format!("{missing} not set"),
        },
        is_incomplete: missing > 0,
        text: variables
            .into_iter()
            .map(|(name, value)| variable_line(&name, value))
            .collect::<Vec<_>>()
            .join("\n"),
    });
    body.into_iter().chain(environment).collect()
}

fn counted(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    }
}

fn body_text(body: &Body) -> Option<String> {
    let text = match body.body_type.as_str() {
        "Form" | "Multipart" => body
            .form
            .iter()
            .filter(|field| field.active && !field.key.is_empty())
            .map(|field| match field.file {
                true => format!("{} = file {}", field.key, field.value),
                false => format!("{} = {}", field.key, field.value),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => body.body.trim().to_string(),
    };
    (!text.is_empty()).then_some(text)
}

fn shortened(text: &str) -> String {
    let left = text.chars().count().saturating_sub(LONGEST_BODY);
    if left == 0 {
        return text.to_string();
    }
    let start: String = text.chars().take(LONGEST_BODY).collect();
    format!("{start}\n… and {left} more characters")
}

fn variable_line(name: &str, value: Option<String>) -> String {
    match value {
        None => format!("{name} is not set"),
        Some(value) if value.is_empty() => format!("{name} is empty"),
        Some(_) if is_secret_name(name) => format!("{name} = {CONCEALED}"),
        Some(value) => format!("{name} = {value}"),
    }
}

fn used_variables(content: &RequestFileContent) -> BTreeSet<String> {
    let rows = content
        .params
        .iter()
        .chain(&content.headers)
        .filter(|row| row.active)
        .flat_map(|row| [&row.key, &row.value]);
    let form = content
        .body
        .form
        .iter()
        .filter(|field| field.active)
        .flat_map(|field| [&field.key, &field.value]);
    [
        &content.url,
        &content.auth.username,
        &content.auth.password,
        &content.auth.token,
        &content.body.body,
    ]
    .into_iter()
    .chain(rows)
    .chain(form)
    .flat_map(|text| all_variable_spans(text))
    .map(|(_, _, name)| name)
    .collect()
}
