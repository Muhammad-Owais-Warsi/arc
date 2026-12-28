mod account;
mod agent_installs;
mod approval;
mod ask;
mod attachment;
mod autonomy;
mod bridge;
mod catalog;
mod composing;
mod connection;
mod cookie_tools;
mod keymap_tools;
mod env_tools;
mod git_tools;
mod output_tools;
mod tab_tools;
mod hidden;
mod history;
mod install;
mod launch;
mod layout;
mod login;
mod mention;
mod message;
mod package_size;
mod panel_model;
mod picker;
mod preview;
mod process;
#[cfg(windows)]
mod process_tree;
mod progress;
mod providers;
mod redact;
mod registry;
mod registry_page;
mod report;
mod session;
mod settings_tool;
mod setup;
mod signed_in;
mod starter_agents;
mod store;
mod stress_tests;
mod terminal;
mod thread;
mod thread_index;
mod title_edit;
mod titles;
mod tool_inputs;
mod tool_label;
mod workspace_tools;
mod tool_server;
mod tools;
mod view;
mod wire;

pub use history::{PastThread, Period};

pub fn secret_hider(
    content: &crate::fs::request::RequestFileContent,
    path: Option<&std::path::Path>,
) -> impl Fn(&str) -> String + use<> {
    let masks = bridge::masks_for(content, path);
    move |text| redact::mask(text, &masks)
}
pub use panel_model::{AgentPanel, AgentPanelEvent};
pub use registry_page::RegistryPage;
pub use starter_agents::StarterAgents;
pub use store::{AgentStore, can_delete};
pub use title_edit::{TitleEdit, title_field};
pub use view::parts::{icon_button, icon_button_with, tinted, working_dots};
pub use wire::ChoiceKind;
