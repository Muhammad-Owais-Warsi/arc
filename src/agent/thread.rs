use std::cell::Cell;

use serde_json::Value;

use super::attachment::Attachment;
use super::message::Message;
use super::tools;
use super::wire::{
    ConfigOption, Permission, PlanStep, PromptPart, SlashCommand, ToolPatch, ToolStatus, Update,
    Usage,
};

const TITLE_CHARS: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub title: String,
    pub status: ToolStatus,
    pub input: Option<Value>,
    pub output: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    User(Message),
    Message(String),
    Thought(String),
    Tool(ToolCall),
    Failure(String),
}

pub struct Changed(Cell<Option<usize>>);

impl Default for Changed {
    fn default() -> Self {
        Self(Cell::new(Some(0)))
    }
}

impl Changed {
    fn touch(&self, entry: usize) {
        let from = self.0.get().map_or(entry, |from| from.min(entry));
        self.0.set(Some(from));
    }
}

#[derive(Default)]
pub struct Thread {
    pub entries: Vec<Entry>,
    pub plan: Vec<PlanStep>,
    pub config: Vec<ConfigOption>,
    pub usage: Option<Usage>,
    pub commands: Vec<SlashCommand>,
    pub title: Option<String>,
    pub working: bool,
    pub introduced: bool,
    replayed_prompt: Option<String>,
    changed: Changed,
}

impl Thread {
    pub fn take_changed(&self) -> Option<usize> {
        self.changed.0.take()
    }

    fn push(&mut self, entry: Entry) {
        self.changed.touch(self.entries.len().saturating_sub(1));
        self.entries.push(entry);
    }

    fn last_mut(&mut self) -> Option<&mut Entry> {
        self.changed.touch(self.entries.len().saturating_sub(1));
        self.entries.last_mut()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn ends_turn(&self, entry: usize) -> bool {
        if matches!(self.entries.get(entry), Some(Entry::User(_))) {
            return false;
        }
        match self.entries.get(entry + 1) {
            Some(next) => matches!(next, Entry::User(_)),
            None => !self.working,
        }
    }

    pub fn prompt_before(&self, entry: usize) -> Option<usize> {
        self.entries[..=entry]
            .iter()
            .rposition(|entry| matches!(entry, Entry::User(_)))
    }

    pub fn reply_text(&self, last: usize) -> String {
        let first = self.prompt_before(last).map_or(0, |prompt| prompt + 1);
        let messages: Vec<&str> = self.entries[first..=last]
            .iter()
            .filter_map(|entry| match entry {
                Entry::Message(text) => Some(text.trim()),
                _ => None,
            })
            .collect();
        messages.join("\n\n")
    }

    pub fn as_markdown(&self) -> String {
        let parts: Vec<String> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::User(prompt) => Some(format!("## User\n\n{}", prompt.text)),
                Entry::Message(text) => Some(format!("## Agent\n\n{}", text.trim())),
                _ => None,
            })
            .collect();
        parts.join("\n\n")
    }

    pub fn named(title: String) -> Self {
        Self {
            title: Some(title),
            ..Self::default()
        }
    }

    pub fn replay(&mut self, update: Update) {
        match update {
            Update::Prompt { message, part } => self.replay_prompt(message, part),
            update => self.apply(update),
        }
    }

    pub fn recognise_mentions(&mut self, known: &[Attachment]) {
        if let Some(Entry::User(prompt)) = self.last_mut() {
            prompt.recognise(known);
        }
    }

    fn replay_prompt(&mut self, message: String, part: PromptPart) {
        let attachment = match part {
            PromptPart::Text(text) if tools::is_instructions(&text) => {
                self.introduced = true;
                return;
            }
            PromptPart::Text(text) => {
                if self.replayed_prompt.as_ref() != Some(&message) {
                    self.push(Entry::User(text.as_str().into()));
                    self.replayed_prompt = Some(message);
                }
                return;
            }
            PromptPart::Picture { mime, data } => Attachment::from_encoded(&mime, &data),
        };
        if let (Some(Entry::User(prompt)), Some(attachment)) =
            (self.last_mut(), attachment)
        {
            prompt.show(attachment);
        }
    }

    pub fn begin_turn(&mut self, prompt: impl Into<Message>) {
        let prompt = prompt.into();
        if self.title.is_none() {
            self.title = Some(title_from(&prompt.text));
        }
        self.plan.clear();
        self.push(Entry::User(prompt));
        self.working = true;
    }

    pub fn take_back_prompt(&mut self) {
        if matches!(self.entries.last(), Some(Entry::User(_))) {
            self.entries.pop();
            self.changed.touch(self.entries.len().saturating_sub(1));
        }
        if self.entries.is_empty() {
            self.title = None;
        }
    }

    pub fn end_turn(&mut self) {
        self.working = false;
        self.changed.touch(self.entries.len().saturating_sub(1));
        for (ix, entry) in self.entries.iter_mut().enumerate() {
            if let Entry::Tool(call) = entry {
                if !call.status.is_finished() {
                    call.status = ToolStatus::Canceled;
                    self.changed.touch(ix);
                }
            }
        }
    }

    pub fn fail(&mut self, reason: String) {
        self.end_turn();
        self.note_failure(reason);
    }

    pub fn note_failure(&mut self, reason: String) {
        self.push(Entry::Failure(reason));
    }

    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Message(chunk) => match self.last_mut() {
                Some(Entry::Message(text)) => text.push_str(&chunk),
                _ => self.push(Entry::Message(chunk)),
            },
            Update::Thought(chunk) => match self.last_mut() {
                Some(Entry::Thought(text)) => text.push_str(&chunk),
                _ => self.push(Entry::Thought(chunk)),
            },
            Update::Tool(patch) => self.apply_tool(patch),
            Update::Plan(plan) => self.plan = plan,
            Update::Config(config) => self.config = config,
            Update::Usage(usage) => self.usage = Some(usage),
            Update::Commands(commands) => self.commands = commands,
            Update::Title(title) if tools::is_instructions(&title) => {}
            Update::Title(title) => self.title = Some(title),
            Update::Prompt { .. } | Update::Ignored => {}
        }
    }

    pub fn asks_for_own_tool(&self, request: &Permission) -> bool {
        let started = self.entries.iter().rev().find_map(|entry| match entry {
            Entry::Tool(call) if call.id == request.call => Some(call.title.as_str()),
            _ => None,
        });
        let is_own = [Some(request.tool.as_str()), started]
            .into_iter()
            .flatten()
            .any(|title| tools::own_tool(title).is_some());
        is_own && !request.reaches_outside
    }

    fn apply_tool(&mut self, patch: ToolPatch) {
        let known = self
            .entries
            .iter()
            .rposition(|entry| matches!(entry, Entry::Tool(call) if call.id == patch.id));
        if let Some(ix) = known {
            self.changed.touch(ix);
        }
        match known.and_then(|ix| match &mut self.entries[ix] {
            Entry::Tool(call) => Some(call),
            _ => None,
        }) {
            Some(call) => {
                call.title = patch.title.unwrap_or_else(|| std::mem::take(&mut call.title));
                call.status = patch.status.unwrap_or(call.status);
                call.input = patch.input.or_else(|| call.input.take());
                call.output = patch.output.or_else(|| call.output.take());
            }
            None => self.push(Entry::Tool(ToolCall {
                id: patch.id,
                title: patch.title.unwrap_or_else(|| "Tool".into()),
                status: patch.status.unwrap_or(ToolStatus::Pending),
                input: patch.input,
                output: patch.output,
            })),
        }
    }
}

fn title_from(prompt: &str) -> String {
    let line = prompt.lines().next().unwrap_or_default().trim();
    match line.char_indices().nth(TITLE_CHARS) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_string(),
    }
}
