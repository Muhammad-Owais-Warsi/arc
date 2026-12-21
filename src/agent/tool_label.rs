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
    Install,
    Other,
}

fn kind_of(name: &str) -> ToolKind {
    match name {
        "list_requests" | "read_response" | "read_stress_test" | "list_agents" | "list_cookies" => {
            ToolKind::Look
        }
        "open_request" | "new_tab" => ToolKind::Open,
        "create_request" | "create_folder" | "import_postman" => ToolKind::Create,
        "save_request" => ToolKind::Save,
        "delete_request" | "delete_folder" | "delete_cookies" => ToolKind::Delete,
        "edit_request" | "move_item" | "rename_item" => ToolKind::Edit,
        "send_request" | "run_stress_test" => ToolKind::Send,
        "switch_environment" | "change_layout" | "change_settings" => ToolKind::Switch,
        "install_agent" => ToolKind::Install,
        _ => ToolKind::Other,
    }
}

pub fn describe(title: &str, input: Option<&Value>) -> (ToolKind, String) {
    let name = own_tool(title).unwrap_or(title);
    let kind = kind_of(name);
    let verb = match name {
        "list_requests" => "Look through requests".to_string(),
        "list_agents" => "Look through agents".to_string(),
        "read_response" => "Read response".to_string(),
        "run_stress_test" => "Stress test".to_string(),
        "read_stress_test" => "Read stress test".to_string(),
        "delete_folder" => "Delete folder".to_string(),
        "switch_environment" => "Switch to".to_string(),
        "change_layout" => "Change layout".to_string(),
        "change_settings" => "Change settings".to_string(),
        "list_cookies" => "Look through cookies".to_string(),
        "delete_cookies" => "Delete cookies".to_string(),
        "create_folder" => "Create folder".to_string(),
        "import_postman" => "Import".to_string(),
        "new_tab" => "Open a new tab".to_string(),
        _ if kind == ToolKind::Other => title.to_string(),
        _ => name.split('_').next().map(capitalized).unwrap_or_default(),
    };
    let subject_keys: &[&str] = match kind {
        ToolKind::Install => &["id"],
        _ => &["path", "name"],
    };
    let subject = input
        .and_then(|input| subject_keys.iter().find_map(|key| input.get(key)))
        .and_then(Value::as_str)
        .unwrap_or(match kind {
            ToolKind::Look | ToolKind::Switch | ToolKind::Other => "",
            ToolKind::Install => "agent",
            _ if matches!(name, "create_folder" | "delete_folder" | "new_tab") => "",
            _ if name == "import_postman" => "from Postman",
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
