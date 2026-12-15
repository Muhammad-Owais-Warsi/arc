use crate::ui::IconName;

pub struct AgentCommand {
    pub name: &'static str,
    pub icon: IconName,
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub delete_thread: &'static [&'static str],
    pub env: &'static [(&'static str, &'static str)],
    pub login_hint: &'static str,
}

const OPENCODE_CONFIG: &str = r#"{"permission":{"*":"ask","arc_*":"allow"}}"#;

pub const OPENCODE: AgentCommand = AgentCommand {
    name: "OpenCode",
    icon: IconName::Opencode,
    program: "opencode",
    args: &["acp"],
    delete_thread: &["session", "delete"],
    env: &[("OPENCODE_CONFIG_CONTENT", OPENCODE_CONFIG)],
    login_hint: "Run `opencode auth login` in a terminal, then start a new thread.",
};
