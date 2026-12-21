use schemars::JsonSchema;
use serde::Deserialize;

use super::tools::AuthEdit;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportFormat {
    Html,
    Json,
    Csv,
    Summary,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveStressReport {
    #[schemars(description = "Request path whose stress test to save. Defaults to the open stress test")]
    pub path: Option<String>,
    #[schemars(description = "html is a report to open in a browser, json and csv hold every request, summary returns short text and saves nothing")]
    pub format: ReportFormat,
    #[schemars(description = "Full path of the file to write, only when the user named one. Leave it out and Arc asks the user where to save")]
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveResponse {
    #[schemars(description = "Request path from list_requests. Defaults to the request you last used")]
    pub path: Option<String>,
    #[schemars(description = "Full path of the file to write, only when the user named one. Leave it out and Arc asks the user where to save")]
    pub file: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodeLanguage {
    Curl,
    Fetch,
    Axios,
    Python,
    Rust,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCode {
    #[schemars(description = "Request path from list_requests. Defaults to the request you last used")]
    pub path: Option<String>,
    pub language: CodeLanguage,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateEnvironment {
    pub name: String,
    #[schemars(description = "Copy the variables of this environment")]
    pub copy_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameEnvironment {
    pub name: String,
    pub new_name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentName {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub key: String,
    #[schemars(description = "Send <hidden by Arc> back unchanged to keep a secret value")]
    pub value: String,
    #[schemars(description = "Defaults to true for a new variable and to the current state for an existing one")]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetVariables {
    #[schemars(description = "Environment name. Defaults to the active environment")]
    pub environment: Option<String>,
    #[schemars(description = "Variables to add or change. Others are kept")]
    #[serde(default)]
    pub set: Vec<Variable>,
    #[schemars(description = "Names of variables to remove")]
    #[serde(default)]
    pub remove: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceName {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderAuth {
    #[schemars(description = "Folder path from list_requests. Leave it out for the workspace itself")]
    pub folder: Option<String>,
    #[schemars(description = "New auth for every request inside that inherits it. Leave it out to read the current auth")]
    pub auth: Option<AuthEdit>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TabNumber {
    #[schemars(description = "Tab number from list_tabs")]
    pub tab: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceChoice {
    Light,
    Dark,
    System,
}
