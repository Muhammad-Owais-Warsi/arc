#[path = "."]
#[allow(dead_code)]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Placement, Scheme};
}

#[path = "../src/agent/account.rs"]
mod account;
#[path = "../src/agent/connection.rs"]
mod connection;
#[path = "../src/agent/tool_label.rs"]
mod tool_label;
#[path = "../src/agent/tool_server.rs"]
mod tool_server;
#[path = "../src/agent/tool_inputs.rs"]
#[allow(dead_code)]
mod tool_inputs;
#[path = "../src/agent/tools.rs"]
mod tools;
#[path = "../src/agent/wire.rs"]
mod wire;

use connection::{Connection, Incoming};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::runtime::Handle;
use tool_label::describe;
use tool_server::{ToolOutcome, ToolServer};
use tools::{ToolRequest, VariableName, definitions, parse};

#[test]
fn every_tool_has_a_self_contained_object_schema() {
    for tool in definitions().as_array().unwrap() {
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{tool}");
        assert!(!schema.to_string().contains("$ref"), "{tool}");
    }
}

#[test]
fn every_advertised_tool_is_understood() {
    for tool in definitions().as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let outcome = parse(name, json!({}));
        assert!(!matches!(&outcome, Err(reason) if reason.contains("no tool called")), "{name}");
    }
}

#[test]
fn a_misspelled_field_is_refused_instead_of_dropped() {
    assert!(parse("edit_request", json!({"headerz": []})).is_err());
    assert!(matches!(
        parse("edit_request", json!({"method": "POST", "headers": [{"key": "a", "value": "b"}]})),
        Ok(ToolRequest::EditRequest(edit)) if edit.headers.as_ref().unwrap()[0].active
    ));
}

#[test]
fn labels_read_like_sentences() {
    let label = |title: &str, input: Value| describe(title, Some(&input)).1;
    assert_eq!(label("arc_edit_request", json!({"path": "Users/List"})), "Edit Users/List");
    assert_eq!(label("arc_send_request", json!({})), "Send request");
    assert_eq!(label("arc_list_requests", json!({})), "Look through requests");
    assert_eq!(label("arc_switch_environment", json!({"name": "Prod"})), "Switch to Prod");
    assert_eq!(label("arc_create_folder", json!({"name": "Open"})), "Create folder Open");
    assert_eq!(label("arc_delete_request", json!({"path": "Users/List"})), "Delete Users/List");
    assert_eq!(label("arc_list_agents", json!({})), "Look through agents");
    assert_eq!(label("arc_change_layout", json!({"response_dock": "right"})), "Change layout");
    assert_eq!(label("arc_change_settings", json!({"theme": "One Light"})), "Change settings");
    assert_eq!(label("arc_install_agent", json!({"id": "codex-acp"})), "Install codex-acp");
    assert_eq!(label("arc_delete_folder", json!({"path": "Users"})), "Delete folder Users");
    assert_eq!(label("arc_run_stress_test", json!({"path": "Users/List"})), "Stress test Users/List");
    assert_eq!(label("arc_run_stress_test", json!({})), "Stress test request");
    assert_eq!(label("arc_read_stress_test", json!({})), "Read stress test");
    assert_eq!(label("webfetch", json!({})), "webfetch");
}

async fn post(server: &ToolServer, token: &str, body: Value) -> (u16, String) {
    let response = reqwest::Client::new()
        .post(&server.url)
        .bearer_auth(token)
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    (response.status().as_u16(), response.text().await.unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_session_token_opens_the_tool_server() {
    let (server, _calls) = ToolServer::start(&Handle::current(), json!([]), "").unwrap();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    assert_eq!(post(&server, "wrong", list.clone()).await.0, 401);
    assert_eq!(post(&server, &server.token, list).await.0, 200);
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(post(&server, &server.token, note).await.0, 202);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_call_reaches_the_app_and_answers() {
    let (server, mut calls) = ToolServer::start(&Handle::current(), json!([]), "").unwrap();
    tokio::spawn(async move {
        let call = calls.recv().await.unwrap();
        assert_eq!(call.name, "send_request");
        call.reply.send(ToolOutcome::failed("no")).unwrap();
    });
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": "send_request", "arguments": {}}});
    let (_, text) = post(&server, &server.token, request).await;
    let message: Value = serde_json::from_str(text.split("data: ").nth(1).unwrap().trim()).unwrap();
    assert_eq!(message["id"], 7);
    assert_eq!(message["result"]["isError"], true);
    assert_eq!(message["result"]["content"][0]["text"], "no");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_agent_connection_answers_fails_and_closes() {
    let (ours, theirs) = tokio::io::duplex(4096);
    let (reader, writer) = tokio::io::split(ours);
    let (connection, mut incoming) = Connection::open(&Handle::current(), reader, writer);
    tokio::spawn(async move {
        let (reader, mut writer) = tokio::io::split(theirs);
        let mut lines = BufReader::new(reader).lines();
        lines.next_line().await.unwrap();
        writer.write_all(b"not json\n{\"jsonrpc\":\"2.0\",\"id\":0,\"result\":{\"ok\":true}}\n").await.unwrap();
        lines.next_line().await.unwrap();
        writer.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":1,\"message\":\"nope\"}}\n").await.unwrap();
        writer.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":\"q\",\"method\":\"fs/read_text_file\",\"params\":{}}\n").await.unwrap();
        let refused: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(refused["error"]["code"], -32601);
        lines.next_line().await.unwrap();
    });
    assert_eq!(connection.request("a", json!({})).await, Ok(json!({"ok": true})));
    assert_eq!(connection.request("b", json!({})).await, Err("nope".into()));
    assert!(connection.request("c", json!({})).await.is_err());
    assert!(matches!(incoming.recv().await, Some(Incoming::Closed)));
}

#[test]
fn a_new_tab_needs_no_name_or_folder() {
    assert_eq!(parse("new_tab", json!({})), Ok(ToolRequest::NewTab));
    assert_eq!(describe("arc_new_tab", None).1, "Open a new tab");
}

#[test]
fn agents_can_find_where_a_variable_is_set() {
    assert_eq!(
        parse("find_variable", json!({"name": "host"})),
        Ok(ToolRequest::FindVariable(VariableName { name: "host".into() }))
    );
    assert!(parse("find_variable", json!({})).is_err());
}

#[test]
fn agents_can_move_and_rename_requests_and_folders() {
    assert_eq!(
        parse("move_item", json!({"path": "Users/get", "folder": "Posts"})),
        Ok(ToolRequest::MoveItem(tools::MoveItem {
            path: "Users/get".into(),
            folder: Some("Posts".into()),
        }))
    );
    assert_eq!(
        parse("move_item", json!({"path": "Users"})),
        Ok(ToolRequest::MoveItem(tools::MoveItem {
            path: "Users".into(),
            folder: None,
        }))
    );
    assert_eq!(
        parse("rename_item", json!({"path": "Users/get", "name": "list"})),
        Ok(ToolRequest::RenameItem(tools::RenameItem {
            path: "Users/get".into(),
            name: "list".into(),
        }))
    );
    assert!(parse("rename_item", json!({"path": "Users/get"})).is_err());
    let label = |title: &str, input: Value| describe(title, Some(&input)).1;
    assert_eq!(label("arc_move_item", json!({"path": "Users/get", "folder": "Posts"})), "Move Users/get");
    assert_eq!(label("arc_rename_item", json!({"path": "Users", "name": "People"})), "Rename Users");
}

#[test]
fn a_layout_change_reads_only_what_it_names() {
    let Ok(ToolRequest::ChangeLayout(change)) = parse(
        "change_layout",
        json!({"response_dock": "right", "show_file_panel": false}),
    ) else {
        panic!("change_layout was not understood");
    };
    assert_eq!(change.response_dock, Some(tools::ResponseSpot::Right));
    assert_eq!(change.show_file_panel, Some(false));
    assert_eq!(change.agent_panel_dock, None);
    assert!(parse("change_layout", json!({"response_dock": "top"})).is_err());
}

#[test]
fn agents_cannot_reach_risky_settings() {
    assert!(parse("change_settings", json!({"auto_update": false})).is_err());
    assert!(parse("change_settings", json!({"agent_servers": {}})).is_err());
    assert!(matches!(
        parse("change_settings", json!({"theme": "One Light", "code_font_size": 14})),
        Ok(ToolRequest::ChangeSettings(change)) if change.code_font_size == Some(14.0)
    ));
}

#[test]
fn cookie_tools_need_a_clear_target() {
    assert!(matches!(parse("list_cookies", json!({})), Ok(ToolRequest::ListCookies(_))));
    assert!(matches!(
        parse("delete_cookies", json!({"domain": "example.com", "name": "session"})),
        Ok(ToolRequest::DeleteCookies(delete)) if !delete.all
    ));
    assert!(parse("delete_cookies", json!({"value": "x"})).is_err());
}

#[test]
fn agents_can_reach_everything_the_user_can() {
    let names: Vec<String> = definitions()
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect();
    for wanted in [
        "save_stress_report", "stop_stress_test", "save_response", "cancel_request", "get_code",
        "list_environments", "find_variable", "create_environment", "rename_environment", "delete_environment",
        "set_variables", "list_workspaces", "switch_workspace", "create_workspace", "folder_auth",
        "list_tabs", "close_tab", "reopen_closed_tab", "git_status", "git_diff", "git_stage",
        "git_unstage", "git_commit", "git_branch", "git_fetch", "git_pull", "git_push",
        "list_keybindings", "change_keybinding",
    ] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}");
    }
}

#[test]
fn saving_names_a_format_and_only_optionally_a_file() {
    assert!(matches!(
        parse("save_stress_report", json!({"format": "html"})),
        Ok(ToolRequest::SaveStressReport(save)) if save.file.is_none()
    ));
    assert!(parse("save_stress_report", json!({"format": "pdf"})).is_err());
    assert!(matches!(
        parse("save_response", json!({"file": "C:/out/body.json"})),
        Ok(ToolRequest::SaveResponse(save)) if save.file.as_deref() == Some("C:/out/body.json")
    ));
    assert!(matches!(parse("get_code", json!({"language": "python"})), Ok(ToolRequest::GetCode(_))));
    assert!(parse("get_code", json!({"language": "cobol"})).is_err());
}

#[test]
fn variables_are_set_and_removed_by_name() {
    assert!(matches!(
        parse("set_variables", json!({"set": [{"key": "base_url", "value": "http://localhost"}], "remove": ["old"]})),
        Ok(ToolRequest::SetVariables(set)) if set.set[0].enabled.is_none() && set.remove == ["old"]
    ));
    assert!(parse("set_variables", json!({"variables": []})).is_err());
    assert!(matches!(
        parse("edit_request", json!({"curl": "curl https://example.test"})),
        Ok(ToolRequest::EditRequest(edit)) if edit.curl.is_some()
    ));
    assert!(matches!(
        parse("change_settings", json!({"appearance": "dark"})),
        Ok(ToolRequest::ChangeSettings(change)) if change.appearance.is_some()
    ));
}

#[test]
fn new_tool_labels_read_like_sentences() {
    let label = |title: &str, input: Value| describe(title, Some(&input)).1;
    assert_eq!(label("arc_save_stress_report", json!({"format": "html"})), "Save stress test report");
    assert_eq!(label("arc_set_variables", json!({})), "Change variables");
    assert_eq!(label("arc_create_environment", json!({"name": "Staging"})), "Create environment Staging");
    assert_eq!(label("arc_switch_workspace", json!({"name": "Demo"})), "Open workspace Demo");
    assert_eq!(label("arc_close_tab", json!({"tab": 2})), "Close tab");
    assert_eq!(label("arc_get_code", json!({"path": "Users/List"})), "Read code for Users/List");
}

#[test]
fn git_tools_take_what_the_panel_takes() {
    assert!(matches!(parse("git_status", json!({})), Ok(ToolRequest::GitStatus)));
    assert!(matches!(parse("git_diff", json!({"path": "Auth/post"})), Ok(ToolRequest::GitDiff(diff)) if diff.path == "Auth/post"));
    assert!(parse("git_diff", json!({})).is_err());
    assert!(matches!(parse("git_stage", json!({})), Ok(ToolRequest::GitStage(paths)) if paths.paths.is_none()));
    assert!(matches!(
        parse("git_unstage", json!({"paths": ["a", "b"]})),
        Ok(ToolRequest::GitUnstage(paths)) if paths.paths.as_deref() == Some(&["a".to_string(), "b".to_string()][..])
    ));
    assert!(matches!(
        parse("git_commit", json!({"message": "Fix login", "amend": true})),
        Ok(ToolRequest::GitCommit(commit)) if commit.amend == Some(true)
    ));
    assert!(matches!(parse("git_branch", json!({"name": "x", "create": true})), Ok(ToolRequest::GitBranch(_))));
    assert!(matches!(parse("git_push", json!({})), Ok(ToolRequest::GitPush(push)) if push.force.is_none()));
    assert!(parse("git_push", json!({"remote": "evil"})).is_err());
}

#[test]
fn keybinding_tools_name_the_action_and_keys() {
    assert!(matches!(
        parse("list_keybindings", json!({"search": "theme"})),
        Ok(ToolRequest::ListKeybindings(list)) if list.search.as_deref() == Some("theme")
    ));
    assert!(matches!(
        parse("change_keybinding", json!({"action": "arc::ThemeChange", "keys": "ctrl-k ctrl-e", "old_keys": "ctrl-k ctrl-t"})),
        Ok(ToolRequest::ChangeKeybinding(change)) if change.old_keys.as_deref() == Some("ctrl-k ctrl-t")
    ));
    assert!(parse("change_keybinding", json!({"keys": "ctrl-k ctrl-e"})).is_err());
    assert!(parse("change_keybinding", json!({"action": "arc::ThemeChange", "key": "ctrl-e"})).is_err());
    let label = |title: &str| describe(title, Some(&json!({}))).1;
    assert_eq!(label("arc_list_keybindings"), "Look through key bindings");
    assert_eq!(label("arc_change_keybinding"), "Change key binding");
}
