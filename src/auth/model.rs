use gpui_kit::component::{
    IndexPath,
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectState},
};
use gpui_kit::*;

use super::credentials::{Credentials, Parts, Placement, Scheme};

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
    key: Entity<InputState>,
    value: Entity<InputState>,
    placement_picker: Entity<SelectState<Vec<String>>>,
    placement: Placement,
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
        let places = Placement::ALL.map(|place| place.label().to_string()).to_vec();
        let placement_picker =
            cx.new(|cx| SelectState::new(places, Some(IndexPath::default()), window, cx));
        cx.subscribe_in(&placement_picker, window, |this: &mut Self, _, event, _, cx| {
            if let SelectEvent::Confirm(Some(label)) = event {
                this.placement = Placement::ALL
                    .into_iter()
                    .find(|place| place.label() == label)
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
            key: field("X-API-Key"),
            value: field("Value"),
            picker,
            scheme: Scheme::None,
            placement_picker,
            placement: Placement::Header,
        }
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn picker(&self) -> &Entity<SelectState<Vec<String>>> {
        &self.picker
    }

    pub fn placement_picker(&self) -> Option<&Entity<SelectState<Vec<String>>>> {
        (self.scheme == Scheme::ApiKey).then_some(&self.placement_picker)
    }

    pub fn fields(&self) -> Vec<(&'static str, &Entity<InputState>)> {
        match self.scheme {
            Scheme::None => vec![],
            Scheme::Bearer => vec![("Token", &self.token)],
            Scheme::Basic => vec![("Username", &self.username), ("Password", &self.password)],
            Scheme::ApiKey => vec![("Key", &self.key), ("Value", &self.value)],
        }
    }

    pub fn credentials(&self, cx: &App) -> Credentials {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        self.scheme.with(Parts {
            username: text(&self.username),
            password: text(&self.password),
            token: text(&self.token),
            key: text(&self.key),
            value: text(&self.value),
            placement: self.placement,
        })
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
        let parts = credentials.parts();
        self.placement = parts.placement;
        let place = Placement::ALL.iter().position(|place| *place == self.placement);
        self.placement_picker.update(cx, |picker, cx| {
            picker.set_selected_index(Some(IndexPath::default().row(place.unwrap_or(0))), window, cx);
        });
        let values = [
            (&self.username, parts.username.as_str()),
            (&self.password, parts.password.as_str()),
            (&self.token, parts.token.as_str()),
            (&self.key, parts.key.as_str()),
            (&self.value, parts.value.as_str()),
        ];
        for (input, value) in values {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
            crate::fs::env_tokens::sync_tokens(input, window, cx);
        }
    }
}
