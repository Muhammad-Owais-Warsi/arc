use gpui_kit::component::{
    IndexPath,
    input::{EditorState, InputEvent, TabSize},
    select::SelectState,
};
use gpui_kit::component::input::{RangeDecoration, RangeDecorationCollection, RangeDecorationStyle};
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use super::completion::VariableCompletions;
use super::form::{FormFields, FormFieldsEvent};
use super::graphql::{self, GRAPHQL_BODY_TYPE};
use super::json_format::format_json;
use crate::fs::request::FormField;

pub enum BodyEvent {
    Changed,
}

impl EventEmitter<BodyEvent> for Body {}

struct RawBodyType {
    label: &'static str,
    language: &'static str,
}

pub const FORM_BODY_TYPE: &str = "Form";
pub const MULTIPART_BODY_TYPE: &str = "Multipart";

const KIND_RAW: &str = "Raw";
const KIND_FORM: &str = "Form URL Encoded";
const KIND_MULTIPART: &str = "Multipart Form";
const KIND_GRAPHQL: &str = "GraphQL";

const BODY_KINDS: [&str; 4] = [KIND_RAW, KIND_FORM, KIND_MULTIPART, KIND_GRAPHQL];

pub fn is_form_body(body_type: &str) -> bool {
    body_type == FORM_BODY_TYPE || body_type == MULTIPART_BODY_TYPE
}

fn kind_for(body_type: &str) -> &'static str {
    match body_type {
        FORM_BODY_TYPE => KIND_FORM,
        MULTIPART_BODY_TYPE => KIND_MULTIPART,
        GRAPHQL_BODY_TYPE => KIND_GRAPHQL,
        _ => KIND_RAW,
    }
}

const RAW_BODY_TYPES: [RawBodyType; 3] = [
    RawBodyType {
        label: "Text",
        language: "text",
    },
    RawBodyType {
        label: "JSON",
        language: "json",
    },
    RawBodyType {
        label: "HTML",
        language: "html",
    },
];

pub struct Body {
    body: Entity<EditorState>,
    graphql_variables: Entity<EditorState>,
    variables: RangeDecorationCollection,
    kind: Entity<SelectState<Vec<String>>>,
    raw_format: Entity<SelectState<Vec<String>>>,
    form: Entity<FormFields>,
}

impl Body {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let selected = RAW_BODY_TYPES
            .iter()
            .position(|t| t.language == "json")
            .unwrap_or(0);

        let initial_language = RAW_BODY_TYPES[selected].language.to_string();

        let kind_state = cx.new(|cx| {
            SelectState::new(
                BODY_KINDS.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
                Some(IndexPath::default()),
                window,
                cx,
            )
        });

        let raw_format_state = cx.new(|cx| {
            SelectState::new(
                RAW_BODY_TYPES
                    .iter()
                    .map(|t| t.label.to_string())
                    .collect::<Vec<_>>(),
                Some(IndexPath::default().row(selected)),
                window,
                cx,
            )
        });

        let body = cx.new(|cx| {
            EditorState::new(window, cx)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .language(&initial_language)
        });

        body.update(cx, |editor, _| {
            editor.lsp_mut().completion_provider = Some(VariableCompletions::new());
        });

        let graphql_variables = cx.new(|cx| {
            EditorState::new(window, cx)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .language("json")
        });
        cx.subscribe_in(&graphql_variables, window, |_: &mut Self, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(BodyEvent::Changed);
            }
        })
        .detach();

        cx.subscribe_in(
            &kind_state,
            window,
            move |this: &mut Self, _, event, window, cx| {
                use gpui_kit::component::select::SelectEvent;
                if matches!(event, SelectEvent::Confirm(Some(_))) {
                    this.match_highlighter(window, cx);
                    cx.emit(BodyEvent::Changed);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &raw_format_state,
            window,
            move |this: &mut Self, _, event, window, cx| {
                use gpui_kit::component::select::SelectEvent;
                if let SelectEvent::Confirm(Some(label)) = event {
                    if let Some(body_type) = RAW_BODY_TYPES.iter().find(|t| t.label == label) {
                        this.body.update(cx, |editor, cx| {
                            let value = editor.value().to_string();
                            editor.set_highlighter(body_type.language, cx);
                            editor.set_value(value, window, cx);
                        });
                    }
                    cx.emit(BodyEvent::Changed);
                }
            },
        )
        .detach();

        cx.subscribe_in(&body, window, |this: &mut Self, _, event, _window, cx| {
            if matches!(event, InputEvent::Change) {
                this.highlight_variables(cx);
                cx.emit(BodyEvent::Changed);
            }
        })
        .detach();

        let form = cx.new(|_| FormFields::new());
        cx.subscribe(&form, |_, _, _: &FormFieldsEvent, cx| {
            cx.emit(BodyEvent::Changed);
        })
        .detach();

        let variables =
            body.update(cx, |state, cx| state.create_range_decorations_collection(vec![], cx));

        Self {
            body,
            graphql_variables,
            variables,
            kind: kind_state,
            raw_format: raw_format_state,
            form,
        }
    }

    pub fn matches(&self, saved: &crate::fs::request::Body, cx: &App) -> bool {
        if self.body_type(cx) != saved.body_type {
            return false;
        }
        if self.is_graphql(cx) {
            return self.graphql_parts(cx) == graphql::split(&saved.body);
        }
        self.body.read(cx).value().as_ref() == saved.body
            && self.form.read(cx).matches(&saved.form, cx)
    }

    pub fn form_fields(&self, cx: &App) -> Vec<FormField> {
        self.form.read(cx).fields(cx)
    }

    pub fn form(&self) -> Entity<FormFields> {
        self.form.clone()
    }

    pub fn value(&self, cx: &App) -> String {
        if self.is_graphql(cx) {
            let (query, variables) = self.graphql_parts(cx);
            return graphql::join(&query, &variables);
        }
        self.body.read(cx).value().to_string()
    }

    fn graphql_parts(&self, cx: &App) -> (String, String) {
        (
            self.body.read(cx).value().to_string(),
            self.graphql_variables.read(cx).value().to_string(),
        )
    }

    pub fn graphql_variables_editor(&self) -> Entity<EditorState> {
        self.graphql_variables.clone()
    }

    pub fn is_graphql(&self, cx: &App) -> bool {
        self.kind(cx) == KIND_GRAPHQL
    }

    fn language(&self, cx: &App) -> &'static str {
        if self.is_graphql(cx) {
            return "graphql";
        }
        let format = self.body_type(cx);
        RAW_BODY_TYPES
            .iter()
            .find(|t| t.label == format)
            .map_or("json", |t| t.language)
    }

    fn match_highlighter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let language = self.language(cx);
        self.body.update(cx, |editor, cx| {
            let value = editor.value().to_string();
            editor.set_highlighter(language, cx);
            editor.set_value(value, window, cx);
        });
    }

    pub fn body_editor(&self) -> Entity<EditorState> {
        self.body.clone()
    }

    pub fn kind_select(&self) -> Entity<SelectState<Vec<String>>> {
        self.kind.clone()
    }

    pub fn raw_format_select(&self) -> Entity<SelectState<Vec<String>>> {
        self.raw_format.clone()
    }

    fn kind(&self, cx: &App) -> String {
        self.kind
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or_else(|| KIND_RAW.to_string())
    }

    pub fn is_raw(&self, cx: &App) -> bool {
        self.kind(cx) == KIND_RAW
    }

    pub fn format_on_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = match self.body_type(cx).as_str() {
            "JSON" => self.body.clone(),
            GRAPHQL_BODY_TYPE => self.graphql_variables.clone(),
            _ => return,
        };
        let text = editor.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        match format_json(&text) {
            Ok(pretty) => {
                if pretty != text {
                    editor.update(cx, |editor, cx| {
                        editor.set_value(pretty, window, cx);
                    });
                    cx.emit(BodyEvent::Changed);
                }
            }
            Err(err) => {
                crate::toast::root::ToastRoot::show_detail(
                    cx,
                    crate::toast::view::ToastVariant::Error,
                    "Cannot format body".into(),
                    err.into(),
                );
            }
        }
    }

    pub fn body_type(&self, cx: &App) -> String {
        match self.kind(cx).as_str() {
            KIND_FORM => FORM_BODY_TYPE.to_string(),
            KIND_MULTIPART => MULTIPART_BODY_TYPE.to_string(),
            KIND_GRAPHQL => GRAPHQL_BODY_TYPE.to_string(),
            _ => self
                .raw_format
                .read(cx)
                .selected_value()
                .cloned()
                .unwrap_or_else(|| "JSON".to_string()),
        }
    }

    pub fn highlight_variables(&self, cx: &mut App) {
        let text = self.body.read(cx).value();
        if !text.contains("{{") {
            self.variables.set(Vec::new(), cx);
            return;
        }
        let known = cx.theme().primary.alpha(0.16);
        let unknown = cx.theme().danger.alpha(0.16);
        let decorations = crate::fs::env::all_variable_spans(&text)
            .into_iter()
            .map(|(start, end, name)| {
                let color = if crate::fs::variables::is_defined(&name) {
                    known
                } else {
                    unknown
                };
                RangeDecoration::new(start..end)
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(color)
            })
            .collect();
        self.variables.set(decorations, cx);
    }

    pub fn load_from_json(
        &mut self,
        data: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(body) = data.get("body") else {
            return;
        };
        let body_type = body
            .get("body_type")
            .and_then(|v| v.as_str())
            .unwrap_or("JSON");
        let body_value = body.get("body").and_then(|v| v.as_str()).unwrap_or("");

        let kind = kind_for(body_type);
        let kind_row = BODY_KINDS.iter().position(|k| *k == kind).unwrap_or(0);
        let format_row = RAW_BODY_TYPES
            .iter()
            .position(|t| t.label == body_type)
            .unwrap_or(1);
        let graphql_body = body_type == GRAPHQL_BODY_TYPE;
        let language = match graphql_body {
            true => "graphql",
            false => RAW_BODY_TYPES[format_row].language,
        };
        let (body_value, graphql_variables) = match graphql_body {
            true => graphql::split(body_value),
            false => (body_value.to_string(), String::new()),
        };

        self.kind.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(kind_row)), window, cx);
        });
        self.raw_format.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::default().row(format_row)), window, cx);
        });
        self.body.update(cx, |editor, cx| {
            editor.set_highlighter(language, cx);
            editor.set_value(body_value, window, cx);
        });
        self.graphql_variables.update(cx, |editor, cx| {
            editor.set_value(graphql_variables, window, cx);
        });

        let saved_form: Vec<FormField> = body
            .get("form")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        self.form.update(cx, |form, cx| {
            form.load(&saved_form, window, cx);
        });
        self.highlight_variables(cx);
    }
}
