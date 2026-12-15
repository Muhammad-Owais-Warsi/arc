use tokio::sync::oneshot;

use super::approval::{Concern, Outgoing};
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
    ) -> (Self, oneshot::Receiver<String>) {
        let reasons: Vec<String> = concerns.iter().map(Concern::reason).collect();
        let choices = vec![
            choice(ALLOW_ONCE, "Allow once", ChoiceKind::AllowOnce),
            choice(ALLOW_ALWAYS, "Allow for this thread", ChoiceKind::AllowAlways),
            choice(REJECT, "Reject", ChoiceKind::Reject),
        ];
        Self::new(
            format!("Send {} to {}?", outgoing.method, outgoing.host),
            format!("{url}\n{}", reasons.join(". ")),
            None,
            choices,
        )
    }

    pub fn for_agent(request: Permission) -> (Self, oneshot::Receiver<String>) {
        let (title, detail) = if request.detail.is_empty() {
            (request.title, String::new())
        } else {
            (request.detail, request.title)
        };
        Self::new(title, detail, request.raw_input, request.choices)
    }

    pub fn choice_of(&self, kind: ChoiceKind) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.kind == kind)
    }

    pub fn answer(self, choice: String) {
        let _ = self.answer.send(choice);
    }
}
