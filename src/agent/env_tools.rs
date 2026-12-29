use gpui_kit::*;
use serde_json::{Value, json};

use super::bridge::{Reply, confirm, on_panel};
use super::panel_model::AgentPanel;
use super::redact::{HIDDEN, restore, shown};
use super::tools::{CreateEnvironment, RenameEnvironment, SetVariables};
use crate::env::Environment;
use crate::env::save_report;
use crate::fs;
use crate::fs::request::KeyValue;
use crate::fs::variable::{ALL_ENVIRONMENTS, Variable as ScopedRow};

pub const HIDDEN_VALUES: &str = "Variable values are hidden from agents. The user can let agents read them in Settings, Agents, Let Agents Read Variable Values. You may suggest it when a value matters, but only the user can turn it on.";

pub(super) fn list_environments(cx: &App) -> Reply {
    let active = fs::env::read_active();
    let environments: Vec<Value> = all()
        .iter()
        .map(|environment| described(environment, environment.name == active, cx))
        .collect();
    Ok(with_note(json!({ "active": active, "environments": environments }), cx).to_string())
}

pub fn reads_values(cx: &App) -> bool {
    crate::settings::AppSettings::global(cx).agent.read_variable_values
}

fn for_agent(name: &str, value: &str, secret: bool, cx: &App) -> String {
    match (value.is_empty(), secret || !reads_values(cx)) {
        (true, _) => String::new(),
        (false, true) => HIDDEN.to_string(),
        (false, false) => shown(name, value),
    }
}

fn with_note(mut reply: Value, cx: &App) -> Value {
    if !reads_values(cx) {
        reply["values"] = json!(HIDDEN_VALUES);
    }
    reply
}

pub(super) fn create_environment(
    panel: &mut AgentPanel,
    create: CreateEnvironment,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let name = plain(&create.name)?;
    if find(&name).is_some() {
        return Err(format!("There is already an environment called {name}"));
    }
    match create.copy_from.as_deref() {
        Some(source) => {
            find(source).ok_or_else(|| format!("There is no environment called {source}"))?;
            store(fs::variables::clone(source, &name), cx)?;
            reload_tabs(panel, window, cx);
        }
        None => store(fs::env::add(&name), cx)?,
    }
    refresh(panel, cx);
    Ok(format!("Created the environment {name}"))
}

pub(super) fn rename_environment(
    panel: &mut AgentPanel,
    rename: RenameEnvironment,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let new_name = plain(&rename.new_name)?;
    find(&rename.name).ok_or_else(|| format!("There is no environment called {}", rename.name))?;
    if find(&new_name).is_some() {
        return Err(format!("There is already an environment called {new_name}"));
    }
    store(fs::variables::rename(&rename.name, &new_name), cx)?;
    reload_tabs(panel, window, cx);
    refresh(panel, cx);
    Ok(format!("Renamed {} to {new_name}", rename.name))
}

pub(super) async fn delete_environment(
    panel: &WeakEntity<AgentPanel>,
    name: String,
    cx: &mut AsyncWindowContext,
) -> Reply {
    find(&name).ok_or_else(|| format!("There is no environment called {name}"))?;
    let detail = format!("{name}\n{}", fs::variables::usage(&name).note());
    confirm(panel, "Delete this environment?".into(), detail, cx).await?;
    on_panel(panel, cx, |panel, window, cx| {
        store(fs::variables::delete(&name), cx)?;
        reload_tabs(panel, window, cx);
        refresh(panel, cx);
        Ok(format!("Deleted the environment {name}"))
    })
}

pub(super) fn set_variables(
    panel: &mut AgentPanel,
    set: SetVariables,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    if set.folder.is_some() {
        return set_folder_variables(panel, set, window, cx);
    }
    let name = set.environment.clone().unwrap_or_else(fs::env::read_active);
    let mut environment = find(&name).ok_or_else(|| format!("There is no environment called {name}"))?;
    for variable in set.set {
        let key = variable.key.trim().to_string();
        if key.is_empty() {
            return Err("A variable needs a name".into());
        }
        match environment.variables.iter_mut().find(|kept| kept.key == key) {
            Some(kept) => {
                let mut value = variable.value;
                restore(&mut value, Some(&kept.value));
                kept.value = value;
                kept.active = variable.enabled.unwrap_or(kept.active);
            }
            None if variable.value.contains(HIDDEN) => {
                return Err(format!("{key} is new, so it needs a real value"));
            }
            None => environment.variables.push(KeyValue {
                key,
                value: variable.value,
                active: variable.enabled.unwrap_or(true),
            }),
        }
    }
    let missing: Vec<&String> = set
        .remove
        .iter()
        .filter(|key| !environment.variables.iter().any(|kept| &kept.key == *key))
        .collect();
    if !missing.is_empty() {
        return Err(format!("{name} has no variable called {}", missing[0]));
    }
    environment
        .variables
        .retain(|kept| !set.remove.contains(&kept.key));
    store(fs::env::set_variables(&name, environment.variables.clone()), cx)?;
    reload_tabs(panel, window, cx);
    if panel.is_following() {
        show(panel, window, cx);
    }
    refresh(panel, cx);
    let active = fs::env::read_active() == name;
    Ok(with_note(described(&environment, active, cx), cx).to_string())
}

fn described(environment: &Environment, active: bool, cx: &App) -> Value {
    let variables: Vec<Value> = environment
        .variables
        .iter()
        .map(|variable| {
            json!({
                "key": variable.key,
                "value": for_agent(&variable.key, &variable.value, false, cx),
                "enabled": variable.active,
            })
        })
        .collect();
    json!({ "name": environment.name, "active": active, "variables": variables })
}

fn all() -> Vec<Environment> {
    serde_json::from_str(&fs::env::read_environments()).unwrap_or_default()
}

fn find(name: &str) -> Option<Environment> {
    if fs::env::is_all(name) {
        return Some(Environment {
            name: ALL_ENVIRONMENTS.to_string(),
            variables: fs::env::read_shared(),
        });
    }
    all().into_iter().find(|environment| environment.name == name)
}

pub(super) fn find_variable(name: &str, cx: &App) -> Reply {
    let wanted = name.trim().to_lowercase();
    let found: Vec<Value> = fs::variables::sightings()
        .into_iter()
        .filter(|sighting| sighting.variable.key.to_lowercase().contains(&wanted))
        .map(|sighting| {
            let variable = &sighting.variable;
            let value = for_agent(&variable.key, &variable.value, variable.secret, cx);
            let kind = match sighting.spot {
                fs::variables::Spot::Workspace => "workspace",
                fs::variables::Spot::Folder(_) => "folder",
                fs::variables::Spot::Request(_) => "request",
            };
            json!({
                "key": variable.key,
                "value": value,
                "on": variable.active,
                "in": kind,
                "place": sighting.place,
                "environment": variable.environment_label(),
            })
        })
        .collect();
    Ok(with_note(json!({ "active_environment": fs::env::read_active(), "found": found }), cx).to_string())
}

pub(super) fn list_variables(panel: &AgentPanel, path: Option<&str>, cx: &App) -> Reply {
    let id = panel.locate(path, cx)?;
    let tabs = panel.tab_manager().read(cx);
    let file = panel
        .file_panel()
        .read(cx)
        .snapshot()
        .nodes
        .get(&id)
        .map(|node| std::path::PathBuf::from(&node.path));
    let own = match tabs.request_tab(id, cx) {
        Some(request) => request.read(cx).current_content(cx).variables,
        None => file
            .as_deref()
            .map(|file| fs::request::load(file).variables)
            .unwrap_or_default(),
    };
    let scope = fs::variables::scope_for(file.as_deref(), &own);
    let variables: Vec<Value> = scope
        .names()
        .into_iter()
        .filter_map(|name| {
            let found = scope.get(&name)?;
            let value = for_agent(&name, &found.value, found.secret, cx);
            Some(json!({
                "key": name,
                "value": value,
                "from": found.place.label(),
                "environment": if found.environment.is_empty() { ALL_ENVIRONMENTS } else { found.environment.as_str() },
            }))
        })
        .collect();
    Ok(with_note(json!({ "active_environment": fs::env::read_active(), "variables": variables }), cx).to_string())
}

fn set_folder_variables(
    panel: &mut AgentPanel,
    set: SetVariables,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let id = panel.locate_folder(set.folder.as_deref(), cx)?;
    let node = panel
        .file_panel()
        .read(cx)
        .snapshot()
        .nodes
        .get(&id)
        .cloned()
        .ok_or("That folder no longer exists")?;
    let folder = std::path::PathBuf::from(&node.path);
    let environment = fs::variable::tag(set.environment.as_deref().unwrap_or(ALL_ENVIRONMENTS));
    if !environment.is_empty() && find(&environment).is_none() {
        return Err(format!("There is no environment called {environment}"));
    }
    let mut saved = fs::folder::read(&folder);
    for variable in set.set {
        let key = variable.key.trim().to_string();
        if key.is_empty() {
            return Err("A variable needs a name".into());
        }
        let kept = saved
            .variables
            .iter_mut()
            .find(|kept| kept.key == key && kept.environment == environment);
        match kept {
            Some(kept) => {
                let mut value = variable.value;
                restore(&mut value, Some(&kept.value));
                kept.value = value;
                kept.active = variable.enabled.unwrap_or(kept.active);
                kept.secret = variable.secret.unwrap_or(kept.secret);
            }
            None if variable.value.contains(HIDDEN) => {
                return Err(format!("{key} is new, so it needs a real value"));
            }
            None => saved.variables.push(ScopedRow {
                key,
                value: variable.value,
                active: variable.enabled.unwrap_or(true),
                environment: environment.clone(),
                secret: variable.secret.unwrap_or(false),
            }),
        }
    }
    let missing = set.remove.iter().find(|key| {
        !saved
            .variables
            .iter()
            .any(|kept| &kept.key == *key && kept.environment == environment)
    });
    if let Some(key) = missing {
        return Err(format!("{} has no variable called {key} for that environment", node.name));
    }
    saved
        .variables
        .retain(|kept| !(set.remove.contains(&kept.key) && kept.environment == environment));
    fs::folder::write(&folder, &saved).map_err(|err| format!("Arc couldn't save the folder: {err}"))?;
    let focused = window.focused(cx);
    panel.tab_manager().clone().update(cx, |tabs, cx| {
        tabs.show_folder_auth(node.path.clone(), node.name.clone(), window, cx)
    });
    if let Some(focused) = focused {
        focused.focus(window, cx);
    }
    let variables: Vec<Value> = saved
        .variables
        .iter()
        .map(|variable| {
            json!({
                "key": variable.key,
                "value": for_agent(&variable.key, &variable.value, variable.secret, cx),
                "environment": variable.environment_label(),
                "enabled": variable.active,
            })
        })
        .collect();
    Ok(with_note(json!({ "folder": node.name, "variables": variables }), cx).to_string())
}

fn plain(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("An environment needs a name".into());
    }
    Ok(name.to_string())
}

fn store(result: std::io::Result<Option<std::path::PathBuf>>, cx: &mut App) -> Result<(), String> {
    match result {
        Err(err) => Err(format!("Arc couldn't save the environments: {err}")),
        saved => {
            save_report::saved(saved, cx);
            Ok(())
        }
    }
}

fn show(panel: &AgentPanel, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    panel
        .tab_manager()
        .clone()
        .update(cx, |tabs, cx| tabs.open_workspace_page(window, cx));
    if let Some(focused) = focused {
        focused.focus(window, cx);
    }
    refresh(panel, cx);
}

fn refresh(panel: &AgentPanel, cx: &mut App) {
    panel
        .environments()
        .clone()
        .update(cx, |environments, cx| environments.refresh(cx));
}

fn reload_tabs(panel: &AgentPanel, window: &mut Window, cx: &mut App) {
    panel
        .tab_manager()
        .clone()
        .update(cx, |tabs, cx| tabs.reload_variables(window, cx));
}
