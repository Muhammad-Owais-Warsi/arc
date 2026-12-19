use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::*;

use crate::fs::request::{HttpVersion, RequestSettings, USUAL_REDIRECT_LIMIT};

pub enum RequestSettingsEvent {
    Changed,
}

impl EventEmitter<RequestSettingsEvent> for RequestSettingsPane {}

pub struct RequestSettingsPane {
    timeout: Entity<InputState>,
    max_redirects: Entity<InputState>,
    version_picker: Entity<SelectState<Vec<String>>>,
    http_version: HttpVersion,
    verify_ssl: bool,
    follow_redirects: bool,
    send_referer: bool,
    send_cookies: bool,
    save_cookies: bool,
}

impl RequestSettingsPane {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let timeout = Self::number_input("No limit", window, cx);
        let max_redirects = Self::number_input("10", window, cx);
        let labels = HttpVersion::ALL.map(|version| version.label().to_string()).to_vec();
        let version_picker =
            cx.new(|cx| SelectState::new(labels, Some(IndexPath::default()), window, cx));
        cx.subscribe_in(&version_picker, window, |this: &mut Self, _, event, _, cx| {
            if let SelectEvent::Confirm(Some(label)) = event {
                this.http_version = HttpVersion::ALL
                    .into_iter()
                    .find(|version| version.label() == label)
                    .unwrap_or_default();
                cx.emit(RequestSettingsEvent::Changed);
                cx.notify();
            }
        })
        .detach();
        let usual = RequestSettings::default();
        Self {
            timeout,
            max_redirects,
            version_picker,
            http_version: usual.http_version,
            verify_ssl: usual.verify_ssl,
            follow_redirects: usual.follow_redirects,
            send_referer: usual.send_referer,
            send_cookies: usual.send_cookies,
            save_cookies: usual.save_cookies,
        }
    }

    fn number_input(
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        cx.subscribe_in(&input, window, |_, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(RequestSettingsEvent::Changed);
            }
        })
        .detach();
        input
    }

    pub fn timeout_input(&self) -> &Entity<InputState> {
        &self.timeout
    }

    pub fn max_redirects_input(&self) -> &Entity<InputState> {
        &self.max_redirects
    }

    pub fn version_picker(&self) -> &Entity<SelectState<Vec<String>>> {
        &self.version_picker
    }

    pub fn settings(&self, cx: &App) -> RequestSettings {
        RequestSettings {
            timeout_ms: number(&self.timeout.read(cx).value()).unwrap_or(0),
            http_version: self.http_version,
            verify_ssl: self.verify_ssl,
            follow_redirects: self.follow_redirects,
            max_redirects: number(&self.max_redirects.read(cx).value())
                .map(|limit| limit as u32)
                .unwrap_or(USUAL_REDIRECT_LIMIT),
            send_referer: self.send_referer,
            send_cookies: self.send_cookies,
            save_cookies: self.save_cookies,
        }
    }

    pub fn matches(&self, saved: &RequestSettings, cx: &App) -> bool {
        self.settings(cx) == *saved
    }

    pub fn set_verify_ssl(&mut self, verify: bool, cx: &mut Context<Self>) {
        self.verify_ssl = verify;
        self.changed(cx);
    }

    pub fn set_follow_redirects(&mut self, follow: bool, cx: &mut Context<Self>) {
        self.follow_redirects = follow;
        self.changed(cx);
    }

    pub fn set_send_referer(&mut self, send: bool, cx: &mut Context<Self>) {
        self.send_referer = send;
        self.changed(cx);
    }

    pub fn set_send_cookies(&mut self, send: bool, cx: &mut Context<Self>) {
        self.send_cookies = send;
        self.changed(cx);
    }

    pub fn set_save_cookies(&mut self, save: bool, cx: &mut Context<Self>) {
        self.save_cookies = save;
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(RequestSettingsEvent::Changed);
        cx.notify();
    }

    pub fn load_from_json(
        &mut self,
        data: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(saved) = data.get("settings") else {
            return;
        };
        let settings: RequestSettings = serde_json::from_value(saved.clone()).unwrap_or_default();
        self.http_version = settings.http_version;
        self.verify_ssl = settings.verify_ssl;
        self.follow_redirects = settings.follow_redirects;
        self.send_referer = settings.send_referer;
        self.send_cookies = settings.send_cookies;
        self.save_cookies = settings.save_cookies;
        let timeout = match settings.timeout_ms {
            0 => String::new(),
            limit => limit.to_string(),
        };
        let max_redirects = match settings.max_redirects {
            USUAL_REDIRECT_LIMIT => String::new(),
            limit => limit.to_string(),
        };
        self.timeout
            .update(cx, |input, cx| input.set_value(timeout, window, cx));
        self.max_redirects
            .update(cx, |input, cx| input.set_value(max_redirects, window, cx));
        let row = HttpVersion::ALL
            .iter()
            .position(|version| *version == settings.http_version)
            .unwrap_or(0);
        self.version_picker.update(cx, |picker, cx| {
            picker.set_selected_index(Some(IndexPath::default().row(row)), window, cx)
        });
        cx.notify();
    }
}

fn number(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}
