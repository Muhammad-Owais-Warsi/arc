use std::collections::HashSet;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Canceled,
}

impl ToolStatus {
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Canceled)
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "pending" => Some(Self::Pending),
            "in_progress" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Canceled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolPatch {
    pub id: String,
    pub title: Option<String>,
    pub status: Option<ToolStatus>,
    pub input: Option<Value>,
    pub output: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanStep {
    pub text: String,
    pub done: bool,
    pub running: bool,
}

const OUTSIDE_INPUTS: &[&str] = &[
    "command", "commands", "fileName", "filePath", "file_path", "diff",
];
const MODE: &str = "mode";
const MODEL: &str = "model";

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigChoice {
    pub value: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigOption {
    pub id: String,
    pub category: Option<String>,
    pub name: String,
    pub current: String,
    pub choices: Vec<ConfigChoice>,
}

impl ConfigOption {
    pub fn current_name(&self) -> &str {
        self.choices
            .iter()
            .find(|choice| choice.value == self.current)
            .map(|choice| choice.name.as_str())
            .unwrap_or(&self.current)
    }

    fn kind(&self) -> &str {
        self.category.as_deref().unwrap_or(&self.id)
    }

    pub fn is_main(&self) -> bool {
        matches!(self.kind(), MODE | MODEL)
    }

    pub fn title(&self) -> Option<&str> {
        let title = self.name.trim();
        let is_said = self.kind() == MODEL
            || self
                .current_name()
                .to_lowercase()
                .contains(&title.to_lowercase());
        (!is_said).then_some(title)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub used: u64,
    pub size: u64,
    pub cost: Option<Cost>,
}

impl Usage {
    pub fn percent(&self) -> f32 {
        if self.size == 0 {
            return 0.;
        }
        (self.used as f32 / self.size as f32 * 100.).min(100.)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PromptPart {
    Text(String),
    Picture { mime: String, data: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Prompt { message: String, part: PromptPart },
    Message(String),
    Thought(String),
    Tool(ToolPatch),
    Plan(Vec<PlanStep>),
    Config(Vec<ConfigOption>),
    Title(String),
    Usage(Usage),
    Commands(Vec<SlashCommand>),
    Ignored,
}

impl Update {
    pub fn is_content(&self) -> bool {
        matches!(
            self,
            Self::Message(_) | Self::Thought(_) | Self::Tool(_) | Self::Plan(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    AllowOnce,
    AllowAlways,
    Reject,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub kind: ChoiceKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Permission {
    pub call: String,
    pub tool: String,
    pub reaches_outside: bool,
    pub title: String,
    pub detail: String,
    pub raw_input: Option<String>,
    pub choices: Vec<Choice>,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_string)
}

fn list<T>(value: Option<&Value>, parse: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(parse).collect())
        .unwrap_or_default()
}

pub fn parse_update(update: &Value) -> Update {
    let chunk = || update.get("content").and_then(|content| text(content, "text"));
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("user_message_chunk") => parse_prompt(update).unwrap_or(Update::Ignored),
        Some("agent_message_chunk") => chunk().map_or(Update::Ignored, Update::Message),
        Some("agent_thought_chunk") => chunk().map_or(Update::Ignored, Update::Thought),
        Some("tool_call" | "tool_call_update") => {
            parse_tool(update).map_or(Update::Ignored, Update::Tool)
        }
        Some("plan") => Update::Plan(list(update.get("entries"), parse_step)),
        Some("config_option_update") => Update::Config(parse_config(update)),
        Some("session_info_update") => text(update, "title").map_or(Update::Ignored, Update::Title),
        Some("usage_update") => parse_usage(update).map_or(Update::Ignored, Update::Usage),
        Some("available_commands_update") => {
            Update::Commands(list(update.get("availableCommands"), parse_command))
        }
        _ => Update::Ignored,
    }
}

fn parse_prompt(update: &Value) -> Option<Update> {
    let content = update.get("content")?;
    let part = match content.get("type").and_then(Value::as_str)? {
        "text" => PromptPart::Text(text(content, "text")?),
        "image" => PromptPart::Picture {
            mime: text(content, "mimeType")?,
            data: text(content, "data")?,
        },
        _ => return None,
    };
    Some(Update::Prompt {
        message: text(update, "messageId").unwrap_or_default(),
        part,
    })
}

fn parse_usage(update: &Value) -> Option<Usage> {
    Some(Usage {
        used: update.get("used")?.as_u64()?,
        size: update.get("size")?.as_u64()?,
        cost: update.get("cost").and_then(|cost| {
            Some(Cost {
                amount: cost.get("amount")?.as_f64()?,
                currency: text(cost, "currency")?,
            })
        }),
    })
}

fn parse_command(command: &Value) -> Option<SlashCommand> {
    Some(SlashCommand {
        name: text(command, "name")?,
        description: text(command, "description").unwrap_or_default(),
    })
}

fn parse_tool(update: &Value) -> Option<ToolPatch> {
    let output = list(update.get("content"), |item| {
        item.get("content").and_then(|content| text(content, "text"))
    });
    Some(ToolPatch {
        id: text(update, "toolCallId")?,
        title: text(update, "title"),
        status: text(update, "status").and_then(|status| ToolStatus::parse(&status)),
        input: update.get("rawInput").filter(|input| !is_blank(input)).cloned(),
        output: (!output.is_empty()).then(|| output.join("\n")),
    })
}

fn is_blank(input: &Value) -> bool {
    input.is_null() || input.as_object().is_some_and(|fields| fields.is_empty())
}

fn parse_step(entry: &Value) -> Option<PlanStep> {
    let status = text(entry, "status").unwrap_or_default();
    Some(PlanStep {
        text: text(entry, "content")?,
        done: status == "completed",
        running: status == "in_progress",
    })
}

pub fn parse_config(holder: &Value) -> Vec<ConfigOption> {
    list(holder.get("configOptions"), |option| {
        Some(ConfigOption {
            id: text(option, "id")?,
            category: text(option, "category"),
            name: text(option, "name")?,
            current: text(option, "currentValue")?,
            choices: without_repeats(parse_choices(option.get("options"))),
        })
    })
}

fn without_account(name: &str) -> &str {
    name.split_once(" / ")
        .map(|(_, model)| model)
        .filter(|model| model.contains('/'))
        .unwrap_or(name)
}

fn without_repeats(choices: Vec<ConfigChoice>) -> Vec<ConfigChoice> {
    let mut seen = HashSet::new();
    choices
        .into_iter()
        .filter(|choice| seen.insert(choice.value.clone()))
        .collect()
}

fn parse_choices(options: Option<&Value>) -> Vec<ConfigChoice> {
    options
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|option| match option.get("options") {
            Some(group) => parse_choices(Some(group)),
            None => text(option, "value")
                .zip(text(option, "name"))
                .map(|(value, name)| ConfigChoice {
                    value,
                    name: without_account(&name).to_string(),
                })
                .into_iter()
                .collect(),
        })
        .collect()
}

pub fn parse_permission(params: &Value) -> Permission {
    let call = params.get("toolCall").unwrap_or(&Value::Null);
    let title = match call.get("kind").and_then(Value::as_str) {
        Some("execute") => "Run a command on your computer?",
        Some("edit" | "delete" | "move") => "Change a file outside Arc?",
        Some("read" | "search") => "Read files outside Arc?",
        Some("fetch") => "Open a web page outside Arc?",
        _ => "Use a tool outside Arc?",
    };
    let input = call.get("rawInput").unwrap_or(&Value::Null);
    let detail = ["command", "filePath", "url"]
        .into_iter()
        .find_map(|key| text(input, key))
        .or_else(|| text(call, "title"))
        .unwrap_or_default();
    let choices = list(params.get("options"), |option| {
        let kind = match option.get("kind").and_then(Value::as_str)? {
            "allow_once" => ChoiceKind::AllowOnce,
            "allow_always" => ChoiceKind::AllowAlways,
            _ => ChoiceKind::Reject,
        };
        Some(Choice {
            id: text(option, "optionId")?,
            label: text(option, "name")?,
            kind,
        })
    });
    Permission {
        call: text(call, "toolCallId").unwrap_or_default(),
        tool: text(call, "title").unwrap_or_default(),
        reaches_outside: call.get("kind").and_then(Value::as_str) == Some("fetch")
            || OUTSIDE_INPUTS.iter().any(|key| input.get(key).is_some()),
        title: title.into(),
        detail,
        raw_input: (!is_blank(input))
            .then(|| serde_json::to_string_pretty(input).ok())
            .flatten(),
        choices,
    }
}
