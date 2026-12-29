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
        "list_requests" | "read_response" | "response_history" | "stress_test_history" | "find_variable" | "read_stress_test" | "list_agents" | "list_cookies" | "list_keybindings"
        | "get_code" | "list_environments" | "list_variables" | "list_workspaces" | "list_tabs" | "git_status" | "git_diff" => {
            ToolKind::Look
        }
        "git_stage" | "git_unstage" | "git_commit" => ToolKind::Save,
        "git_branch" => ToolKind::Switch,
        "git_fetch" | "git_pull" | "git_push" => ToolKind::Send,
        "open_request" | "new_tab" | "close_tab" | "reopen_closed_tab" => ToolKind::Open,
        "create_request" | "create_folder" | "import_postman" | "import_openapi" | "import_bruno" | "create_environment"
        | "create_workspace" => ToolKind::Create,
        "save_request" | "save_stress_report" | "save_response" => ToolKind::Save,
        "delete_request" | "delete_folder" | "delete_cookies" | "delete_environment" => {
            ToolKind::Delete
        }
        "edit_request" | "move_item" | "rename_item" | "set_variables" | "rename_environment"
        | "folder_auth" | "change_keybinding" => ToolKind::Edit,
        "send_request" | "run_stress_test" | "stop_stress_test" | "cancel_request" => ToolKind::Send,
        "switch_environment" | "change_layout" | "change_settings" | "switch_workspace" => {
            ToolKind::Switch
        }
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
        "response_history" => "Read response history".to_string(),
        "stress_test_history" => "Read stress test history".to_string(),
        "run_stress_test" => "Stress test".to_string(),
        "read_stress_test" => "Read stress test".to_string(),
        "delete_folder" => "Delete folder".to_string(),
        "switch_environment" => "Switch to".to_string(),
        "change_layout" => "Change layout".to_string(),
        "change_settings" => "Change settings".to_string(),
        "list_cookies" => "Look through cookies".to_string(),
        "list_keybindings" => "Look through key bindings".to_string(),
        "change_keybinding" => "Change key binding".to_string(),
        "delete_cookies" => "Delete cookies".to_string(),
        "create_folder" => "Create folder".to_string(),
        "import_postman" | "import_openapi" | "import_bruno" => "Import".to_string(),
        "save_stress_report" => "Save stress test report".to_string(),
        "stop_stress_test" => "Stop stress test".to_string(),
        "save_response" => "Save response".to_string(),
        "cancel_request" => "Cancel".to_string(),
        "get_code" => "Read code for".to_string(),
        "list_environments" => "Look through environments".to_string(),
        "list_variables" => "Look through variables".to_string(),
        "create_environment" => "Create environment".to_string(),
        "rename_environment" => "Rename environment".to_string(),
        "delete_environment" => "Delete environment".to_string(),
        "set_variables" => "Change variables".to_string(),
        "list_workspaces" => "Look through workspaces".to_string(),
        "switch_workspace" => "Open workspace".to_string(),
        "create_workspace" => "Create workspace".to_string(),
        "folder_auth" => "Folder auth".to_string(),
        "list_tabs" => "Look through tabs".to_string(),
        "close_tab" => "Close tab".to_string(),
        "reopen_closed_tab" => "Reopen closed tab".to_string(),
        "new_tab" => "Open a new tab".to_string(),
        "git_status" => "Look at git changes".to_string(),
        "git_diff" => "Read changes in".to_string(),
        "git_stage" => "Stage".to_string(),
        "git_unstage" => "Unstage".to_string(),
        "git_commit" => "Commit".to_string(),
        "git_branch" => "Switch to branch".to_string(),
        "git_fetch" => "Fetch".to_string(),
        "git_pull" => "Pull".to_string(),
        "git_push" => "Push".to_string(),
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
            _ if name == "import_openapi" => "from OpenAPI",
            _ if name == "import_bruno" => "from Bruno",
            _ if matches!(
                name,
                "save_stress_report" | "stop_stress_test" | "save_response" | "set_variables"
                    | "folder_auth" | "close_tab" | "reopen_closed_tab" | "git_stage" | "git_unstage"
                    | "git_commit" | "git_fetch" | "git_pull" | "git_push" | "change_keybinding"
            ) => "",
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
