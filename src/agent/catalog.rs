use std::path::PathBuf;

use gpui_kit::SharedString;
use gpui_kit::component::Icon;

use super::account::Account;
use super::login::Login;
use crate::ui::IconName;

pub const NO_AGENT: &str = "";
const OPENCODE: &str = "opencode";
const COPILOT: &str = "github-copilot-cli";
pub const LOCAL_AGENTS: &[&str] = &[OPENCODE, COPILOT];
const OPENCODE_CONFIG: &str = r#"{"permission":{"*":"ask","arc_*":"allow"}}"#;

#[derive(Clone)]
pub struct Agent {
    pub id: SharedString,
    pub name: SharedString,
    pub icon: Icon,
}

impl Agent {
    pub fn nobody() -> Self {
        Self {
            id: NO_AGENT.into(),
            name: "Agent".into(),
            icon: Icon::new(IconName::Sparkle),
        }
    }
}

type Command = (&'static str, &'static [&'static str]);

pub struct Habits {
    pub name: Option<&'static str>,
    pub icon: Option<IconName>,
    pub local_program: Option<&'static str>,
    pub local_args: &'static [&'static str],
    pub delete_thread: Option<&'static [&'static str]>,
    pub env: &'static [(&'static str, &'static str)],
    pub logins: &'static [Command],
    pub logouts: &'static [Command],
    pub list_providers: Option<&'static [&'static str]>,
    pub saved_account: Option<SavedAccount>,
}

#[derive(Clone, Copy)]
pub struct SavedAccount {
    home_variable: &'static str,
    home_folder: &'static str,
    file: &'static str,
    name_pointer: &'static str,
    overriding_variables: &'static [&'static str],
}

impl SavedAccount {
    pub fn read(&self) -> Option<Account> {
        if self.overriding_variables.iter().any(|name| std::env::var_os(name).is_some()) {
            return None;
        }
        let home = std::env::var_os(self.home_variable)
            .map(PathBuf::from)
            .or_else(|| Some(dirs::home_dir()?.join(self.home_folder)))?;
        let text = std::fs::read_to_string(home.join(self.file)).ok()?;
        Account::from_settings(&text, self.name_pointer)
    }
}

const OPENCODE_HABITS: Habits = Habits {
    name: Some("OpenCode"),
    icon: Some(IconName::Opencode),
    local_program: Some("opencode"),
    local_args: &["acp"],
    delete_thread: Some(&["session", "delete"]),
    env: &[("OPENCODE_CONFIG_CONTENT", OPENCODE_CONFIG)],
    logins: &[("Connect Model Provider", &["auth", "login"])],
    logouts: &[("Disconnect Model Provider", &["auth", "logout"])],
    list_providers: Some(&["auth", "list"]),
    saved_account: None,
};

const COPILOT_HABITS: Habits = Habits {
    name: Some("GitHub Copilot"),
    local_program: Some("copilot"),
    local_args: &["--acp"],
    saved_account: Some(SavedAccount {
        home_variable: "COPILOT_HOME",
        home_folder: ".copilot",
        file: "config.json",
        name_pointer: "/lastLoggedInUser/login",
        overriding_variables: &["COPILOT_GITHUB_TOKEN", "GH_TOKEN", "GITHUB_TOKEN"],
    }),
    ..UNKNOWN_HABITS
};

const UNKNOWN_HABITS: Habits = Habits {
    name: None,
    icon: None,
    local_program: None,
    local_args: &[],
    delete_thread: None,
    env: &[],
    logins: &[],
    logouts: &[],
    list_providers: None,
    saved_account: None,
};

impl Habits {
    pub fn of(agent: &str) -> &'static Self {
        match agent {
            OPENCODE => &OPENCODE_HABITS,
            COPILOT => &COPILOT_HABITS,
            _ => &UNKNOWN_HABITS,
        }
    }

    pub fn logins(&self) -> Vec<Login> {
        self.in_terminal(self.logins)
    }

    pub fn logouts(&self) -> Vec<Login> {
        self.in_terminal(self.logouts)
    }

    fn in_terminal(&self, commands: &[Command]) -> Vec<Login> {
        let Some(program) = self.local_program else {
            return Vec::new();
        };
        commands
            .iter()
            .map(|(name, args)| Login::by_command(program, name, args))
            .collect()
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
