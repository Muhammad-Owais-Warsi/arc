use std::path::{Path, PathBuf};

use gpui_kit::component::{
    IndexPath,
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectState},
};
use gpui_kit::*;

use super::credentials::{Credentials, Parts, Placement, Scheme};

pub enum AuthEvent {
    Changed,
    OpenFolder { path: PathBuf, name: String },
}

#[derive(Clone, PartialEq)]
pub struct Inherited {
    pub scheme: &'static str,
    pub folder: Option<(String, PathBuf)>,
}

impl Inherited {
    pub fn above(start: &Path, root: &Path) -> Self {
        let found = crate::fs::folder::auth_above(start, root);
        Self {
            scheme: found
                .as_ref()
                .map(|found| found.value.scheme().label())
                .unwrap_or_default(),
            folder: found.map(|found| (folder_label(&found.folder, root), found.folder)),
        }
    }
}

fn folder_label(folder: &Path, root: &Path) -> String {
    match folder == root {
        true => "the workspace".into(),
        false => folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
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
    inherited: Option<Inherited>,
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
            scheme: Scheme::Inherit,
            placement_picker,
            placement: Placement::Header,
            inherited: None,
        }
    }

    pub fn inherited(&self) -> Option<&Inherited> {
        self.inherited.as_ref().filter(|_| self.scheme == Scheme::Inherit)
    }

    pub fn set_inherited(&mut self, inherited: Inherited, cx: &mut Context<Self>) {
        if self.inherited.as_ref() != Some(&inherited) {
            self.inherited = Some(inherited);
            cx.notify();
        }
    }

    pub fn open_folder(&mut self, path: PathBuf, name: String, cx: &mut Context<Self>) {
        cx.emit(AuthEvent::OpenFolder { path, name });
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
            Scheme::None | Scheme::Inherit => vec![],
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
