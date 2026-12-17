use tokio::sync::oneshot;

use super::approval::{Concern, Outgoing};
use super::preview::Fact;
use super::wire::{Choice, ChoiceKind, Permission};

const ALLOW_ONCE: &str = "once";
const ALLOW_ALWAYS: &str = "always";
const REJECT: &str = "reject";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Once,
    Always,
    Reject,
}

impl Decision {
    pub fn from_choice(choice: &str) -> Self {
        match choice {
            ALLOW_ONCE => Self::Once,
            ALLOW_ALWAYS => Self::Always,
            _ => Self::Reject,
        }
    }
}

pub struct Approval {
    pub title: String,
    pub detail: String,
    pub facts: Vec<Fact>,
    pub raw_input: Option<String>,
    pub choices: Vec<Choice>,
    answer: oneshot::Sender<String>,
}

fn choice(id: &str, label: &str, kind: ChoiceKind) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        kind,
    }
}

impl Approval {
    fn new(
        title: String,
        detail: String,
        raw_input: Option<String>,
        choices: Vec<Choice>,
    ) -> (Self, oneshot::Receiver<String>) {
        let (answer, receiver) = oneshot::channel();
        let approval = Self {
            title,
            detail,
            facts: Vec::new(),
            raw_input,
            choices,
            answer,
        };
        (approval, receiver)
    }

    pub fn for_change(title: String, detail: String) -> (Self, oneshot::Receiver<String>) {
        let choices = vec![
            choice(ALLOW_ONCE, "Allow once", ChoiceKind::AllowOnce),
            choice(REJECT, "Reject", ChoiceKind::Reject),
        ];
        Self::new(title, detail, None, choices)
    }

    pub fn for_sending(
        outgoing: &Outgoing,
        url: &str,
        concerns: &[Concern],
        facts: Vec<Fact>,
    ) -> (Self, oneshot::Receiver<String>) {
        let reasons: Vec<String> = concerns.iter().map(Concern::reason).collect();
        let choices = vec![
            choice(ALLOW_ONCE, "Allow once", ChoiceKind::AllowOnce),
            choice(ALLOW_ALWAYS, "Allow for this thread", ChoiceKind::AllowAlways),
            choice(REJECT, "Reject", ChoiceKind::Reject),
        ];
        let (approval, receiver) = Self::new(
            format!("Send {} to {}?", outgoing.method, outgoing.host),
            format!("{url}\n{}", reasons.join(". ")),
            None,
            choices,
        );
        (Self { facts, ..approval }, receiver)
    }

    pub fn for_agent(request: Permission) -> (Self, oneshot::Receiver<String>) {
        let (title, detail) = if request.detail.is_empty() {
            (request.title, String::new())
        } else {
            (request.detail, request.title)
        };
        Self::new(title, detail, request.raw_input, request.choices)
    }

    pub fn has_details(&self) -> bool {
        !self.detail.is_empty() || !self.facts.is_empty() || self.raw_input.is_some()
    }

    pub fn choice_of(&self, kind: ChoiceKind) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.kind == kind)
    }

    pub fn answer(self, choice: String) {
        let _ = self.answer.send(choice);
    }
}
