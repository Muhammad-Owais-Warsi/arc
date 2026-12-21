use gpui_kit::*;
use serde_json::{Value, json};

use super::bridge::Reply;
use super::panel_model::AgentPanel;
use super::tools::TabNumber;

pub(super) fn list_tabs(panel: &AgentPanel, window: &mut Window, cx: &mut App) -> Reply {
    let tabs = panel.tab_manager().clone().update(cx, |tabs, cx| tabs.open_tabs(window, cx));
    let listed: Vec<Value> = tabs
        .iter()
        .enumerate()
        .map(|(ix, tab)| {
            json!({
                "tab": ix + 1,
                "name": tab.label.to_string(),
                "in_front": tab.in_front,
                "unsaved_changes": tab.unsaved,
            })
        })
        .collect();
    Ok(json!({ "tabs": listed }).to_string())
}

pub(super) fn close_tab(panel: &AgentPanel, number: TabNumber, window: &mut Window, cx: &mut App) -> Reply {
    let tabs = panel.tab_manager().clone();
    let open = tabs.update(cx, |tabs, cx| tabs.open_tabs(window, cx));
    let tab = number
        .tab
        .checked_sub(1)
        .and_then(|ix| open.get(ix))
        .ok_or_else(|| format!("There is no tab {}. list_tabs numbers them from 1", number.tab))?;
    let (label, unsaved, id) = (tab.label.to_string(), tab.unsaved, tab.panel);
    crate::tab_manager::model::TabManager::close_tab(&tabs, id, window, cx);
    if unsaved {
        Ok(format!("{label} has unsaved changes, so Arc asked the user whether to save before closing"))
    } else {
        Ok(format!("Closed {label}"))
    }
}

pub(super) fn reopen_closed_tab(panel: &AgentPanel, window: &mut Window, cx: &mut App) -> Reply {
    let tabs = panel.tab_manager().clone();
    let before = tabs.update(cx, |tabs, cx| tabs.open_tabs(window, cx)).len();
    tabs.update(cx, |tabs, cx| tabs.reopen_closed_tab(window, cx));
    if tabs.update(cx, |tabs, cx| tabs.open_tabs(window, cx)).len() == before {
        return Err("There is no closed request tab to reopen".into());
    }
    Ok("Reopened the last closed request tab".into())
}
