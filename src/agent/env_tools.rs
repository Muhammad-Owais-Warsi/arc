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

pub(super) fn list_environments() -> Reply {
    let active = fs::env::read_active();
    let environments: Vec<Value> = all()
        .iter()
        .map(|environment| described(environment, environment.name == active))
        .collect();
    Ok(json!({ "active": active, "environments": environments }).to_string())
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
    let variables = match create.copy_from.as_deref() {
        Some(source) => find(source)
            .ok_or_else(|| format!("There is no environment called {source}"))?
            .variables,
        None => Vec::new(),
    };
    store(fs::env::set_variables(&name, variables), cx)?;
    show(panel, &name, window, cx);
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
    untouched(panel, &rename.name, cx)?;
    let was_open = close_tab(panel, &rename.name, window, cx);
    store(fs::env::rename(&rename.name, &new_name), cx)?;
    if was_open {
        show(panel, &new_name, window, cx);
    }
    refresh(panel, cx);
    Ok(format!("Renamed {} to {new_name}", rename.name))
}

pub(super) async fn delete_environment(
    panel: &WeakEntity<AgentPanel>,
    name: String,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let environment = find(&name).ok_or_else(|| format!("There is no environment called {name}"))?;
    let count = environment.variables.len();
    let detail = format!("{name}\n{count} variables will be deleted");
    confirm(panel, "Delete this environment?".into(), detail, cx).await?;
    on_panel(panel, cx, |panel, window, cx| {
        close_tab(panel, &name, window, cx);
        store(fs::env::delete(&name), cx)?;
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
    let name = set.environment.unwrap_or_else(fs::env::read_active);
    let mut environment = find(&name).ok_or_else(|| format!("There is no environment called {name}"))?;
    untouched(panel, &name, cx)?;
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
    let was_open = close_tab(panel, &name, window, cx);
    if was_open || panel.is_following() {
        show(panel, &name, window, cx);
    }
    refresh(panel, cx);
    let active = fs::env::read_active() == name;
    Ok(described(&environment, active).to_string())
}

fn described(environment: &Environment, active: bool) -> Value {
    let variables: Vec<Value> = environment
        .variables
        .iter()
        .map(|variable| {
            json!({
                "key": variable.key,
                "value": shown(&variable.key, &variable.value),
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
    all().into_iter().find(|environment| environment.name == name)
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

fn untouched(panel: &AgentPanel, name: &str, cx: &App) -> Result<(), String> {
    let tab = panel.tab_manager().read(cx).env_tab(name, cx);
    if tab.is_some_and(|tab| tab.read(cx).is_dirty()) {
        return Err(format!(
            "The user has unsaved changes in the {name} environment. Ask them to save or discard them first"
        ));
    }
    Ok(())
}

fn close_tab(panel: &AgentPanel, name: &str, window: &mut Window, cx: &mut App) -> bool {
    let tabs = panel.tab_manager().clone();
    let open = tabs.read(cx).env_tab(name, cx).is_some();
    if open {
        tabs.update(cx, |tabs, cx| tabs.close_env_tab_by_name(name, window, cx));
    }
    open
}

fn show(panel: &AgentPanel, name: &str, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    panel
        .tab_manager()
        .clone()
        .update(cx, |tabs, cx| tabs.open_env_tab(name.to_string(), window, cx));
    if let Some(focused) = focused {
        focused.focus(window, cx);
    }
    refresh(panel, cx);
}

fn refresh(panel: &AgentPanel, cx: &mut App) {
    panel
        .env_panel()
        .clone()
        .update(cx, |environments, cx| environments.refresh(cx));
}
