use serde_json::{Value, json};

use crate::file_panel::PanelSnapshot;
use crate::fs;
use crate::http::Response;

use super::redact::{Mask, mask, shown};

const BODY_CHARS: usize = 12_000;

pub fn tree_paths(snapshot: &PanelSnapshot) -> Vec<(usize, String, bool)> {
    let mut found = Vec::new();
    let roots = snapshot
        .root_id
        .and_then(|root| snapshot.nodes.get(&root))
        .map(|root| root.children.clone())
        .unwrap_or_default();
    let mut waiting: Vec<(usize, String)> =
        roots.into_iter().rev().map(|id| (id, String::new())).collect();
    while let Some((id, parent)) = waiting.pop() {
        let Some(node) = snapshot.nodes.get(&id) else {
            continue;
        };
        let path = format!("{parent}{}", node.name);
        let inside = format!("{path}/");
        waiting.extend(node.children.iter().rev().map(|id| (*id, inside.clone())));
        found.push((id, path, node.is_file));
    }
    found
}

pub fn environments() -> Vec<String> {
    serde_json::from_str::<Vec<Value>>(&fs::env::read_environments())
        .unwrap_or_default()
        .iter()
        .filter_map(|environment| environment.get("name")?.as_str().map(str::to_string))
        .collect()
}

pub fn variable_masks(scope: &fs::scope::Scope) -> Vec<Mask> {
    scope
        .values()
        .iter()
        .filter_map(|(name, value)| Mask::variable(name, value))
        .collect()
}

pub fn response(response: &Response, offset: usize, masks: &[Mask]) -> String {
    if response.status_code == 0 {
        return mask(&response.body.body, masks);
    }
    let headers: serde_json::Map<String, Value> = response
        .headers
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), json!(mask(&shown(name, value), masks))))
        .collect();
    let summary = json!({
        "status": response.status_code,
        "status_text": response.status_text,
        "time_ms": response.duration.as_millis() as u64,
        "size_bytes": response.body.response_size,
        "content_type": response.body.content_type,
        "headers": headers,
    });
    format!("{summary}\n\nBody:\n{}", body(response, offset, masks))
}

fn body(response: &Response, offset: usize, masks: &[Mask]) -> String {
    if response.body.raw.is_some() {
        return "(not text, shown in Arc only)".into();
    }
    let text = mask(&response.body.body, masks);
    let total = text.chars().count();
    let part: String = text.chars().skip(offset).take(BODY_CHARS).collect();
    let next = offset + part.chars().count();
    if next < total {
        format!("{part}\n\n(characters {offset} to {next} of {total}; continue with read_response offset {next})")
    } else {
        part
    }
}
