use std::time::Duration;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::rows::chord_text;
use crate::ui::IconName;
use crate::ui::tokens::Tokens;

const MOST_STROKES: usize = 3;
const STOP_PRESSES: usize = 3;
const STOP_KEY: &str = "escape";
pub const MODIFIER_KEYS: [&str; 9] = ["", "shift", "control", "ctrl", "alt", "platform", "cmd", "win", "function"];
const SIDE_WIDTH: Pixels = px(64.);
const DOT: Pixels = px(8.);
const PULSE: Duration = Duration::from_secs(2);

pub enum RecorderEvent {
    Changed,
    ToggleExact,
}

pub enum Purpose {
    Record,
    Search,
}

pub struct KeystrokeRecorder {
    focus: FocusHandle,
    purpose: Purpose,
    strokes: Vec<String>,
    previous: Vec<String>,
    recording: bool,
    escapes: usize,
    exact: Option<bool>,
    _intercept: Option<Subscription>,
    _blur: Option<Subscription>,
}

impl EventEmitter<RecorderEvent> for KeystrokeRecorder {}

impl Focusable for KeystrokeRecorder {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl KeystrokeRecorder {
    pub fn new(purpose: Purpose, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            purpose,
            strokes: Vec::new(),
            previous: Vec::new(),
            recording: false,
            escapes: 0,
            exact: None,
            _intercept: None,
            _blur: None,
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn record_from(&mut self, stroke: String, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx);
        self.take(stroke, cx);
    }

    pub fn strokes(&self) -> &[String] {
        &self.strokes
    }

    pub fn chord(&self) -> String {
        if self.strokes.is_empty() { self.previous.join(" ") } else { self.strokes.join(" ") }
    }

    pub fn set_chord(&mut self, chord: &str, cx: &mut Context<Self>) {
        self.previous = chord.split_whitespace().map(str::to_string).collect();
        cx.notify();
    }

    pub fn set_exact(&mut self, exact: Option<bool>, cx: &mut Context<Self>) {
        self.exact = exact;
        cx.notify();
    }

    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.strokes.is_empty() {
            self.previous = std::mem::take(&mut self.strokes);
        }
        self.recording = true;
        self.escapes = 0;
        window.focus(&self.focus, cx);
        self._blur = Some(cx.on_blur(&self.focus, window, |this, _, cx| this.stop(cx)));
        let recorder = cx.weak_entity();
        let focus = self.focus.clone();
        self._intercept = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if !focus.is_focused(window) {
                recorder.update(cx, |recorder, cx| recorder.stop(cx)).ok();
                return;
            }
            if MODIFIER_KEYS.contains(&event.keystroke.key.as_str()) {
                return;
            }
            let stroke = event.keystroke.unparse(cx.platform_info().os);
            let taken = recorder
                .update(cx, |recorder, cx| recorder.take(stroke, cx))
                .unwrap_or(false);
            if taken {
                cx.stop_propagation();
            }
        }));
        cx.emit(RecorderEvent::Changed);
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.recording = false;
        self._intercept = None;
        self._blur = None;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.strokes.clear();
        self.escapes = 0;
        cx.emit(RecorderEvent::Changed);
        cx.notify();
    }

    fn take(&mut self, stroke: String, cx: &mut Context<Self>) -> bool {
        if !self.recording {
            return false;
        }
        if stroke == STOP_KEY {
            self.escapes += 1;
            if self.escapes == STOP_PRESSES {
                let kept = self.strokes.len().saturating_sub(STOP_PRESSES - 1);
                self.strokes.truncate(kept);
                self.stop(cx);
                cx.emit(RecorderEvent::Changed);
                return true;
            }
        } else {
            self.escapes = 0;
        }
        if self.strokes.len() == MOST_STROKES {
            self.strokes.clear();
        }
        self.strokes.push(stroke);
        cx.emit(RecorderEvent::Changed);
        cx.notify();
        true
    }

    fn shown_strokes(&self) -> Vec<String> {
        match (self.strokes.is_empty(), self.recording) {
            (false, _) => self.strokes.clone(),
            (true, false) => self.previous.clone(),
            (true, true) => Vec::new(),
        }
    }

    fn render_badge(&self, cx: &App) -> AnyElement {
        let t = Tokens::of(cx);
        let (label, color) = match self.purpose {
            Purpose::Record => ("REC", cx.theme().danger),
            Purpose::Search => ("SEARCH", t.text_accent),
        };
        h_flex()
            .h_4()
            .pl_1()
            .pr_1()
            .gap_1()
            .border_1()
            .border_color(t.border)
            .bg(t.background.blend(t.text_accent.opacity(0.1)))
            .rounded_sm()
            .child(
                div().size(DOT).rounded_full().bg(color).with_animation(
                    "recording-pulse",
                    Animation::new(PULSE).repeat().with_easing(pulsating_between(0.4, 0.8)),
                    move |dot, delta| dot.bg(color.opacity(delta)),
                ),
            )
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color).child(label))
            .into_any_element()
    }

    fn render_button(
        &self,
        id: &'static str,
        icon: IconName,
        tooltip: &'static str,
        color: Hsla,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = Tokens::of(cx);
        div()
            .id(id)
            .p_1()
            .rounded_sm()
            .cursor_pointer()
            .hover(|this| this.bg(t.ghost_element_hover))
            .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                on_click(this, window, cx);
            }))
            .child(Icon::new(icon).small().text_color(color))
            .into_any_element()
    }

    fn render_exact(&self, exact: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = Tokens::of(cx);
        div()
            .id("exact-match")
            .p_1()
            .rounded_sm()
            .cursor_pointer()
            .when(exact, |this| this.bg(t.ghost_element_selected))
            .hover(|this| this.bg(t.ghost_element_hover))
            .tooltip(|window, cx| Tooltip::new("Toggle Exact Match Mode").build(window, cx))
            .on_click(cx.listener(|_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(RecorderEvent::ToggleExact);
            }))
            .child(Icon::new(IconName::CaseSensitive).small().text_color(if exact { t.text } else { t.text_muted }))
            .into_any_element()
    }
}

impl Render for KeystrokeRecorder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        let focused = self.focus.is_focused(window);
        let recording = self.recording && focused;
        let searching = matches!(self.purpose, Purpose::Search);
        let idle_color = if focused { t.text } else { t.text_muted };
        let is_mac = cfg!(target_os = "macos");
        let keys = self.shown_strokes();
        let action_button = if recording {
            self.render_button(
                "stop",
                IconName::StopFilled,
                if searching { "Stop Searching" } else { "Stop Recording" },
                cx.theme().danger,
                |this, _, cx| this.stop(cx),
                cx,
            )
        } else {
            self.render_button(
                "record",
                if searching { IconName::Search } else { IconName::Play },
                if searching { "Start Searching" } else { "Start Recording" },
                idle_color,
                |this, window, cx| this.start(window, cx),
                cx,
            )
        };
        let exact = self.exact.map(|exact| self.render_exact(exact, cx));
        let clear = recording.then(|| {
            self.render_button("clear", IconName::Delete, "Clear Keystrokes", idle_color, |this, _, cx| this.clear(cx), cx)
        });
        let badge = recording.then(|| self.render_badge(cx));
        h_flex()
            .id("keystroke-recorder")
            .track_focus(&self.focus)
            .py_2()
            .px_3()
            .gap_2()
            .min_h_10()
            .w_full()
            .justify_between()
            .rounded_md()
            .overflow_hidden()
            .bg(if recording { t.background.blend(t.text_accent.opacity(0.1)) } else { t.background })
            .border_1()
            .border_color(if focused { t.border_focused } else { t.border_variant })
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.recording || !this.focus.is_focused(window) {
                    this.start(window, cx);
                }
            }))
            .child(
                h_flex()
                    .w(SIDE_WIDTH)
                    .flex_none()
                    .children(badge),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .gap_1()
                    .text_size(rems(0.875))
                    .text_color(t.text)
                    .children(keys.iter().map(|stroke| div().child(chord_text(stroke, is_mac)))),
            )
            .child(
                h_flex()
                    .w(SIDE_WIDTH)
                    .flex_none()
                    .gap_0p5()
                    .justify_end()
                    .child(action_button)
                    .children(exact)
                    .children(clear),
            )
    }
}
