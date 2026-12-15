use gpui_kit::component::{
    IndexPath,
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectState},
};
use gpui_kit::*;

use super::auth_type::AuthType;

pub enum AuthEvent {
    Changed,
}

impl EventEmitter<AuthEvent> for Auth {}

pub struct Auth {
    auth_type: Entity<SelectState<Vec<String>>>,
    selected_auth_type: AuthType,
    username: Entity<InputState>,
    password: Entity<InputState>,
    token: Entity<InputState>,
}

impl Auth {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth_types: Vec<String> = vec!["No Auth", "Bearer", "Basic Auth"]
            .into_iter()
            .map(String::from)
            .collect();
        let selected = auth_types.iter().position(|m| *m == "No Auth").unwrap_or(0);

        let auth_type_state = cx.new(|cx| {
            SelectState::new(
                auth_types.clone(),
                Some(IndexPath {
                    section: 0,
                    row: selected,
                    column: 0,
                }),
                window,
                cx,
            )
        });

        let username = cx.new(|cx| InputState::new(window, cx).placeholder("Username"));
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("Password"));
        let token = cx.new(|cx| InputState::new(window, cx).placeholder("Token"));

        let auth_types_for_sub = auth_types.clone();

        cx.subscribe_in(
            &auth_type_state,
            window,
            move |this: &mut Self, _, event, _window, cx| {
                if let SelectEvent::Confirm(Some(idx)) = event {
                    this.selected_auth_type = match auth_types_for_sub.iter().position(|o| o == idx)
                    {
                        Some(1) => AuthType::Bearer,
                        Some(2) => AuthType::Basic,
                        _ => AuthType::None,
                    };
                    cx.emit(AuthEvent::Changed);
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe_in(&username, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(AuthEvent::Changed);
            }
        })
        .detach();
        cx.subscribe_in(&password, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(AuthEvent::Changed);
            }
        })
        .detach();
        cx.subscribe_in(&token, window, |_, state, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                crate::fs::env_tokens::sync_tokens(state, window, cx);
                cx.emit(AuthEvent::Changed);
            }
        })
        .detach();

        Self {
            auth_type: auth_type_state,
            selected_auth_type: AuthType::None,
            username,
            password,
            token,
        }
    }

    pub fn auth_type(&self) -> AuthType {
        self.selected_auth_type.clone()
    }

    pub fn auth_type_select(&self) -> Entity<SelectState<Vec<String>>> {
        self.auth_type.clone()
    }

    pub fn username_input(&self) -> Entity<InputState> {
        self.username.clone()
    }

    pub fn password_input(&self) -> Entity<InputState> {
        self.password.clone()
    }

    pub fn token_input(&self) -> Entity<InputState> {
        self.token.clone()
    }

    pub fn matches(&self, saved: &crate::fs::request::Auth, cx: &App) -> bool {
        self.selected_auth_type == saved.auth_type
            && self.username.read(cx).value().as_ref() == saved.username
            && self.password.read(cx).value().as_ref() == saved.password
            && self.token.read(cx).value().as_ref() == saved.token
    }

    pub fn credentials(&self, cx: &App) -> (AuthType, String, String, String) {
        (
            self.selected_auth_type.clone(),
            self.username.read(cx).value().to_string(),
            self.password.read(cx).value().to_string(),
            self.token.read(cx).value().to_string(),
        )
    }

    pub fn basic_auth_values(&self, cx: &App) -> (String, String) {
        let (_, username, password, _) = self.credentials(cx);
        (username, password)
    }

    pub fn bearer_auth_value(&self, cx: &App) -> String {
        self.credentials(cx).3
    }

    pub fn load_from_json(
        &mut self,
        data: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(auth) = data.get("auth") else {
            return;
        };
        let auth_type = match auth.get("auth_type").and_then(|v| v.as_str()) {
            Some("Bearer") => AuthType::Bearer,
            Some("Basic") => AuthType::Basic,
            _ => AuthType::None,
        };
        let username = auth.get("username").and_then(|v| v.as_str()).unwrap_or("");
        let password = auth.get("password").and_then(|v| v.as_str()).unwrap_or("");
        let token = auth.get("token").and_then(|v| v.as_str()).unwrap_or("");

        self.selected_auth_type = auth_type.clone();
        let row = match auth_type {
            AuthType::None => 0,
            AuthType::Bearer => 1,
            AuthType::Basic => 2,
        };
        self.auth_type.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(row)), window, cx);
        });
        self.username
            .update(cx, |s, cx| s.set_value(username, window, cx));
        self.password
            .update(cx, |s, cx| s.set_value(password, window, cx));
        self.token
            .update(cx, |s, cx| s.set_value(token, window, cx));
        for input in [&self.username, &self.password, &self.token] {
            crate::fs::env_tokens::sync_tokens(input, window, cx);
        }
    }
}
