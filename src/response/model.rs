use gpui_kit::component::diff::{DiffFile, DiffState};
use gpui_kit::component::input::{EditorState, TabSize};
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use gpui_kit::*;

use crate::fs::history::Summary;
use crate::http::Response;
use crate::settings::AppSettings;

use super::json_highlighter::{self, KnownFolds, folds_of};
use super::json_pretty::{has_long_lines, pretty};

const ASYNC_PREPARE_THRESHOLD: usize = 16_384;
const ALWAYS_PRETTY_BYTES: usize = 1_500_000;
const LONGEST_KEPT_LINE: usize = 4_096;
const LARGEST_WRAPPED_BODY: usize = 2_000_000;
const LARGEST_SHOWN_AT_ONCE: usize = 100 * 1024 * 1024;

#[derive(Clone)]
pub struct ResponsePanel {
    pub(super) show: bool,
    pub(super) stream: super::stream::Stream,
    selected_config: usize,
    body: Entity<EditorState>,
    known_folds: KnownFolds,
    wrapping: bool,
    held_back: Option<(String, bool)>,
    pub(super) data: Option<Response>,
    formatting: bool,
    format_id: u64,
    language: &'static str,
    image: Option<Arc<Image>>,
    notice: Option<SharedString>,
    hex: bool,
    html_preview: bool,
    place: Option<PathBuf>,
    history: Vec<Summary>,
    viewing: Option<Summary>,
    latest: Option<Response>,
    comparing: bool,
    compare: Entity<DiffState>,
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
        let raw = match data.body.raw.as_ref() {
            Some(raw) => raw.to_vec(),
            None if !data.body.body.is_empty() => data.body.body.as_bytes().to_vec(),
            None => return None,
        };
        let name = format!(
            "response.{}",
            crate::http::response::extension_for(&data.body.content_type)
        );
        Some((name, raw))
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
    fn prepare(raw: String, json: bool) -> (String, Option<Vec<(usize, usize)>>) {
        if !json {
            return (raw, None);
        }
        let reflow = raw.len() < ALWAYS_PRETTY_BYTES || has_long_lines(&raw, LONGEST_KEPT_LINE);
        let text = reflow.then(|| pretty(&raw)).flatten().unwrap_or(raw);
        let folds = folds_of(&text);
        (text, Some(folds))
    }

    fn show_prepared(
        &mut self,
        (text, folds): (String, Option<Vec<(usize, usize)>>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        *self.known_folds.borrow_mut() = folds.map(|folds| (text.len(), folds));
        let wrap = text.len() <= LARGEST_WRAPPED_BODY;
        let was_wrapping = std::mem::replace(&mut self.wrapping, wrap);
        self.body.update(cx, |state, cx| {
            if was_wrapping && !wrap {
                state.set_soft_wrap(false, window, cx);
            }
            state.set_value(text, window, cx);
            if wrap && !was_wrapping {
                state.set_soft_wrap(true, window, cx);
            }
        });
        self.formatting = false;
        cx.notify();
    }

    fn body_editor_for(
        language: &'static str,
        known_folds: &KnownFolds,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorState> {
        cx.new(|cx| {
            let mut editor = EditorState::new(window, cx)
                .language(language)
                .folding(true)
                .soft_wrap(true)
                .line_number(true)
                .tab_size(TabSize {
                    tab_size: 10,
                    hard_tabs: false,
                })
                .default_value("");
            if language == json_highlighter::LANGUAGE {
                editor.set_highlighter_factory(json_highlighter::factory(known_folds.clone()), cx);
            }
            editor
        })
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let known_folds = KnownFolds::default();
        let body = Self::body_editor_for(json_highlighter::LANGUAGE, &known_folds, window, cx);
        let compare = cx.new(|cx| DiffState::new(Vec::new(), cx));
        let highlighter = crate::git_panel::diff_page::json_highlighter(cx);
        compare.update(cx, |diff, cx| diff.set_syntax_highlighter(highlighter, cx));
        cx.observe(&compare, |_, _, cx| cx.notify()).detach();

        Self {
            show: false,
            stream: Default::default(),
            selected_config: 0,
            body,
            known_folds,
            wrapping: true,
            held_back: None,
            data: None,
            formatting: false,
            format_id: 0,
            language: "json",
            image: None,
            notice: None,
            hex: false,
            html_preview: false,
            place: None,
            history: Vec::new(),
            viewing: None,
            latest: None,
            comparing: false,
            compare,
        }
    }

    pub fn keeps_history(&self) -> bool {
        self.place.is_some()
    }

    pub fn history(&self) -> &[Summary] {
        &self.history
    }

    pub fn viewing(&self) -> Option<&Summary> {
        self.viewing.as_ref()
    }

    pub fn is_comparing(&self) -> bool {
        self.comparing
    }

    pub fn compare_state(&self) -> Entity<DiffState> {
        self.compare.clone()
    }

    pub fn set_place(&mut self, place: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if self.place == place {
            return;
        }
        self.place = place.clone();
        self.history = place.as_deref().map(crate::fs::history::list).unwrap_or_default();
        cx.notify();
        let Some(place) = place.filter(|_| self.data.is_none() && !self.history.is_empty()) else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { crate::fs::history::latest(&place) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(saved) = found.filter(|_| this.data.is_none()) {
                    this.show(super::history::response_of(saved), window, cx);
                }
            });
        })
        .detach();
    }

    pub fn follow_place(&mut self, place: PathBuf, cx: &mut Context<Self>) {
        self.place = Some(place);
        cx.notify();
    }

    pub fn record(&mut self, cx: &mut Context<Self>) {
        let keep = AppSettings::global(cx).playground.request_playground.response_history;
        let (Some(place), Some(response)) = (self.place.clone(), self.data.as_ref()) else {
            return;
        };
        if keep == 0 || response.status_code == 0 {
            return;
        }
        let saved = super::history::saved_of(response, crate::fs::env::read_active(), super::history::now_millis());
        cx.spawn(async move |this, cx| {
            let history = cx
                .background_executor()
                .spawn(async move { crate::fs::history::add(&place, saved, keep) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.history = history;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn show_past(&mut self, summary: Summary, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.place.clone() else {
            return;
        };
        if self.history.first().is_some_and(|newest| newest.id == summary.id) && self.viewing.is_some() {
            self.back_to_latest(window, cx);
            return;
        }
        let id = summary.id;
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { crate::fs::history::load(&place, id) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(saved) = found else {
                    return;
                };
                if this.viewing.is_none() {
                    this.latest = this.data.clone();
                }
                this.comparing = false;
                this.show(super::history::response_of(saved), window, cx);
                this.viewing = Some(summary);
            });
        })
        .detach();
    }

    pub fn back_to_latest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.viewing = None;
        self.comparing = false;
        if let Some(latest) = self.latest.take() {
            self.show(latest, window, cx);
        }
        cx.notify();
    }

    pub fn can_compare(&self) -> bool {
        self.viewing.is_some() && self.latest.is_some()
    }

    pub fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.comparing {
            self.comparing = false;
            cx.notify();
            return;
        }
        let (Some(past), Some(latest)) = (self.data.as_ref(), self.latest.as_ref()) else {
            return;
        };
        let patch = super::history::patch(past, latest);
        let files = DiffFile::parse(&patch).unwrap_or_default();
        self.compare.update(cx, |diff, cx| diff.set_files(files, cx));
        self.comparing = true;
        cx.notify();
    }

    pub fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.place.as_deref() {
            crate::fs::history::clear(place);
        }
        self.history.clear();
        if self.viewing.is_some() {
            self.back_to_latest(window, cx);
        }
        cx.notify();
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
        self.viewing = None;
        self.latest = None;
        self.comparing = false;
        self.show(response, window, cx);
    }

    fn show(&mut self, response: Response, window: &mut Window, cx: &mut Context<Self>) {
        let language = crate::http::response::highlighter_for(&response.body.content_type);
        if self.language != language {
            let json = json_highlighter::LANGUAGE;
            if (self.language == json) != (language == json) {
                self.body = Self::body_editor_for(language, &self.known_folds, window, cx);
                self.wrapping = true;
            } else {
                let body = self.body.clone();
                body.update(cx, |editor, cx| editor.set_highlighter(language, cx));
            }
            self.language = language;
        }

        self.image = None;
        self.notice = None;
        self.held_back = None;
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
        let json = language == json_highlighter::LANGUAGE
            && matches!(raw.trim_start().chars().next(), Some('{') | Some('['));

        self.format_id += 1;
        self.data = Some(response);
        self.show = true;
        if raw.len() > LARGEST_SHOWN_AT_ONCE {
            self.held_back = Some((raw, json));
            self.formatting = false;
            self.body.update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        self.prepare_and_show(raw, json, window, cx);
    }

    pub fn held_back_size(&self) -> Option<usize> {
        self.held_back.as_ref().map(|(raw, _)| raw.len())
    }

    pub fn show_held_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((raw, json)) = self.held_back.take() {
            self.prepare_and_show(raw, json, window, cx);
        }
    }

    fn prepare_and_show(&mut self, raw: String, json: bool, window: &mut Window, cx: &mut Context<Self>) {
        let my_id = self.format_id;
        if raw.len() < ASYNC_PREPARE_THRESHOLD {
            self.show_prepared(Self::prepare(raw, json), window, cx);
            return;
        }
        self.formatting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_executor()
                .spawn(async move { Self::prepare(raw, json) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.format_id == my_id {
                    this.show_prepared(prepared, window, cx);
                }
            });
        })
        .detach();
    }
}
