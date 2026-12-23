use std::collections::BTreeMap;

use gpui_kit::component::Side;
use gpui_kit::{App, Global};
use serde::{Deserialize, Serialize};

use crate::fs;
use crate::toast::{ToastRoot, ToastVariant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarDock {
    #[default]
    Left,
    Right,
}

impl SidebarDock {
    pub fn to_side(self) -> Side {
        match self {
            Self::Left => Side::Left,
            Self::Right => Side::Right,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSettings {
    pub name: String,
    pub mode: String,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            name: "One Dark".into(),
            mode: "system".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    pub family: String,
    pub buffer_family: String,
    pub size: f32,
    pub buffer_size: f32,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            family: crate::theme::UI_FONT.into(),
            buffer_family: crate::theme::MONO_FONT.into(),
            size: 18.0,
            buffer_size: 16.0,
        }
    }
}

pub const PANEL_WIDTH: f32 = 300.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FilePanelSettings {
    pub sidebar_dock: SidebarDock,
    pub default_width: f32,
}

impl Default for FilePanelSettings {
    fn default() -> Self {
        Self {
            sidebar_dock: SidebarDock::Left,
            default_width: PANEL_WIDTH,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvPanelSettings {
    pub sidebar_dock: SidebarDock,
    pub default_width: f32,
}

impl Default for EnvPanelSettings {
    fn default() -> Self {
        Self {
            sidebar_dock: SidebarDock::Right,
            default_width: PANEL_WIDTH,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GitPanelSettings {
    pub sidebar_dock: SidebarDock,
    pub default_width: f32,
}

impl Default for GitPanelSettings {
    fn default() -> Self {
        Self {
            sidebar_dock: SidebarDock::Left,
            default_width: PANEL_WIDTH,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPanelSettings {
    pub sidebar_dock: SidebarDock,
    pub default_width: f32,
}

impl Default for AgentPanelSettings {
    fn default() -> Self {
        Self {
            sidebar_dock: SidebarDock::Right,
            default_width: PANEL_WIDTH,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RequestPlaygroundSettings {
    pub save_on_close: bool,
    pub response_dock: ResponseDock,
}

impl Default for RequestPlaygroundSettings {
    fn default() -> Self {
        Self {
            save_on_close: true,
            response_dock: ResponseDock::Bottom,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponseDock {
    #[default]
    Bottom,
    Right,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSettings {
    #[serde(alias = "project_panel")]
    pub file_panel: FilePanelSettings,
    pub env_panel: EnvPanelSettings,
    pub git_panel: GitPanelSettings,
    pub agent_panel: AgentPanelSettings,
}

impl Default for PanelSettings {
    fn default() -> Self {
        Self {
            file_panel: FilePanelSettings::default(),
            env_panel: EnvPanelSettings::default(),
            git_panel: GitPanelSettings::default(),
            agent_panel: AgentPanelSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaygroundSettings {
    pub request_playground: RequestPlaygroundSettings,
}

impl Default for PlaygroundSettings {
    fn default() -> Self {
        Self {
            request_playground: RequestPlaygroundSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    pub favorite_models: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum AgentServer {
    Registry {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        default_config_options: BTreeMap<String, String>,
    },
    Custom {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        default_config_options: BTreeMap<String, String>,
    },
}

impl Default for AgentServer {
    fn default() -> Self {
        Self::Registry {
            default_config_options: BTreeMap::new(),
        }
    }
}

impl AgentServer {
    pub fn default_options(&self) -> &BTreeMap<String, String> {
        match self {
            Self::Registry {
                default_config_options,
            }
            | Self::Custom {
                default_config_options,
                ..
            } => default_config_options,
        }
    }

    pub fn set_default_options(&mut self, options: BTreeMap<String, String>) {
        match self {
            Self::Registry {
                default_config_options,
            }
            | Self::Custom {
                default_config_options,
                ..
            } => *default_config_options = options,
        }
    }
}

pub const AUTO_UPDATE_TITLE: &str = "Update Automatically";
pub const AUTO_UPDATE_DESCRIPTION: &str =
    "Arc downloads new versions in the background and asks you to restart to install them.";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub auto_update: bool,
    pub theme: ThemeSettings,
    pub font: FontSettings,
    pub panel: PanelSettings,
    pub playground: PlaygroundSettings,
    pub agent: AgentSettings,
    pub agent_servers: BTreeMap<String, AgentServer>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_update: true,
            theme: ThemeSettings::default(),
            font: FontSettings::default(),
            panel: PanelSettings::default(),
            playground: PlaygroundSettings::default(),
            agent: AgentSettings::default(),
            agent_servers: BTreeMap::new(),
        }
    }
}

impl Global for AppSettings {}

impl AppSettings {
    pub fn global(cx: &App) -> &AppSettings {
        cx.global::<AppSettings>()
    }

    pub fn global_mut(cx: &mut App) -> &mut AppSettings {
        cx.global_mut::<AppSettings>()
    }

    pub fn get() -> Self {
        Self::load().0
    }

    pub fn load() -> (Self, Option<String>) {
        let content = fs::settings::read();
        if content.trim().is_empty() {
            return (Self::default(), None);
        }
        match serde_json::from_str::<Self>(content.as_str()) {
            Ok(settings) => (settings, None),
            Err(err) => (Self::default(), Some(err.to_string())),
        }
    }

    pub fn save(cx: &mut App) {
        let content = serde_json::to_string_pretty(Self::global(cx)).unwrap_or_default();
        let result = fs::atomic::load_or_preserve(&fs::settings::path(), |existing| {
            (existing.trim().is_empty() || serde_json::from_str::<Self>(existing).is_ok())
                .then_some(())
        })
        .and_then(|_| fs::settings::write(&content));
        if let Err(err) = result {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not save settings".into(),
                err.to_string().into(),
            );
        }
    }
}
