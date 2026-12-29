use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::{
    ActiveTheme, IndexPath, Sizable, h_flex,
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectState},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::agent_mark::AgentMark;
use super::actions::{CancelRequest, CopyURL, FocusUrl, SaveRequest, SendRequest};
use crate::actions::arc::CopyAsCode;
use crate::auth::{Auth, AuthEvent};
use crate::request_settings::{RequestSettingsEvent, RequestSettingsPane};
use crate::body::{Body, BodyEvent};
use crate::curl::curl::CurlRequest;
use crate::dock::tabs::Playground;
use crate::fs;
use crate::fs::request::{Body as BodyContent, KeyValue, RequestFileContent};
use crate::headers::{Headers, HeadersEvent};
use crate::query_params::{QueryParams, QueryParamsEvent};
use crate::response::ResponsePanel;
use crate::settings::AppSettings;
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::method_tag;
use crate::variables::{Variables, VariablesEvent};

const VARIABLES_TAB: usize = 4;

const AUTH_TAB: usize = 1;
const AGENT_STREAM_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

pub struct Sending {
    pub abort: tokio::task::AbortHandle,
    pub stop: std::sync::Arc<tokio::sync::Notify>,
    pub streaming: bool,
}

pub struct RequestPlayground {
    path: Option<String>,
    tab_name: String,
    method: Entity<SelectState<Vec<String>>>,
    url: Entity<InputState>,
    auth: Entity<Auth>,
    settings: Entity<RequestSettingsPane>,
    query_params: Entity<QueryParams>,
    headers: Entity<Headers>,
    body: Entity<Body>,
    variables: Entity<Variables>,
    selected_config: usize,
    pending: Option<Sending>,
    agent_sending: bool,
    dirty: bool,
    response_panel: Entity<ResponsePanel>,
    snapshot: RequestFileContent,
    focus: FocusHandle,
    settled: Vec<tokio::sync::oneshot::Sender<()>>,
    agent_mark: AgentMark,
}

pub enum RequestPlaygroundEvent {
    MethodChanged(String),
    ResponsePanelOpened,
    CopyAsCode,
    StressTest,
    NameNeeded,
    OpenFolder(std::path::PathBuf, String),
}

impl EventEmitter<RequestPlaygroundEvent> for RequestPlayground {}

impl Panel for RequestPlayground {
    fn panel_name(&self) -> &'static str {
        "request"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for RequestPlayground {}

impl Focusable for RequestPlayground {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for RequestPlayground {
    fn tab_label(&self, _cx: &App) -> SharedString {
        self.tab_name.clone().into()
    }

    fn has_unsaved_changes(&self, _cx: &App) -> bool {
        self.is_dirty()
    }

    fn saves_itself_on_close(&self, cx: &App) -> bool {
        self.path.is_some()
            && AppSettings::global(cx)
                .playground
                .request_playground
                .save_on_close
    }

    fn save_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
    }

    fn tab_prefix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(method_tag(&self.method(cx)).into_any_element())
    }

    fn tab_suffix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.is_dirty() && !self.agent_mark.is_visible() {
            return None;
        }
        Some(
            h_flex()
                .gap_1()
                .when_some(self.agent_mark.icon(), |this, icon| {
                    this.child(icon.xsmall().text_color(cx.theme().primary))
                })
                .when(self.is_dirty(), |this| this.child(crate::ui::dirty_dot(cx)))
                .into_any_element(),
        )
    }
}

impl RequestPlayground {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("Enter URL..."));

        let methods: Vec<String> = vec!["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
            .into_iter()
            .map(String::from)
            .collect();
        let selected_method = methods.iter().position(|m| *m == "GET").unwrap_or(0);
        let method_state = cx.new(|cx| {
            SelectState::new(
                methods,
                Some(IndexPath {
                    section: 0,
                    row: selected_method,
                    column: 0,
                }),
                window,
                cx,
            )
        });

        let query_params = cx.new(|_| QueryParams::new());
        let headers = cx.new(|_| Headers::new());
        let response_panel = cx.new(|cx| ResponsePanel::new(window, cx));
        let auth = cx.new(|cx| Auth::new(window, cx));
        let settings = cx.new(|cx| RequestSettingsPane::new(window, cx));
        let settings_for_sub = settings.clone();
        let body = cx.new(|cx| Body::new(window, cx));
        let variables = cx.new(|_| Variables::new());
        cx.subscribe_in(&variables, window, |this: &mut Self, _, event, _, cx| {
            if matches!(event, VariablesEvent::Changed) {
                this.evaluate_dirty(cx);
            }
        })
        .detach();

        let qp_for_sub = query_params.clone();
        let headers_for_sub = headers.clone();
        let body_for_sub = body.clone();
        let auth_for_sub = auth.clone();

        let mut this = Self {
            method: method_state.clone(),
            url: url.clone(),
            auth,
            settings,
            query_params,
            headers,
            body,
            variables,
            selected_config: 0,
            pending: None,
            agent_sending: false,
            dirty: false,
            response_panel,
            snapshot: RequestFileContent::default(),
            path: None,
            tab_name: "Untitled".to_string(),
            focus: cx.focus_handle(),
            settled: Vec::new(),
            agent_mark: AgentMark::default(),
        };
        this.snapshot = this.current_content(cx);

        cx.subscribe_in(
            &method_state,
            window,
            |this: &mut Self, _, event, _window, cx| {
                if let SelectEvent::Confirm(_) = event {
                    let method = this.method(cx);
                    this.evaluate_dirty(cx);
                    cx.emit(RequestPlaygroundEvent::MethodChanged(method));
                }
            },
        )
        .detach();

        cx.subscribe_in(&url, window, |this: &mut Self, _, event, window, cx| {
            if let InputEvent::Change = event {
                let pasted_content = this.url.read(cx).value();
                if CurlRequest::is_curl_command(&pasted_content) {
                    match CurlRequest::parse(&pasted_content) {
                        Ok(parsed_content) => {
                            this.load(window, cx, &parsed_content);
                            this.evaluate_dirty(cx);
                            ToastRoot::show(
                                cx,
                                ToastVariant::Success,
                                "Imported cURL request successfully".into(),
                            );
                        }
                        Err(_e) => {
                            ToastRoot::show(cx, ToastVariant::Error, "cURL import failed".into());
                        }
                    }
                    return;
                }
                let url = this.url.clone();
                fs::env_tokens::sync_tokens(&url, window, cx);
                this.evaluate_dirty(cx);
            }
        })
        .detach();

        cx.subscribe_in(
            &qp_for_sub,
            window,
            |this: &mut Self, _, event, _window, cx| {
                if matches!(event, QueryParamsEvent::Changed) {
                    this.evaluate_dirty(cx);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &headers_for_sub,
            window,
            |this: &mut Self, _, event, _window, cx| {
                if matches!(event, HeadersEvent::Changed) {
                    this.evaluate_dirty(cx);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &body_for_sub,
            window,
            |this: &mut Self, _, event, _window, cx| {
                if matches!(event, BodyEvent::Changed) {
                    this.evaluate_dirty(cx);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &auth_for_sub,
            window,
            |this: &mut Self, _, event, _window, cx| {
                match event {
                    AuthEvent::Changed => this.evaluate_dirty(cx),
                    AuthEvent::OpenFolder { path, name } => {
                        cx.emit(RequestPlaygroundEvent::OpenFolder(path.clone(), name.clone()))
                    }
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_for_sub,
            window,
            |this: &mut Self, _, event, _window, cx| {
                if matches!(event, RequestSettingsEvent::Changed) {
                    this.evaluate_dirty(cx);
                }
            },
        )
        .detach();

        this
    }

    pub fn path(&self) -> Option<String> {
        self.path.clone()
    }

    pub fn sent_content(&self, cx: &App) -> RequestFileContent {
        fs::workspace::with_folders(
            self.current_content(cx),
            self.path.as_deref().map(std::path::Path::new),
        )
    }

    pub fn refresh_inherited(&mut self, cx: &mut Context<Self>) {
        let Some(root) = fs::workspace::root() else {
            return;
        };
        let start = fs::folder::start_folder(self.path.as_deref().map(std::path::Path::new), &root);
        let inherited = crate::auth::Inherited::above(&start, &root);
        self.auth
            .update(cx, |auth, cx| auth.set_inherited(inherited, cx));
    }

    pub fn name(&self) -> String {
        self.tab_name.clone()
    }

    pub fn stress_test(&mut self, cx: &mut Context<Self>) {
        cx.emit(RequestPlaygroundEvent::StressTest);
    }

    pub fn mark_dirty(&mut self, status: bool) {
        self.dirty = status
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn stays_open_in(&self, workspace: &std::path::Path) -> bool {
        match &self.path {
            Some(path) => std::path::Path::new(path).starts_with(workspace),
            None => self.dirty || !self.snapshot.url.is_empty(),
        }
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn selected_tab(&self) -> usize {
        self.selected_config
    }

    pub fn show_variables(&mut self, cx: &mut Context<Self>) {
        self.select_tab(VARIABLES_TAB, cx);
    }

    pub fn shown_tabs(&self, cx: &App) -> Vec<(usize, &'static str)> {
        let keeps_variables = self.selected_config == VARIABLES_TAB || !self.variables.read(cx).variables(cx).is_empty();
        ["Params", "Authorization", "Headers", "Body", "Variables", "Settings"]
            .into_iter()
            .enumerate()
            .filter(|(ix, _)| *ix != VARIABLES_TAB || keeps_variables)
            .collect()
    }

    pub fn select_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected_config = ix;
        if Self::sees_folders(ix) {
            self.refresh_inherited(cx);
        }
        cx.notify();
    }

    pub fn method_input(&self) -> Entity<SelectState<Vec<String>>> {
        self.method.clone()
    }

    pub fn url_input(&self) -> Entity<InputState> {
        self.url.clone()
    }

    pub fn settings_view(&self) -> Entity<RequestSettingsPane> {
        self.settings.clone()
    }

    pub fn auth_view(&self) -> Entity<Auth> {
        self.auth.clone()
    }

    pub fn query_view(&self) -> Entity<QueryParams> {
        self.query_params.clone()
    }

    pub fn headers_view(&self) -> Entity<Headers> {
        self.headers.clone()
    }

    pub fn body_view(&self) -> Entity<Body> {
        self.body.clone()
    }

    pub fn variables_view(&self) -> Entity<Variables> {
        self.variables.clone()
    }

    pub fn publish_scope(&self, window: &Window, cx: &App) {
        let path = self.path.as_deref().map(std::path::Path::new);
        let own = self.variables.read(cx).variables(cx);
        match self.focus.contains_focused(window, cx) {
            true => crate::fs::variables::set_current(path, &own),
            false => crate::fs::variables::offer_current(path, &own),
        }
    }

    pub fn offer_home(&self, window: &Window, cx: &mut App) {
        let start = self
            .path
            .as_deref()
            .and_then(|path| std::path::Path::new(path).parent())
            .map(std::path::Path::to_path_buf);
        crate::variables::make::offer_home(&self.focus, start, window, cx);
    }

    pub fn reload_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.path.clone().filter(|_| !self.dirty) else {
            return;
        };
        let saved = fs::request::load(std::path::Path::new(&path)).variables;
        if saved == self.snapshot.variables {
            return;
        }
        self.snapshot.variables = saved.clone();
        self.variables
            .update(cx, |table, cx| table.load(&saved, window, cx));
    }

    fn sync_parents(&mut self, cx: &mut Context<Self>) {
        let parent = self
            .path
            .as_deref()
            .and_then(|path| std::path::Path::new(path).parent())
            .map(std::path::Path::to_path_buf);
        self.variables.update(cx, |table, _| table.set_parents(parent));
    }

    pub fn response_panel(&self) -> Entity<ResponsePanel> {
        self.response_panel.clone()
    }

    pub fn set_pending(&mut self, sending: Sending) {
        self.pending = Some(sending);
    }

    pub fn mark_streaming(&mut self) {
        if let Some(sending) = self.pending.as_mut() {
            sending.streaming = true;
        }
    }

    pub(super) fn take_stream_limit(&mut self) -> Option<std::time::Duration> {
        std::mem::take(&mut self.agent_sending).then_some(AGENT_STREAM_LIMIT)
    }

    pub fn clear_pending(&mut self) {
        self.pending = None;
    }

    pub fn method(&self, cx: &App) -> String {
        self.method
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or_else(|| "GET".to_string())
    }

    pub fn set_method(&mut self, method: &str, window: &mut Window, cx: &mut Context<Self>) {
        let methods: Vec<String> = vec!["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
            .into_iter()
            .map(String::from)
            .collect();
        let row = methods.iter().position(|m| m == method).unwrap_or(0);
        self.method.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(row)), window, cx);
        });
    }

    fn evaluate_dirty(&mut self, cx: &mut Context<Self>) {
        let dirty = !self.matches_snapshot(cx);
        if self.dirty != dirty {
            self.dirty = dirty;
            cx.notify();
        }
    }

    fn matches_snapshot(&self, cx: &App) -> bool {
        let saved = &self.snapshot;
        self.url.read(cx).value().as_ref() == saved.url
            && self.method(cx) == saved.method
            && self.body.read(cx).matches(&saved.body, cx)
            && self.auth.read(cx).matches(&saved.auth, cx)
            && self.settings.read(cx).matches(&saved.settings, cx)
            && self.query_params.read(cx).matches(&saved.params, cx)
            && self.headers.read(cx).matches(&saved.headers, cx)
            && self.variables.read(cx).matches(&saved.variables, cx)
    }

    pub fn current_content(&self, cx: &App) -> RequestFileContent {
        RequestFileContent {
            name: self.snapshot.name.clone(),
            url: self.url.read(cx).value().to_string(),
            method: self.method(cx),
            params: self
                .query_params
                .read(cx)
                .rows(cx)
                .into_iter()
                .map(|(key, value, active)| KeyValue { key, value, active })
                .collect(),
            headers: self
                .headers
                .read(cx)
                .rows(cx)
                .into_iter()
                .map(|(key, value, active)| KeyValue { key, value, active })
                .collect(),
            auth: self.auth.read(cx).credentials(cx),
            body: BodyContent {
                body_type: self.body.read(cx).body_type(cx),
                body: self.body.read(cx).value(cx),
                form: self.body.read(cx).form_fields(cx),
            },
            settings: self.settings.read(cx).settings(cx),
            variables: self.variables.read(cx).variables(cx),
        }
    }

    pub fn set_tab_name(&mut self, name: String, cx: &mut Context<Self>) {
        if self.tab_name != name {
            self.tab_name = name;
            cx.notify();
        }
    }

    /// Full rename sync: tab label + file path + saved snapshot name, so a
    /// later save (or save-on-close) targets the new file with the new name
    /// instead of resurrecting the old one.
    pub fn rename_file(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        let clean_name = name.strip_suffix(".json").unwrap_or(&name).to_string();
        self.tab_name = clean_name.clone();
        self.snapshot.name = clean_name;
        self.path = Some(path.clone());
        self.response_panel
            .update(cx, |panel, cx| panel.follow_place(std::path::PathBuf::from(path), cx));
        self.sync_parents(cx);
        cx.notify();
    }

    pub fn set_path(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.path = Some(path.clone());
        self.response_panel.update(cx, |panel, cx| {
            panel.set_place(Some(std::path::PathBuf::from(path)), window, cx)
        });
    }

    fn sees_folders(tab: usize) -> bool {
        tab == AUTH_TAB
    }

    pub fn stored_method(&self, cx: &App) -> String {
        if AppSettings::global(cx)
            .playground
            .request_playground
            .save_on_close
        {
            self.method(cx)
        } else {
            self.snapshot.method.clone()
        }
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::toast::root::ToastRoot;
        use crate::toast::view::ToastVariant;

        ToastRoot::hide(cx);

        let Some(path) = self.path.clone() else {
            self.body.update(cx, |body, cx| body.format_on_save(window, cx));
            cx.emit(RequestPlaygroundEvent::NameNeeded);
            return;
        };
        if !self.dirty && std::path::Path::new(&path).exists() {
            ToastRoot::show(cx, ToastVariant::Success, "Request saved".into());
            return;
        }
        self.body.update(cx, |body, cx| body.format_on_save(window, cx));

        let current = self.current_content(cx);
        match fs::request::write(std::path::Path::new(&path), &current) {
            Ok(()) => {
                self.snapshot = current;
                self.dirty = false;
                ToastRoot::show(cx, ToastVariant::Success, "Request saved".into());
                cx.notify();
            }
            Err(err) => ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not write request".into(),
                err.to_string().into(),
            ),
        }
    }

    pub fn load(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        content: &serde_json::Value,
    ) {
        let mut content = content.clone();
        if let Some(fields) = content.as_object_mut() {
            fields
                .entry("settings")
                .or_insert_with(|| serde_json::json!(crate::fs::request::RequestSettings::default()));
            fields
                .entry("variables")
                .or_insert_with(|| serde_json::json!([]));
        }
        self.sync_parents(cx);
        self.fill(window, cx, &content);
        self.snapshot = self.current_content(cx);
        self.dirty = false;
        if Self::sees_folders(self.selected_config) {
            self.refresh_inherited(cx);
        }
    }

    pub fn apply_edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        content: &serde_json::Value,
    ) {
        let method = self.method(cx);
        self.fill(window, cx, content);
        if self.method(cx) != method {
            cx.emit(RequestPlaygroundEvent::MethodChanged(self.method(cx)));
        }
        self.evaluate_dirty(cx);
        cx.notify();
    }

    fn fill(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        content: &serde_json::Value,
    ) {
        if let Some(url) = content.get("url").and_then(|v| v.as_str()) {
            let tokenized = fs::env_tokens::tokenize(url);
            self.url
                .update(cx, |s, cx| s.set_value(tokenized, window, cx));
        }
        if let Some(method) = content.get("method").and_then(|v| v.as_str()) {
            self.set_method(method, window, cx);
        }
        self.query_params
            .update(cx, |qp, cx| qp.load_from_json(content, window, cx));
        self.headers
            .update(cx, |h, cx| h.load_from_json(content, window, cx));
        self.auth
            .update(cx, |a, cx| a.load_from_json(content, window, cx));
        self.settings
            .update(cx, |s, cx| s.load_from_json(content, window, cx));
        self.body
            .update(cx, |b, cx| b.load_from_json(content, window, cx));
        if let Some(rows) = content.get("variables") {
            let rows: Vec<crate::fs::variable::Variable> =
                serde_json::from_value(rows.clone()).unwrap_or_default();
            self.variables
                .update(cx, |table, cx| table.load(&rows, window, cx));
        }
    }

    pub fn saved_url(&self) -> &str {
        &self.snapshot.url
    }

    pub fn agent_mark(&self) -> &AgentMark {
        &self.agent_mark
    }

    pub fn agent_mark_mut(&mut self) -> &mut AgentMark {
        &mut self.agent_mark
    }

    pub fn send_and_settle(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> tokio::sync::oneshot::Receiver<()> {
        let (settled, receiver) = tokio::sync::oneshot::channel();
        self.settled.push(settled);
        self.agent_sending = true;
        self.send_request(window, cx);
        cx.notify();
        receiver
    }

    pub(super) fn settle(&mut self) {
        for waiting in self.settled.drain(..) {
            let _ = waiting.send(());
        }
    }

    pub fn handle_copy_url(&mut self, _: &CopyURL, _window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.url.read(cx).value().into()));
    }

    pub fn handle_copy_as_code(
        &mut self,
        _: &CopyAsCode,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        _cx.emit(RequestPlaygroundEvent::CopyAsCode);
    }

    pub fn handle_save_request(
        &mut self,
        _: &SaveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save(window, cx);
    }

    pub fn handle_send_request(
        &mut self,
        _: &SendRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_sending() {
            self.cancel_pending();
        } else {
            self.send_request(window, cx);
        }
        cx.notify();
    }

    pub fn handle_cancel_request(
        &mut self,
        _: &CancelRequest,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_pending();
        cx.notify();
    }

    pub fn handle_focus_url(
        &mut self,
        _: &FocusUrl,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_url(window, cx);
    }

    /// Focus the URL input. Used on tab open/activate so keyboard input —
    /// and request-scoped chords — work without an extra click.
    pub fn focus_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.url.update(cx, |state, cx| {
            state.focus(window, cx);
        });
    }

    pub fn cancel_pending(&mut self) {
        match self.pending.as_ref() {
            Some(sending) if sending.streaming => sending.stop.notify_one(),
            Some(_) => {
                if let Some(sending) = self.pending.take() {
                    sending.abort.abort();
                }
            }
            None => {}
        }
    }
}

