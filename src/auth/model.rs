use gpui_kit::component::{
    IndexPath,
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectState},
};
use gpui_kit::*;

use super::credentials::{Credentials, Scheme};

pub enum AuthEvent {
    Changed,
}

impl EventEmitter<AuthEvent> for Auth {}

pub struct Auth {
    picker: Entity<SelectState<Vec<String>>>,
    scheme: Scheme,
    username: Entity<InputState>,
    password: Entity<InputState>,
    token: Entity<InputState>,
}

impl Auth {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let labels = Scheme::ALL.map(|scheme| scheme.label().to_string()).to_vec();
        let picker =
            cx.new(|cx| SelectState::new(labels, Some(IndexPath::default()), window, cx));
        cx.subscribe_in(&picker, window, |this: &mut Self, _, event, _, cx| {
            if let SelectEvent::Confirm(Some(label)) = event {
                this.scheme = Scheme::ALL
                    .into_iter()
                    .find(|scheme| scheme.label() == label)
                    .unwrap_or_default();
                cx.emit(AuthEvent::Changed);
                cx.notify();
            }
        })
        .detach();
        let mut field = |placeholder: &'static str| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe_in(&input, window, |_, input, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    crate::fs::env_tokens::sync_tokens(input, window, cx);
                    cx.emit(AuthEvent::Changed);
                }
            })
            .detach();
            input
        };
        Self {
            username: field("Username"),
            password: field("Password"),
            token: field("Token"),
            picker,
            scheme: Scheme::None,
        }
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn picker(&self) -> &Entity<SelectState<Vec<String>>> {
        &self.picker
    }

    pub fn fields(&self) -> Vec<(&'static str, &Entity<InputState>)> {
        match self.scheme {
            Scheme::None => vec![],
            Scheme::Bearer => vec![("Token", &self.token)],
            Scheme::Basic => vec![("Username", &self.username), ("Password", &self.password)],
        }
    }

    pub fn credentials(&self, cx: &App) -> Credentials {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        self.scheme
            .with(text(&self.username), text(&self.password), text(&self.token))
    }

    pub fn matches(&self, saved: &Credentials, cx: &App) -> bool {
        self.credentials(cx) == *saved
    }

    pub fn load_from_json(
        &mut self,
        data: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(saved) = data.get("auth") else {
            return;
        };
        let credentials: Credentials = serde_json::from_value(saved.clone()).unwrap_or_default();
        self.load(&credentials, window, cx);
    }

    fn load(&mut self, credentials: &Credentials, window: &mut Window, cx: &mut Context<Self>) {
        self.scheme = credentials.scheme();
        let row = Scheme::ALL.iter().position(|scheme| *scheme == self.scheme);
        self.picker.update(cx, |picker, cx| {
            picker.set_selected_index(Some(IndexPath::default().row(row.unwrap_or(0))), window, cx);
        });
        let values = [
            (&self.username, credentials.username()),
            (&self.password, credentials.password()),
            (&self.token, credentials.token()),
        ];
        for (input, value) in values {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
            crate::fs::env_tokens::sync_tokens(input, window, cx);
        }
    }
}
