use std::time::Duration;

use gpui_kit::component::Icon;
use gpui_kit::*;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

use super::agent_installs;
use super::approval::{Outgoing, concerns, host_from_variable, host_of};
use super::ask::{Approval, Decision};
use super::preview::{Fact, facts};
use super::panel_model::AgentPanel;
use super::redact::{HIDDEN, Mask, request_for_agent, restore};
use super::report;
use super::stress_tests;
use super::tool_server::{ToolInvocation, ToolOutcome};
use super::tools::{
    Protocol,
    self, AuthEdit, BodyEdit, CreateFolder, CreateRequest, EditRequest, Field, MoveItem, RenameItem,
    ToolRequest,
};
use crate::auth::{Credentials, Parts};
use crate::curl::curl::CurlRequest;
use crate::env::save_report;
use crate::fs;
use crate::fs::request::{HttpVersion, KeyValue, RequestFileContent};
use crate::playground::{AgentSpot, RequestPlayground};

const FOLLOW_PAUSE: Duration = Duration::from_millis(450);
const UNTITLED: &str = "untitled-";
const PARAMS_TAB: usize = 0;
const AUTH_TAB: usize = 1;
const HEADERS_TAB: usize = 2;
const BODY_TAB: usize = 3;
const VARIABLES_TAB: usize = 4;
const SETTINGS_TAB: usize = 5;

pub(super) type Reply = Result<String, String>;

struct Change {
    tab: Option<usize>,
    content: Value,
}

pub(super) struct Departure {
    pub playground: Entity<RequestPlayground>,
    pub content: RequestFileContent,
    pub outgoing: Outgoing,
    pub facts: Vec<Fact>,
}

#[derive(PartialEq)]
struct FolderContents {
    requests: Vec<usize>,
    folders: usize,
    unsaved: usize,
}

impl FolderContents {
    fn summary(&self) -> String {
        let counted = |count: usize, thing: &str| match count {
            1 => format!("1 {thing}"),
            count => format!("{count} {thing}s"),
        };
        if self.requests.is_empty() && self.folders == 0 {
            return "It is empty".into();
        }
        let mut summary = format!("Contains {}", counted(self.requests.len(), "request"));
        if self.folders > 0 {
            summary.push_str(&format!(" and {}", counted(self.folders, "folder")));
        }
        if self.unsaved > 0 {
            summary.push_str(&format!(". {} with unsaved changes", self.unsaved));
        }
        summary
    }
}

impl Departure {
    pub fn matches(&self, other: &Self) -> bool {
        self.content == other.content
            && self.outgoing == other.outgoing
            && self.facts == other.facts
    }
}

pub async fn serve(
    panel: WeakEntity<AgentPanel>,
    mut invocations: mpsc::UnboundedReceiver<ToolInvocation>,
    cx: &mut AsyncWindowContext,
) {
    while let Some(invocation) = invocations.recv().await {
        let outcome = match run(&panel, &invocation.name, invocation.arguments, cx).await {
            Ok(text) => ToolOutcome::done(text),
            Err(reason) => ToolOutcome::failed(reason),
        };
        let _ = invocation.reply.send(outcome);
    }
}

async fn run(
    panel: &WeakEntity<AgentPanel>,
    name: &str,
    arguments: Value,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let request = tools::parse(name, arguments)?;
    on_panel(panel, cx, |panel, _, _| panel.check_working())?;
    match request {
        ToolRequest::ListRequests => on_panel(panel, cx, |panel, _, cx| Ok(panel.list(cx))),
        ToolRequest::OpenRequest(open) => on_panel(panel, cx, |panel, window, cx| {
            let playground = panel.bring_up(Some(&open.path), window, cx)?;
            Ok(describe(&playground, cx))
        }),
        ToolRequest::NewTab => on_panel(panel, cx, |panel, window, cx| panel.open_new_tab(window, cx)),
        ToolRequest::CreateRequest(create) => on_panel(panel, cx, |panel, window, cx| {
            panel.create(create, window, cx)
        }),
        ToolRequest::CreateFolder(create) => on_panel(panel, cx, |panel, _, cx| {
            panel.create_folder(create, cx)
        }),
        ToolRequest::SaveRequest(target) => save_request(panel, target.path, cx).await,
        ToolRequest::DeleteRequest(target) => delete_request(panel, target.path, cx).await,
        ToolRequest::DeleteFolder(target) => delete_folder(panel, target.path, cx).await,
        ToolRequest::MoveItem(item) => {
            on_panel(panel, cx, |panel, _, cx| panel.move_item(item, cx))
        }
        ToolRequest::RenameItem(item) => {
            on_panel(panel, cx, |panel, _, cx| panel.rename_item(item, cx))
        }
        ToolRequest::EditRequest(edit) => edit_request(panel, edit, cx).await,
        ToolRequest::SendRequest(target) => send_request(panel, target.path, cx).await,
        ToolRequest::ReadResponse(read) => on_panel(panel, cx, |panel, window, cx| {
            let playground = panel.bring_up(read.path.as_deref(), window, cx)?;
            read_response(&playground, read.offset, cx)
        }),
        ToolRequest::ResponseHistory(asked) => on_panel(panel, cx, |panel, window, cx| {
            let playground = panel.bring_up(asked.path.as_deref(), window, cx)?;
            response_history(&playground, asked.id, asked.offset, cx)
        }),
        ToolRequest::StressTestHistory(asked) => on_panel(panel, cx, |panel, window, cx| {
            let playground = panel.bring_up(asked.path.as_deref(), window, cx)?;
            stress_test_history(&playground, asked.id, cx)
        }),
        ToolRequest::RunStressTest(run) => stress_tests::run_stress_test(panel, run, cx).await,
        ToolRequest::ReadStressTest(read) => {
            on_panel(panel, cx, |panel, _, cx| panel.read_stress_test(read, cx))
        }
        ToolRequest::SwitchEnvironment(switch) => on_panel(panel, cx, |panel, window, cx| {
            panel.switch_environment(&switch.name, window, cx)
        }),
        ToolRequest::ChangeLayout(change) => on_panel(panel, cx, |panel, window, cx| {
            super::layout::change_layout(panel, change, window, cx)
        }),
        ToolRequest::ChangeSettings(change) => on_panel(panel, cx, |_, window, cx| {
            super::settings_tool::change_settings(change, window, cx)
        }),
        ToolRequest::ListKeybindings(list) => {
            on_panel(panel, cx, |_, _, cx| super::keymap_tools::list_keybindings(list, cx))
        }
        ToolRequest::ChangeKeybinding(change) => super::keymap_tools::change_keybinding(panel, change, cx).await,
        ToolRequest::ListCookies(list) => super::cookie_tools::list_cookies(list),
        ToolRequest::DeleteCookies(delete) => super::cookie_tools::delete_cookies(delete),
        ToolRequest::ListAgents => agent_installs::list_agents(panel, cx).await,
        ToolRequest::ImportPostman(import) => {
            let targets = on_panel(panel, cx, |panel, _, _| {
                Ok(crate::import::flow::Targets {
                    files: panel.file_panel().clone(),
                    environments: panel.environments().clone(),
                })
            })?;
            targets.import_for_agent(&import.path, cx).await
        }
        ToolRequest::SaveStressReport(save) => super::output_tools::save_stress_report(panel, save, cx).await,
        ToolRequest::StopStressTest(target) => on_panel(panel, cx, |panel, _, cx| {
            super::output_tools::stop_stress_test(panel, target.path.as_deref(), cx)
        }),
        ToolRequest::SaveResponse(save) => super::output_tools::save_response(panel, save, cx).await,
        ToolRequest::CancelRequest(target) => on_panel(panel, cx, |panel, window, cx| {
            super::output_tools::cancel_request(panel, target.path.as_deref(), window, cx)
        }),
        ToolRequest::GetCode(get) => on_panel(panel, cx, |panel, window, cx| {
            super::output_tools::get_code(panel, get, window, cx)
        }),
        ToolRequest::ListEnvironments => on_panel(panel, cx, |_, _, cx| super::env_tools::list_environments(cx)),
        ToolRequest::ListVariables(target) => on_panel(panel, cx, |panel, _, cx| {
            super::env_tools::list_variables(panel, target.path.as_deref(), cx)
        }),
        ToolRequest::FindVariable(find) => on_panel(panel, cx, |_, _, cx| super::env_tools::find_variable(&find.name, cx)),
        ToolRequest::CreateEnvironment(create) => on_panel(panel, cx, |panel, window, cx| {
            super::env_tools::create_environment(panel, create, window, cx)
        }),
        ToolRequest::RenameEnvironment(rename) => on_panel(panel, cx, |panel, window, cx| {
            super::env_tools::rename_environment(panel, rename, window, cx)
        }),
        ToolRequest::DeleteEnvironment(target) => {
            super::env_tools::delete_environment(panel, target.name, cx).await
        }
        ToolRequest::SetVariables(set) => on_panel(panel, cx, |panel, window, cx| {
            super::env_tools::set_variables(panel, set, window, cx)
        }),
        ToolRequest::ListWorkspaces => super::workspace_tools::list_workspaces(),
        ToolRequest::SwitchWorkspace(name) => on_panel(panel, cx, |_, window, cx| {
            super::workspace_tools::switch_workspace(name, window, cx)
        }),
        ToolRequest::CreateWorkspace(name) => on_panel(panel, cx, |_, window, cx| {
            super::workspace_tools::create_workspace(name, window, cx)
        }),
        ToolRequest::FolderAuth(change) => on_panel(panel, cx, |panel, window, cx| {
            super::workspace_tools::folder_auth(panel, change, window, cx)
        }),
        ToolRequest::ListTabs => on_panel(panel, cx, |panel, window, cx| {
            super::tab_tools::list_tabs(panel, window, cx)
        }),
        ToolRequest::CloseTab(number) => on_panel(panel, cx, |panel, window, cx| {
            super::tab_tools::close_tab(panel, number, window, cx)
        }),
        ToolRequest::ReopenClosedTab => on_panel(panel, cx, |panel, window, cx| {
            super::tab_tools::reopen_closed_tab(panel, window, cx)
        }),
        ToolRequest::GitStatus => super::git_tools::git_status(cx).await,
        ToolRequest::GitDiff(diff) => super::git_tools::git_diff(diff, cx).await,
        ToolRequest::GitStage(paths) => super::git_tools::git_stage(paths, cx).await,
        ToolRequest::GitUnstage(paths) => super::git_tools::git_unstage(paths, cx).await,
        ToolRequest::GitCommit(commit) => super::git_tools::git_commit(commit, cx).await,
        ToolRequest::GitBranch(branch) => super::git_tools::git_branch(branch, cx).await,
        ToolRequest::GitFetch => super::git_tools::git_fetch(cx).await,
        ToolRequest::GitPull => super::git_tools::git_pull(cx).await,
        ToolRequest::GitPush(push) => super::git_tools::git_push(panel, push, cx).await,
        ToolRequest::InstallAgent(install) => {
            agent_installs::install_agent(panel, &install.id, cx).await
        }
    }
}

pub(super) fn on_panel<R>(
    panel: &WeakEntity<AgentPanel>,
    cx: &mut AsyncWindowContext,
    act: impl FnOnce(&mut AgentPanel, &mut Window, &mut Context<AgentPanel>) -> Result<R, String>,
) -> Result<R, String> {
    panel
        .update_in(cx, act)
        .unwrap_or_else(|_| Err("Arc closed the agent panel".into()))
}

async fn edit_request(
    panel: &WeakEntity<AgentPanel>,
    edit: EditRequest,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (playground, changes) = on_panel(panel, cx, |panel, window, cx| {
        let playground = panel.bring_up(edit.path.as_deref(), window, cx)?;
        let changes = changes_from(edit, &playground.read(cx).current_content(cx))?;
        Ok((playground, changes))
    })?;
    for change in changes {
        let following = on_panel(panel, cx, |panel, window, cx| {
            panel.check_working()?;
            let icon = panel.agent().icon.clone();
            apply(&playground, change, icon, panel.is_following(), window, cx);
            Ok(panel.is_following())
        })?;
        if following {
            cx.background_executor().timer(FOLLOW_PAUSE).await;
        }
    }
    on_panel(panel, cx, |_, _, cx| Ok(describe(&playground, cx)))
}

fn apply(
    playground: &Entity<RequestPlayground>,
    change: Change,
    icon: Icon,
    following: bool,
    window: &mut Window,
    cx: &mut App,
) {
    playground.update(cx, |playground, cx| {
        if let Some(tab) = change.tab.filter(|_| following) {
            playground.select_tab(tab, cx);
        }
        let spot = match change.tab {
            Some(_) => AgentSpot::Config,
            None => AgentSpot::Address,
        };
        playground.agent_mark_mut().touch(spot, icon);
        playground.apply_edit(window, cx, &change.content);
    });
}

fn changes_from(edit: EditRequest, current: &RequestFileContent) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    if let Some(curl) = edit.curl.as_deref() {
        if !CurlRequest::is_curl_command(curl) {
            return Err("curl must be a command that starts with curl".into());
        }
        let parsed = CurlRequest::parse(curl).map_err(|err| format!("Arc couldn't read that curl command: {err}"))?;
        changes.push(Change {
            tab: None,
            content: parsed,
        });
    }
    let mut address = serde_json::Map::new();
    if let Some(method) = edit.method {
        address.insert("method".into(), json!(method.as_str()));
    }
    if let Some(url) = edit.url {
        if CurlRequest::is_curl_command(&url) || url.contains(HIDDEN) {
            return Err("url must be a plain URL without hidden values".into());
        }
        address.insert("url".into(), json!(url));
    }
    if !address.is_empty() {
        changes.push(Change {
            tab: None,
            content: Value::Object(address),
        });
    }
    if let Some(params) = edit.params {
        changes.push(Change {
            tab: Some(PARAMS_TAB),
            content: json!({"params": rows(params, &current.params)}),
        });
    }
    if let Some(wanted) = edit.settings {
        let mut settings = current.settings;
        if let Some(timeout_ms) = wanted.timeout_ms {
            settings.timeout_ms = timeout_ms;
        }
        if let Some(follow) = wanted.follow_redirects {
            settings.follow_redirects = follow;
        }
        if let Some(verify) = wanted.verify_ssl {
            settings.verify_ssl = verify;
        }
        if let Some(protocol) = wanted.http_version {
            settings.http_version = match protocol {
                Protocol::Auto => HttpVersion::Auto,
                Protocol::Http1 => HttpVersion::Http1,
                Protocol::Http2 => HttpVersion::Http2,
            };
        }
        if let Some(limit) = wanted.max_redirects {
            settings.max_redirects = limit;
        }
        if let Some(send) = wanted.send_referer {
            settings.send_referer = send;
        }
        changes.push(Change {
            tab: Some(SETTINGS_TAB),
            content: json!({"settings": settings}),
        });
    }
    if let Some(auth) = edit.auth {
        changes.push(Change {
            tab: Some(AUTH_TAB),
            content: json!({"auth": credentials(auth, &current.auth)}),
        });
    }
    if let Some(headers) = edit.headers {
        changes.push(Change {
            tab: Some(HEADERS_TAB),
            content: json!({"headers": rows(headers, &current.headers)}),
        });
    }
    if let Some(variables) = edit.variables {
        changes.push(Change {
            tab: Some(VARIABLES_TAB),
            content: json!({"variables": scoped_rows(variables, &current.variables)}),
        });
    }
    if let Some(BodyEdit { format, text, variables }) = edit.body {
        let format = format.map_or("JSON", |format| format.as_str());
        let text = match format {
            crate::body::graphql::GRAPHQL_BODY_TYPE => {
                crate::body::graphql::join(&text, variables.as_deref().unwrap_or_default())
            }
            _ if variables.is_some() => return Err("variables only go with a GraphQL body".into()),
            _ => text,
        };
        changes.push(Change {
            tab: Some(BODY_TAB),
            content: json!({"body": {"body_type": format, "body": text}}),
        });
    }
    Ok(changes)
}

fn scoped_rows(
    edited: Vec<super::tools::ScopedVariable>,
    current: &[crate::fs::variable::Variable],
) -> Vec<crate::fs::variable::Variable> {
    edited
        .into_iter()
        .map(|mut row| {
            let environment = crate::fs::variable::tag(row.environment.as_deref().unwrap_or_default());
            let kept = current
                .iter()
                .find(|kept| kept.key == row.key && kept.environment == environment);
            restore(&mut row.value, kept.map(|kept| kept.value.as_str()));
            crate::fs::variable::Variable {
                key: row.key,
                value: row.value,
                active: row.active,
                environment,
                secret: row.secret,
            }
        })
        .collect()
}

fn rows(edited: Vec<Field>, current: &[KeyValue]) -> Vec<KeyValue> {
    edited
        .into_iter()
        .map(|mut field| {
            let kept = current.iter().find(|row| row.key == field.key);
            restore(&mut field.value, kept.map(|row| row.value.as_str()));
            KeyValue {
                key: field.key,
                value: field.value,
                active: field.active,
            }
        })
        .collect()
}

pub(super) fn credentials(auth: AuthEdit, current: &Credentials) -> Credentials {
    let kept = current.parts();
    let mut parts = Parts {
        username: auth.username,
        password: auth.password,
        token: auth.token,
        key: auth.key,
        value: auth.value,
        placement: auth.placement,
    };
    restore(&mut parts.password, Some(&kept.password));
    restore(&mut parts.token, Some(&kept.token));
    restore(&mut parts.value, Some(&kept.value));
    auth.auth_type.with(parts)
}

pub(super) async fn confirm(
    panel: &WeakEntity<AgentPanel>,
    title: String,
    detail: String,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    confirm_showing(panel, title, detail, Vec::new(), cx).await
}

pub(super) async fn confirm_showing(
    panel: &WeakEntity<AgentPanel>,
    title: String,
    detail: String,
    facts: Vec<Fact>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let answer = on_panel(panel, cx, |panel, _, cx| {
        let (mut approval, answer) = Approval::for_change(title, detail);
        approval.facts = facts;
        panel.ask(approval, cx);
        Ok(answer)
    })?;
    match answer.await.map(|choice| Decision::from_choice(&choice)) {
        Ok(Decision::Once) => on_panel(panel, cx, |panel, _, _| panel.check_working()),
        _ => Err("The user did not allow this".into()),
    }
}

async fn save_request(
    panel: &WeakEntity<AgentPanel>,
    path: Option<String>,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (playground, asked, name) = on_panel(panel, cx, |panel, window, cx| {
        let id = panel.locate(path.as_deref(), cx)?;
        let name = report::tree_paths(&panel.file_panel().read(cx).snapshot())
            .into_iter()
            .find(|(file, _, _)| *file == id)
            .map(|(_, name, _)| name)
            .ok_or("This tab has no file yet. Use create_request first")?;
        let playground = panel.bring_up(path.as_deref(), window, cx)?;
        let content = playground.read(cx).current_content(cx);
        Ok((playground, content, name))
    })?;
    confirm(panel, "Save the changes?".into(), name, cx).await?;
    on_panel(panel, cx, |_, window, cx| {
        if playground.read(cx).current_content(cx) != asked {
            return Err("The request changed while it waited, so it was not saved".into());
        }
        playground.update(cx, |playground, cx| playground.save(window, cx));
        if playground.read(cx).is_dirty() {
            return Err("The file could not be written".into());
        }
        Ok("Saved".into())
    })
}

async fn delete_request(
    panel: &WeakEntity<AgentPanel>,
    path: String,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (id, files) = on_panel(panel, cx, |panel, _, cx| {
        Ok((panel.locate_file(&path, cx)?, panel.file_panel().clone()))
    })?;
    confirm(panel, "Move to the recycle bin?".into(), path, cx).await?;
    on_panel(panel, cx, |_, _, cx| {
        files
            .update(cx, |files, cx| files.trash_node(id, cx))
            .map(|()| "Moved to the recycle bin".to_string())
            .map_err(|err| err.to_string())
    })
}

async fn delete_folder(
    panel: &WeakEntity<AgentPanel>,
    path: String,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let wanted = path.trim_matches('/').to_string();
    let (id, detail) = on_panel(panel, cx, |panel, _, cx| {
        if wanted.is_empty() {
            return Err("Pass a folder inside the workspace, not the workspace itself".into());
        }
        let id = panel
            .locate_folder(Some(&wanted), cx)
            .map_err(|_| format!("There is no folder at {wanted}"))?;
        Ok((id, panel.contents_of(&wanted, cx)))
    })?;
    let title = "Move this folder to the recycle bin?".to_string();
    confirm(panel, title, format!("{wanted}\n{}", detail.summary()), cx).await?;
    on_panel(panel, cx, |panel, window, cx| {
        if panel.contents_of(&wanted, cx) != detail {
            return Err("The folder changed while it waited, so it was not deleted".into());
        }
        panel
            .file_panel()
            .clone()
            .update(cx, |files, cx| files.trash_node(id, cx))
            .map_err(|err| err.to_string())?;
        panel.tab_manager().clone().update(cx, |tabs, cx| {
            for request in detail.requests {
                tabs.close_request(request, window, cx);
            }
        });
        Ok("Moved to the recycle bin".into())
    })
}

async fn send_request(
    panel: &WeakEntity<AgentPanel>,
    path: Option<String>,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let (asked, question) = on_panel(panel, cx, |panel, window, cx| {
        let playground = panel.bring_up(path.as_deref(), window, cx)?;
        let departure = departure(&playground, cx)?;
        let concerns = concerns(&departure.outgoing, panel.allowed());
        let question = (!concerns.is_empty()).then(|| {
            let (approval, answer) =
                Approval::for_sending(
                    &departure.outgoing,
                    &departure.content.url,
                    &concerns,
                    departure.facts.clone(),
                );
            panel.ask(approval, cx);
            (answer, concerns)
        });
        Ok((departure, question))
    })?;
    if let Some((answer, concerns)) = question {
        match answer.await.map(|choice| Decision::from_choice(&choice)) {
            Ok(Decision::Once) => {}
            Ok(Decision::Always) => on_panel(panel, cx, |panel, _, _| {
                panel.allow(concerns);
                Ok(())
            })?,
            _ => return Err("The user did not allow this request to be sent".into()),
        }
    }
    let settled = on_panel(panel, cx, |panel, window, cx| {
        panel.check_working()?;
        if !departure(&asked.playground, cx)?.matches(&asked) {
            return Err(
                "The request changed while it waited for the user, so it was not sent".into(),
            );
        }
        Ok(panel.send(&asked.playground, window, cx))
    })?;
    wait_for(settled).await?;
    on_panel(panel, cx, |panel, _, cx| {
        panel.sent();
        panel.check_working()?;
        read_response(&asked.playground, 0, cx)
    })
}

async fn wait_for(settled: oneshot::Receiver<()>) -> Result<(), String> {
    settled
        .await
        .map_err(|_| "The tab was closed before the response arrived".into())
}

pub(super) fn departure(playground: &Entity<RequestPlayground>, cx: &App) -> Result<Departure, String> {
    let request = playground.read(cx);
    if request.is_sending() {
        return Err("This request is already being sent".into());
    }
    let content = request.current_content(cx);
    if content.url.trim().is_empty() {
        return Err("The request has no URL yet".into());
    }
    let path = request.path().map(std::path::PathBuf::from);
    let scope = fs::variables::scope_for(path.as_deref(), &content.variables);
    let lookup = |name: &str| scope.value(name).map(str::to_string);
    let address = scope.interpolate(&content.url);
    let saved = scope.interpolate(request.saved_url());
    let known_hosts = [
        host_of(&saved),
        host_from_variable(&content.url, lookup),
    ]
    .into_iter()
    .flatten()
    .collect();
    let host = host_of(&address)
        .ok_or("The URL needs to start with http:// or https:// and name a host")?;
    let facts = facts(&content, &fs::env::read_active(), lookup);
    Ok(Departure {
        facts,
        playground: playground.clone(),
        outgoing: Outgoing {
            method: content.method.clone(),
            host,
            known_hosts,
        },
        content,
    })
}

fn describe(playground: &Entity<RequestPlayground>, cx: &App) -> String {
    let request = playground.read(cx);
    let content = serde_json::to_value(request.current_content(cx)).unwrap_or_default();
    json!({
        "request": request_for_agent(content),
        "unsaved_changes": request.is_dirty(),
        "has_response": request.response_panel().read(cx).has_response(),
    })
    .to_string()
}

fn read_response(playground: &Entity<RequestPlayground>, offset: usize, cx: &App) -> Reply {
    let request = playground.read(cx);
    let path = request.path().map(std::path::PathBuf::from);
    let masks = masks_for(&request.current_content(cx), path.as_deref());
    request
        .response_panel()
        .read(cx)
        .response_data()
        .map(|response| report::response(response, offset, &masks))
        .ok_or_else(|| "This request has no response yet".into())
}

fn response_history(playground: &Entity<RequestPlayground>, id: Option<u64>, offset: usize, cx: &App) -> Reply {
    let request = playground.read(cx);
    let path = request
        .path()
        .map(std::path::PathBuf::from)
        .ok_or("Only saved requests keep their responses")?;
    let Some(id) = id else {
        let past: Vec<serde_json::Value> = fs::history::list(&path)
            .iter()
            .map(|summary| {
                serde_json::json!({
                    "id": summary.id,
                    "sent": crate::response::history::when(summary.sent_at),
                    "status": crate::response::history::status_label(summary),
                    "duration_ms": summary.duration_us as f64 / 1000.0,
                    "size": summary.size,
                    "environment": summary.environment,
                    "body_cut_short": summary.cut,
                })
            })
            .collect();
        return Ok(serde_json::json!({ "responses": past }).to_string());
    };
    let saved = fs::history::load(&path, id).ok_or("There is no past response with that id")?;
    let masks = masks_for(&request.current_content(cx), Some(&path));
    Ok(report::response(&crate::response::history::response_of(saved), offset, &masks))
}

fn stress_test_history(playground: &Entity<RequestPlayground>, id: Option<u64>, cx: &App) -> Reply {
    let path = playground
        .read(cx)
        .path()
        .map(std::path::PathBuf::from)
        .ok_or("Only saved requests keep their stress test runs")?;
    let Some(id) = id else {
        return Ok(crate::stress::past_runs(&crate::stress::history::list(&path)).to_string());
    };
    let run = crate::stress::history::load(&path, id).ok_or("There is no past run with that id")?;
    Ok(crate::stress::past_run(run).to_string())
}

pub(super) fn masks_for(content: &RequestFileContent, path: Option<&std::path::Path>) -> Vec<Mask> {
    let scope = fs::variables::scope_for(path, &content.variables);
    let auth = content.auth.resolved(|text| scope.interpolate(text));
    let mut masks = report::variable_masks(&scope);
    masks.extend(Mask::literal(auth.secret()));
    if let Credentials::Basic { username, password } = &auth {
        masks.extend(Mask::basic(username, password));
    }
    masks.extend(
        content
            .headers
            .iter()
            .chain(&content.params)
            .filter(|row| super::redact::is_secret_name(&row.key))
            .filter_map(|row| Mask::literal(&scope.interpolate(&row.value))),
    );
    masks
}

impl AgentPanel {
    pub(super) fn check_working(&self) -> Result<(), String> {
        (self.is_working() && !self.is_winding_down())
            .then_some(())
            .ok_or_else(|| "The user stopped this turn".into())
    }

    fn list(&self, cx: &App) -> String {
        let snapshot = self.file_panel().read(cx).snapshot();
        let paths = report::tree_paths(&snapshot);
        let path_of = |id: usize| {
            paths
                .iter()
                .find(|(node, _, _)| *node == id)
                .map(|(_, path, _)| path.clone())
                .unwrap_or_else(|| format!("{UNTITLED}{id}"))
        };
        let tabs = self.tab_manager().read(cx);
        let open: Vec<Value> = tabs
            .open_requests()
            .into_iter()
            .map(|(id, view)| {
                json!({"path": path_of(id), "unsaved_changes": view.read(cx).is_dirty()})
            })
            .collect();
        let requests: Vec<Value> = paths
            .iter()
            .filter(|(_, _, is_file)| *is_file)
            .map(|(id, path, _)| {
                let method = snapshot.nodes.get(id).map(|node| node.method.as_str());
                json!({"path": path, "method": method})
            })
            .collect();
        let folders: Vec<&String> = paths
            .iter()
            .filter(|(_, _, is_file)| !is_file)
            .map(|(_, path, _)| path)
            .collect();
        json!({
            "workspace": snapshot.workspace_name,
            "tab_the_user_sees": tabs.active_request_id(cx).map(path_of),
            "open_tabs": open,
            "requests": requests,
            "folders": folders,
            "environments": report::environments(),
            "active_environment": fs::env::read_active(),
            "variables": fs::variables::names(),
        })
        .to_string()
    }

    pub(super) fn locate(&self, path: Option<&str>, cx: &App) -> Result<usize, String> {
        let tabs = self.tab_manager().read(cx);
        let Some(path) = path else {
            return self
                .target()
                .filter(|id| tabs.request_tab(*id, cx).is_some())
                .or_else(|| tabs.shown_request_id(cx))
                .ok_or_else(|| "No request is open. Pass a path from list_requests".into());
        };
        let wanted = path.trim_matches('/').trim_end_matches(".json");
        let untitled = wanted
            .strip_prefix(UNTITLED)
            .and_then(|id| id.parse().ok())
            .filter(|id| tabs.request_tab(*id, cx).is_some());
        if let Some(id) = untitled {
            return Ok(id);
        }
        self.locate_file(wanted, cx)
    }

    fn locate_file(&self, path: &str, cx: &App) -> Result<usize, String> {
        let wanted = path.trim_matches('/').trim_end_matches(".json");
        report::tree_paths(&self.file_panel().read(cx).snapshot())
            .into_iter()
            .find(|(_, path, is_file)| *is_file && path == wanted)
            .map(|(id, _, _)| id)
            .ok_or_else(|| format!("There is no request at {path}"))
    }

    pub(super) fn bring_up(
        &mut self,
        path: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Entity<RequestPlayground>, String> {
        let id = self.locate(path, cx)?;
        self.show_request(id, window, cx)
    }

    fn show_request(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Entity<RequestPlayground>, String> {
        let tabs = self.tab_manager().clone();
        if tabs.read(cx).request_tab(id, cx).is_none() {
            let node = self
                .file_panel()
                .read(cx)
                .snapshot()
                .nodes
                .get(&id)
                .cloned()
                .ok_or("That request no longer exists")?;
            tabs.update(cx, |tabs, cx| {
                tabs.mount_request_file(id, node.name, node.path, node.method, window, cx)
            })
            .map_err(|err| err.to_string())?;
        }
        self.aim(id, window, cx);
        let playground = tabs
            .read(cx)
            .request_tab(id, cx)
            .ok_or("The tab could not be opened")?;
        let icon = self.agent().icon.clone();
        playground.update(cx, |playground, cx| {
            playground.agent_mark_mut().show(icon);
            cx.notify();
        });
        Ok(playground)
    }

    fn open_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Reply {
        let focused = window.focused(cx);
        let id = self
            .tab_manager()
            .clone()
            .update(cx, |tabs, cx| tabs.open_untitled_request(window, cx));
        self.show_request(id, window, cx)?;
        if let Some(focused) = focused {
            focused.focus(window, cx);
        }
        Ok(json!({"path": format!("{UNTITLED}{id}"), "saved": false}).to_string())
    }

    fn create(
        &mut self,
        create: CreateRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        let name = plain_name(create.name.trim().trim_end_matches(".json"))?;
        let folder = self.locate_folder(create.folder.as_deref(), cx)?;
        let id = self
            .file_panel()
            .clone()
            .update(cx, |files, cx| files.create_file(folder, &name, cx))
            .map_err(|err| err.to_string())?;
        let playground = self.show_request(id, window, cx)?;
        Ok(describe(&playground, cx))
    }

    fn create_folder(&mut self, create: CreateFolder, cx: &mut Context<Self>) -> Reply {
        let name = plain_name(create.name.trim())?;
        let parent = self.locate_folder(create.folder.as_deref(), cx)?;
        self.file_panel()
            .clone()
            .update(cx, |files, cx| files.create_folder(parent, &name, cx))
            .map(|_| format!("Created the folder {name}"))
            .map_err(|err| err.to_string())
    }

    fn locate_item(&self, path: &str, cx: &App) -> Result<usize, String> {
        let wanted = path.trim_matches('/');
        if wanted.is_empty() {
            return Err("Pass a request or folder inside the workspace, not the workspace itself".into());
        }
        self.locate_file(wanted, cx)
            .or_else(|_| self.locate_folder(Some(wanted), cx))
            .map_err(|_| format!("There is no request or folder at {wanted}"))
    }

    fn move_item(&mut self, item: MoveItem, cx: &mut Context<Self>) -> Reply {
        let id = self.locate_item(&item.path, cx)?;
        let folder = self.locate_folder(item.folder.as_deref(), cx)?;
        let place = match item.folder.as_deref().map(|folder| folder.trim_matches('/')) {
            None | Some("") => "the workspace root".to_string(),
            Some(folder) => folder.to_string(),
        };
        let moved = self
            .file_panel()
            .clone()
            .update(cx, |files, cx| files.move_node(id, folder, cx))
            .map_err(|err| refusal(err, &item.path, &place))?;
        Ok(if moved {
            format!("Moved {} into {place}", item.path)
        } else {
            format!("{} is already in {place}", item.path)
        })
    }

    fn rename_item(&mut self, item: RenameItem, cx: &mut Context<Self>) -> Reply {
        let id = self.locate_item(&item.path, cx)?;
        let name = plain_name(item.name.trim())?;
        self.file_panel()
            .clone()
            .update(cx, |files, cx| files.rename_node(id, &name, cx))
            .map(|()| format!("Renamed {} to {name}", item.path))
            .map_err(|err| refusal(err, &name, "that folder"))
    }

    pub(super) fn locate_folder(&self, path: Option<&str>, cx: &App) -> Result<usize, String> {
        let snapshot = self.file_panel().read(cx).snapshot();
        match path.map(|path| path.trim_matches('/')) {
            None | Some("") => snapshot.root_id,
            Some(folder) => report::tree_paths(&snapshot)
                .into_iter()
                .find(|(_, path, is_file)| !is_file && path == folder)
                .map(|(id, _, _)| id),
        }
        .ok_or_else(|| "That folder does not exist. create_folder can make it".into())
    }

    fn contents_of(&self, folder: &str, cx: &App) -> FolderContents {
        let inside = format!("{folder}/");
        let (requests, folders): (Vec<_>, Vec<_>) =
            report::tree_paths(&self.file_panel().read(cx).snapshot())
                .into_iter()
                .filter(|(_, path, _)| path.starts_with(&inside))
                .partition(|(_, _, is_file)| *is_file);
        let requests: Vec<usize> = requests.into_iter().map(|(id, _, _)| id).collect();
        let tabs = self.tab_manager().read(cx);
        let unsaved = requests
            .iter()
            .filter_map(|id| tabs.request_tab(*id, cx))
            .filter(|request| request.read(cx).is_dirty())
            .count();
        FolderContents {
            requests,
            folders: folders.len(),
            unsaved,
        }
    }

    fn switch_environment(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        if !report::environments().iter().any(|known| known == name) {
            return Err(format!("There is no environment called {name}"));
        }
        if !save_report::saved(fs::env::save_active(name), cx) {
            return Err("The environment could not be switched".into());
        }
        self.environments()
            .clone()
            .update(cx, |panel, cx| panel.refresh(cx));
        window.refresh();
        let switched = json!({
            "active_environment": name,
            "variables": fs::variables::names(),
        });
        Ok(switched.to_string())
    }
}

fn refusal(err: std::io::Error, name: &str, place: &str) -> String {
    if err.kind() == std::io::ErrorKind::AlreadyExists {
        format!("Something called {name} already exists in {place}")
    } else {
        err.to_string()
    }
}

fn plain_name(name: &str) -> Result<String, String> {
    let is_plain = !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains(|letter: char| letter.is_control() || "/\\:*?\"<>|".contains(letter));
    is_plain
        .then(|| name.to_string())
        .ok_or_else(|| "The name cannot be empty, start or end with a dot, or contain / \\ : * ? \" < > |".into())
}
