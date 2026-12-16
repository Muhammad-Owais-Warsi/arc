use serde_json::Value;

use super::tools::own_tool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Look,
    Open,
    Create,
    Edit,
    Save,
    Delete,
    Send,
    Switch,
    Other,
}

fn kind_of(name: &str) -> ToolKind {
    match name {
        "list_requests" | "read_response" => ToolKind::Look,
        "open_request" => ToolKind::Open,
        "create_request" | "create_folder" => ToolKind::Create,
        "save_request" => ToolKind::Save,
        "delete_request" => ToolKind::Delete,
        "edit_request" => ToolKind::Edit,
        "send_request" => ToolKind::Send,
        "switch_environment" => ToolKind::Switch,
        _ => ToolKind::Other,
    }
}

pub fn describe(title: &str, input: Option<&Value>) -> (ToolKind, String) {
    let name = own_tool(title).unwrap_or(title);
    let kind = kind_of(name);
    let verb = match name {
        "list_requests" => "Look through requests".to_string(),
        "read_response" => "Read response".to_string(),
        "switch_environment" => "Switch to".to_string(),
        "create_folder" => "Create folder".to_string(),
        _ if kind == ToolKind::Other => title.to_string(),
        _ => name.split('_').next().map(capitalized).unwrap_or_default(),
    };
    let subject = input
        .and_then(|input| input.get("path").or_else(|| input.get("name")))
        .and_then(Value::as_str)
        .unwrap_or(match kind {
            ToolKind::Look | ToolKind::Switch | ToolKind::Other => "",
            _ if name == "create_folder" => "",
            _ => "request",
        });
    (kind, format!("{verb} {subject}").trim().to_string())
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
