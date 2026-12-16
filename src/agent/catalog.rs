use gpui_kit::SharedString;
use gpui_kit::component::Icon;

use crate::ui::IconName;

pub const DEFAULT_AGENT: &str = "opencode";
const COPILOT: &str = "github-copilot-cli";
pub const LOCAL_AGENTS: &[&str] = &[DEFAULT_AGENT, COPILOT];
const OPENCODE_CONFIG: &str = r#"{"permission":{"*":"ask","arc_*":"allow"}}"#;

#[derive(Clone)]
pub struct Agent {
    pub id: SharedString,
    pub name: SharedString,
    pub icon: Icon,
}

pub struct Habits {
    pub name: Option<&'static str>,
    pub icon: Option<IconName>,
    pub local_program: Option<&'static str>,
    pub local_args: &'static [&'static str],
    pub delete_thread: Option<&'static [&'static str]>,
    pub env: &'static [(&'static str, &'static str)],
}

const OPENCODE_HABITS: Habits = Habits {
    name: Some("OpenCode"),
    icon: Some(IconName::Opencode),
    local_program: Some("opencode"),
    local_args: &["acp"],
    delete_thread: Some(&["session", "delete"]),
    env: &[("OPENCODE_CONFIG_CONTENT", OPENCODE_CONFIG)],
};

const COPILOT_HABITS: Habits = Habits {
    name: Some("GitHub Copilot"),
    local_program: Some("copilot"),
    local_args: &["--acp"],
    ..UNKNOWN_HABITS
};

const UNKNOWN_HABITS: Habits = Habits {
    name: None,
    icon: None,
    local_program: None,
    local_args: &[],
    delete_thread: None,
    env: &[],
};

impl Habits {
    pub fn of(agent: &str) -> &'static Self {
        match agent {
            DEFAULT_AGENT => &OPENCODE_HABITS,
            COPILOT => &COPILOT_HABITS,
            _ => &UNKNOWN_HABITS,
        }
    }

    pub fn of_program(program: &str) -> &'static Self {
        let is_opencode = std::path::Path::new(program)
            .file_stem()
            .is_some_and(|stem| stem.eq_ignore_ascii_case("opencode"));
        if is_opencode {
            &OPENCODE_HABITS
        } else {
            &UNKNOWN_HABITS
        }
    }
}
