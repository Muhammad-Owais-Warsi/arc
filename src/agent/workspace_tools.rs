use gpui_kit::*;
use serde_json::{Value, json};

use super::bridge::{Reply, credentials};
use super::panel_model::AgentPanel;
use super::redact::shown;
use super::tools::{FolderAuth, WorkspaceName};
use crate::actions::arc::{NewWorkspace, SwitchWorkspace};
use crate::auth::Credentials;
use crate::file_panel::FilePanel;
use crate::fs;
use crate::fs::folder::FolderFile;

const UNSAVED_NOTE: &str = "If tabs have unsaved changes, Arc asks the user first, so it may take a moment or not happen";

pub(super) fn list_workspaces() -> Reply {
    let open = fs::workspace::read().map(|(name, _)| name);
    let names: Vec<String> = FilePanel::list_workspace_dirs()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    Ok(json!({ "open": open, "workspaces": names }).to_string())
}

pub(super) fn switch_workspace(name: WorkspaceName, window: &mut Window, cx: &mut App) -> Reply {
    let name = name.name.trim().to_string();
    let known = FilePanel::list_workspace_dirs()
        .into_iter()
        .any(|(known, _)| known == name);
    if !known {
        return Err(format!("There is no workspace called {name}. list_workspaces shows them"));
    }
    if fs::workspace::read().is_some_and(|(open, _)| open == name) {
        return Ok(format!("{name} is already open"));
    }
    window.dispatch_action(Box::new(SwitchWorkspace(name.clone())), cx);
    Ok(format!("Opening the workspace {name}. {UNSAVED_NOTE}"))
}

pub(super) fn create_workspace(name: WorkspaceName, window: &mut Window, cx: &mut App) -> Reply {
    let name = fs::file_name::clean(&name.name)?;
    let taken = FilePanel::list_workspace_dirs()
        .into_iter()
        .any(|(known, _)| known.eq_ignore_ascii_case(&name));
    if taken {
        return Err(format!("There is already a workspace called {name}"));
    }
    window.dispatch_action(Box::new(NewWorkspace(name.clone())), cx);
    Ok(format!("Creating and opening the workspace {name}. {UNSAVED_NOTE}"))
}

pub(super) fn folder_auth(
    panel: &mut AgentPanel,
    change: FolderAuth,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let id = panel.locate_folder(change.folder.as_deref(), cx)?;
    let node = panel
        .file_panel()
        .read(cx)
        .snapshot()
        .nodes
        .get(&id)
        .cloned()
        .ok_or("That folder no longer exists")?;
    let folder = std::path::PathBuf::from(&node.path);
    let current = fs::folder::read(&folder).auth;
    let Some(edit) = change.auth else {
        return Ok(described(&node.name, &current).to_string());
    };
    let auth = credentials(edit, &current);
    fs::folder::write(&folder, &FolderFile { auth: auth.clone(), ..fs::folder::read(&folder) })
        .map_err(|err| format!("Arc couldn't save the folder settings: {err}"))?;
    let focused = window.focused(cx);
    panel.tab_manager().clone().update(cx, |tabs, cx| {
        tabs.show_folder_auth(node.path.clone(), node.name.clone(), window, cx)
    });
    if let Some(focused) = focused {
        focused.focus(window, cx);
    }
    Ok(described(&node.name, &auth).to_string())
}

fn described(folder: &str, auth: &Credentials) -> Value {
    let mut auth = serde_json::to_value(auth).unwrap_or_default();
    for field in ["password", "token", "value"] {
        if let Some(value) = auth.get_mut(field) {
            *value = json!(shown("password", value.as_str().unwrap_or_default()));
        }
    }
    json!({ "folder": folder, "auth": auth })
}
