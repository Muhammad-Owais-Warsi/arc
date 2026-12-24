use gpui_kit::component::input::{EditorState, TabSize};
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use gpui_kit::*;

use crate::http::Response;

use super::json_highlighter;

const ASYNC_PRETTY_THRESHOLD: usize = 16_384;
const MAX_PRETTY_BYTES: usize = 1_500_000;

#[derive(Clone)]
pub struct ResponsePanel {
    pub(super) show: bool,
    pub(super) stream: super::stream::Stream,
    selected_config: usize,
    body: Entity<EditorState>,
    pub(super) data: Option<Response>,
    formatting: bool,
    format_id: u64,
    language: &'static str,
    image: Option<Arc<Image>>,
    notice: Option<SharedString>,
    hex: bool,
    html_preview: bool,
}

impl ResponsePanel {
    pub fn image(&self) -> Option<Arc<Image>> {
        self.image.clone()
    }

    pub fn notice(&self) -> Option<SharedString> {
        self.notice.clone()
    }

    pub fn binary(&self) -> Option<(SharedString, SharedString)> {
        let data = self.data.as_ref()?;
        data.body.raw.as_ref()?;
        let kind = crate::http::response::describe(&data.body.content_type);
        Some((
            kind.into(),
            format!(
                "{} · {}",
                data.body.content_type,
                Self::format_size(data.body.response_size)
            )
            .into(),
        ))
    }

    pub fn is_html(&self) -> bool {
        self.data.as_ref().is_some_and(|data| {
            matches!(
                data.body
                    .content_type
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim(),
                "text/html" | "application/xhtml+xml"
            )
        })
    }

    pub fn html_preview(&self) -> bool {
        self.html_preview
    }

    pub fn toggle_html_preview(&mut self, cx: &mut Context<Self>) {
        self.html_preview = !self.html_preview;
        cx.notify();
    }

    pub fn html_source(&self) -> Option<SharedString> {
        self.data
            .as_ref()
            .map(|data| data.body.body.clone().into())
    }

    pub fn hex_open(&self) -> bool {
        self.hex
    }

    pub fn toggle_hex(&mut self, cx: &mut Context<Self>) {
        self.hex = !self.hex;
        cx.notify();
    }

    pub fn hex_text(&self) -> Option<SharedString> {
        let raw = self.data.as_ref()?.body.raw.as_ref()?;
        Some(crate::http::response::hex_dump(raw, HEX_LIMIT).into())
    }

    pub fn body_file(&self) -> Option<(String, Vec<u8>)> {
        let data = self.data.as_ref()?;
        let raw = data.body.raw.as_ref()?;
        let name = format!(
            "response.{}",
            crate::http::response::extension_for(&data.body.content_type)
        );
        Some((name, raw.to_vec()))
    }

    pub fn save_body(&self, cx: &mut Context<Self>) {
        let Some((name, raw)) = self.body_file() else {
            return;
        };
        cx.spawn(async move |_, cx| {
            let Some(handle) = rfd::AsyncFileDialog::new()
                .set_file_name(&name)
                .save_file()
                .await
            else {
                return;
            };
            let path = handle.path().to_path_buf();
            let written = cx
                .background_executor()
                .spawn(async move { std::fs::write(&path, raw) })
                .await;
            let _ = cx.update(|cx| match written {
                Ok(()) => crate::toast::root::ToastRoot::show(
                    cx,
                    crate::toast::view::ToastVariant::Success,
                    "Response saved".into(),
                ),
                Err(err) => crate::toast::root::ToastRoot::show_detail(
                    cx,
                    crate::toast::view::ToastVariant::Error,
                    "Could not save response".into(),
                    err.to_string().into(),
                ),
            });
        })
        .detach();
    }
}

const HEX_LIMIT: usize = 64 * 1024;

fn image_format_for(content_type: &str) -> Option<ImageFormat> {
    match content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/png" => Some(ImageFormat::Png),
        "image/jpeg" | "image/jpg" => Some(ImageFormat::Jpeg),
        "image/gif" => Some(ImageFormat::Gif),
        "image/webp" => Some(ImageFormat::Webp),
        "image/bmp" => Some(ImageFormat::Bmp),
        "image/svg+xml" => Some(ImageFormat::Svg),
        _ => None,
    }
}

impl ResponsePanel {
    fn pretty_print_body(raw: String) -> String {
        serde_json::from_str::<serde_json::Value>(&raw)
            .ok()
            .and_then(|json| serde_json::to_string_pretty(&json).ok())
            .unwrap_or(raw)
    }

    fn body_editor_for(
        language: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorState> {
        cx.new(|cx| {
            let mut editor = EditorState::new(window, cx)
                .language(language)
                .folding(true)
                .line_number(true)
                .tab_size(TabSize {
                    tab_size: 10,
                    hard_tabs: false,
                })
                .default_value("");
            if language == json_highlighter::LANGUAGE {
                editor.set_highlighter_factory(json_highlighter::factory(), cx);
            }
            editor
        })
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let body = Self::body_editor_for(json_highlighter::LANGUAGE, window, cx);

        Self {
            show: false,
            stream: Default::default(),
            selected_config: 0,
            body,
            data: None,
            formatting: false,
            format_id: 0,
            language: "json",
            image: None,
            notice: None,
            hex: false,
            html_preview: false,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.show
    }

    pub fn has_response(&self) -> bool {
        self.data.is_some()
    }

    pub fn selected_tab(&self) -> usize {
        self.selected_config
    }

    pub fn select_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected_config = ix;
        cx.notify();
    }

    pub fn is_formatting(&self) -> bool {
        self.formatting
    }

    pub fn body_editor(&self) -> Entity<EditorState> {
        self.body.clone()
    }

    pub fn response_data(&self) -> Option<&Response> {
        self.data.as_ref()
    }

    pub fn set_shown(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show != show {
            self.show = show;
            cx.notify();
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.show = !self.show;
        cx.notify();
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        if self.show {
            return;
        }
        self.show = true;
        cx.notify();
    }

    pub fn format_size(bytes: usize) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = KB * 1024.0;

        let bytes = bytes as f64;

        if bytes >= MB {
            format!("{:.2} MB", bytes / MB)
        } else if bytes >= KB {
            format!("{:.2} KB", bytes / KB)
        } else {
            format!("{:.0} B", bytes)
        }
    }

    pub fn set_response(
        &mut self,
        response: Response,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let language = crate::http::response::highlighter_for(&response.body.content_type);
        if self.language != language {
            let json = json_highlighter::LANGUAGE;
            if (self.language == json) != (language == json) {
                self.body = Self::body_editor_for(language, window, cx);
            } else {
                let body = self.body.clone();
                body.update(cx, |editor, cx| editor.set_highlighter(language, cx));
            }
            self.language = language;
        }

        self.image = None;
        self.notice = None;
        self.hex = false;
        self.html_preview = false;
        self.finish_stream(&response.body.body, &response.body.content_type, response.duration);

        let textual = crate::http::response::is_textual(&response.body.content_type);
        if let Some(bytes) = response.body.raw.clone() {
            match image_format_for(&response.body.content_type) {
                Some(format) => {
                    self.image = Some(Arc::new(Image::from_bytes(
                        format,
                        bytes.as_ref().clone(),
                    )));
                }
                None => {
                    self.notice = Some(
                        format!(
                            "{} · {}",
                            response.body.content_type,
                            Self::format_size(response.body.response_size)
                        )
                        .into(),
                    );
                }
            }
        }

        if self.image.is_some() || self.notice.is_some() {
            self.body
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.data = Some(response);
            self.show = true;
            self.formatting = false;
            cx.notify();
            return;
        }

        let raw = response.body.body.clone();
        let looks_json = matches!(raw.trim_start().chars().next(), Some('{') | Some('['));
        let formattable = language == "json" && looks_json && raw.len() < MAX_PRETTY_BYTES;

        self.format_id += 1;
        let my_id = self.format_id;
        self.data = Some(response);
        self.show = true;

        if raw.len() < ASYNC_PRETTY_THRESHOLD || !formattable {
            let body_text = if formattable {
                Self::pretty_print_body(raw)
            } else {
                raw
            };
            self.body
                .update(cx, |state, cx| state.set_value(body_text, window, cx));
            self.formatting = false;
            cx.notify();
            return;
        }
        self.formatting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let pretty = cx
                .background_executor()
                .spawn(async move { Self::pretty_print_body(raw) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.format_id != my_id {
                    return;
                }
                this.formatting = false;
                this.body
                    .update(cx, |state, cx| state.set_value(pretty, window, cx));
                cx.notify();
            });
        })
        .detach();
    }
}
