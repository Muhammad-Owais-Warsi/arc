use gpui_kit::*;
use serde_json::json;

use super::bridge::Reply;
use super::panel_model::AgentPanel;
use super::tools::{ChangeLayout, ResponseSpot, ResponseTab, SideDock};
use crate::actions::arc::{
    DockAgentPanelLeft, DockAgentPanelRight, DockEnvPanelLeft, DockEnvPanelRight, DockResponseBottom, DockResponseRight, DockSidebarLeft,
    DockSidebarRight, ToggleEnvPanel, ToggleFilePanel,
};
use crate::settings::{AppSettings, ResponseDock, SidebarDock};
use crate::{ENV_PANEL_ID, FILE_PANEL_ID};

const RESPONSE_TABS: [&str; 3] = ["body", "headers", "cookies"];

pub(super) fn change_layout(
    panel: &mut AgentPanel,
    change: ChangeLayout,
    window: &mut Window,
    cx: &mut Context<AgentPanel>,
) -> Reply {
    let tabs = panel.tab_manager().clone();
    let shell = tabs.read(cx).shell().clone();
    let response = tabs.read(cx).active_response(cx);
    let wants_response = change.show_response.is_some() || change.response_tab.is_some();
    if wants_response && response.is_none() {
        return Err("Open a request first: the response panel belongs to a request tab".into());
    }

    let settings = AppSettings::global(cx).clone();
    let file_dock = change
        .file_panel_dock
        .map(sidebar_dock)
        .unwrap_or(settings.panel.file_panel.sidebar_dock);
    let env_dock = change
        .environment_panel_dock
        .map(sidebar_dock)
        .unwrap_or(settings.panel.env_panel.sidebar_dock);
    let agent_dock = change
        .agent_panel_dock
        .map(sidebar_dock)
        .unwrap_or(settings.panel.agent_panel.sidebar_dock);
    if let Some(dock) = change.agent_panel_dock {
        window.dispatch_action(
            match dock {
                SideDock::Left => Box::new(DockAgentPanelLeft),
                SideDock::Right => Box::new(DockAgentPanelRight),
            },
            cx,
        );
    }
    let response_dock = change
        .response_dock
        .map(response_dock)
        .unwrap_or(settings.playground.request_playground.response_dock);

    if let Some(dock) = change.file_panel_dock {
        window.dispatch_action(
            match dock {
                SideDock::Left => Box::new(DockSidebarLeft),
                SideDock::Right => Box::new(DockSidebarRight),
            },
            cx,
        );
    }
    if let Some(dock) = change.environment_panel_dock {
        window.dispatch_action(
            match dock {
                SideDock::Left => Box::new(DockEnvPanelLeft),
                SideDock::Right => Box::new(DockEnvPanelRight),
            },
            cx,
        );
    }
    if let Some(dock) = change.response_dock {
        window.dispatch_action(
            match dock {
                ResponseSpot::Bottom => Box::new(DockResponseBottom),
                ResponseSpot::Right => Box::new(DockResponseRight),
            },
            cx,
        );
    }

    let file_open = shell.read(cx).is_panel_open(FILE_PANEL_ID);
    let env_open = shell.read(cx).is_panel_open(ENV_PANEL_ID);
    let file_shown = change.show_file_panel.unwrap_or(file_open);
    let env_shown = change.show_environment_panel.unwrap_or(env_open);
    if file_shown != file_open {
        window.dispatch_action(Box::new(ToggleFilePanel), cx);
    }
    if env_shown != env_open {
        window.dispatch_action(Box::new(ToggleEnvPanel), cx);
    }

    let response_state = response.map(|response| {
        response.update(cx, |panel, cx| {
            if let Some(tab) = change.response_tab {
                panel.select_tab(tab_index(tab), cx);
                panel.set_shown(true, cx);
            }
            if let Some(show) = change.show_response {
                panel.set_shown(show, cx);
            }
            (panel.is_shown(), RESPONSE_TABS[panel.selected_tab().min(2)])
        })
    });
    tabs.update(cx, |tabs, cx| tabs.sync_response_aux(cx));
    window.refresh();

    let response_panel = match response_state {
        Some((shown, tab)) => json!({
            "shown": shown,
            "dock": response_name(response_dock),
            "tab": tab,
        }),
        None => json!({ "dock": response_name(response_dock), "note": "No request tab is active" }),
    };
    Ok(json!({
        "response_panel": response_panel,
        "file_panel": { "shown": file_shown, "dock": side_name(file_dock) },
        "environment_panel": { "shown": env_shown, "dock": side_name(env_dock) },
        "agent_panel": { "dock": side_name(agent_dock) },
    })
    .to_string())
}

fn sidebar_dock(dock: SideDock) -> SidebarDock {
    match dock {
        SideDock::Left => SidebarDock::Left,
        SideDock::Right => SidebarDock::Right,
    }
}

fn response_dock(spot: ResponseSpot) -> ResponseDock {
    match spot {
        ResponseSpot::Bottom => ResponseDock::Bottom,
        ResponseSpot::Right => ResponseDock::Right,
    }
}

fn side_name(dock: SidebarDock) -> &'static str {
    match dock {
        SidebarDock::Left => "left",
        SidebarDock::Right => "right",
    }
}

fn response_name(dock: ResponseDock) -> &'static str {
    match dock {
        ResponseDock::Bottom => "bottom",
        ResponseDock::Right => "right",
    }
}

fn tab_index(tab: ResponseTab) -> usize {
    match tab {
        ResponseTab::Body => 0,
        ResponseTab::Headers => 1,
        ResponseTab::Cookies => 2,
    }
}
