use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::edit::{Binding, Change, apply, same_binding};
use super::recorder::{KeystrokeRecorder, MODIFIER_KEYS, Purpose, RecorderEvent};
use super::rows::{Row, Source};
use super::{read_user_keymap, table, write_user_keymap};
use crate::command_palette::ranking::{fuzzy_match, humanize};
use crate::overlay::shell::OverlayPosition;
use crate::overlay::{OverlayRequest, OverlayRoot};
use crate::ui::button::Button;
use crate::ui::tokens::Tokens;

const WIDTH: Rems = rems(34.);
const INPUT_HEIGHT: Rems = rems(2.);
const MOST_SUGGESTIONS: usize = 6;
const BROKEN_FILE: &str = "keymap.json has a mistake. Fix it with Edit in JSON first.";

pub type OnSaved = Rc<dyn Fn(Binding, &mut Window, &mut App)>;

pub struct KeybindingDialog {
    editing: Option<Row>,
    on_saved: OnSaved,
    action: Entity<InputState>,
    picked: Option<String>,
    names: Vec<String>,
    suggestions: Vec<String>,
    keys: Entity<KeystrokeRecorder>,
    context: Entity<InputState>,
    conflict: Option<SharedString>,
    problem: Option<SharedString>,
    _stray_keys: Subscription,
}

pub fn open(editing: Option<Row>, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let dialog = cx.new(|cx| KeybindingDialog::new(editing, on_saved, window, cx));
    let content_dialog = dialog.clone();
    let focus_dialog = dialog.clone();
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content: Rc::new(move || content_dialog.clone().into_any_element()),
            on_cancel: None,
            autofocus: Some(Rc::new(move |window, _| {
                let dialog = focus_dialog.clone();
                window.on_next_frame(move |window, cx| dialog.update(cx, |dialog, cx| dialog.focus_first(window, cx)));
            })),
            width: WIDTH,
            backdrop_closable: true,
            position: OverlayPosition::TopCenter,
        },
    );
}

impl KeybindingDialog {
    fn new(editing: Option<Row>, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let action = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("Type an action name");
            match &editing {
                Some(row) => state.default_value(row.action.clone()),
                None => state,
            }
        });
        let context = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("Keybinding Context");
            match &editing {
                Some(row) => state.default_value(row.context.clone()),
                None => state,
            }
        });
        let keys = cx.new(|cx| KeystrokeRecorder::new(Purpose::Record, cx));
        if let Some(chord) = editing.as_ref().and_then(|row| row.chord.clone()) {
            keys.update(cx, |keys, cx| keys.set_chord(&chord, cx));
        }
        cx.subscribe_in(&action, window, |this: &mut Self, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value().to_string();
                this.picked = this.names.iter().find(|name| **name == query).cloned();
                this.suggestions = suggest(&this.names, &query);
                this.check_conflict(cx);
            }
        })
        .detach();
        cx.subscribe(&keys, |this: &mut Self, _, _: &RecorderEvent, cx| this.check_conflict(cx)).detach();
        cx.subscribe_in(&context, window, |this: &mut Self, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.check_conflict(cx),
            InputEvent::PressEnter { .. } => this.save(window, cx),
            _ => {}
        })
        .detach();
        let picked = editing.as_ref().map(|row| row.action.clone());
        let _stray_keys = catch_stray_shortcuts(cx);
        Self {
            editing,
            on_saved,
            action,
            picked,
            names: table::action_names(cx),
            suggestions: Vec::new(),
            keys,
            context,
            conflict: None,
            problem: None,
            _stray_keys,
        }
    }

    fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.editing {
            Some(_) => self.keys.update(cx, |keys, cx| keys.start(window, cx)),
            None => self.action.update(cx, |input, cx| input.focus(window, cx)),
        }
    }

    fn pick(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.action.update(cx, |input, cx| input.set_value(name.clone(), window, cx));
        self.picked = Some(name);
        self.suggestions.clear();
        self.keys.update(cx, |keys, cx| keys.start(window, cx));
        cx.notify();
    }

    fn binding(&self, cx: &App) -> Option<Binding> {
        let chord = self.keys.read(cx).chord();
        let action = self.picked.clone()?;
        (!chord.is_empty()).then(|| Binding {
            context: self.context.read(cx).value().trim().to_string(),
            chord,
            action,
            args: self
                .editing
                .as_ref()
                .and_then(|row| row.args.as_deref())
                .and_then(|args| serde_json::from_str(args).ok()),
        })
    }

    fn check_conflict(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        let chord = self.keys.read(cx).chord();
        let editing = self.editing.clone();
        let matching = table::rows(cx)
            .into_iter()
            .filter(|row| !chord.is_empty() && row.chord.as_deref() == Some(chord.as_str()))
            .filter(|row| editing.as_ref() != Some(row))
            .count();
        self.conflict = (matching > 0).then(|| match matching {
            1 => "There is 1 binding with the same keystrokes.".into(),
            count => format!("There are {count} bindings with the same keystrokes.").into(),
        });
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(new) = self.binding(cx) else {
            self.problem = Some(match self.picked {
                None => "Pick an action from the list.".into(),
                Some(_) => "Record the keystrokes first.".into(),
            });
            return cx.notify();
        };
        if !new.context.is_empty() && KeyBindingContextPredicate::parse(&new.context).is_err() {
            self.problem = Some("That context can't be read.".into());
            return cx.notify();
        }
        let unchanged = self.editing.as_ref().is_some_and(|row| row.chord.is_some() && same_binding(&binding_of(row), &new));
        if unchanged {
            return OverlayRoot::hide(cx, window, false);
        }
        let exists = table::rows(cx)
            .iter()
            .filter(|row| row.source == Some(Source::User) && row.chord.is_some())
            .any(|row| same_binding(&binding_of(row), &new));
        if exists {
            self.problem = Some("This keybinding already exists.".into());
            return cx.notify();
        }
        let change = match &self.editing {
            Some(row) if row.chord.is_some() => Change::Edit {
                old: binding_of(row),
                yours: row.source == Some(Source::User),
                new: new.clone(),
            },
            _ => Change::Create(new.clone()),
        };
        let Ok(text) = apply(&read_user_keymap(), &change) else {
            self.problem = Some(BROKEN_FILE.into());
            return cx.notify();
        };
        if let Err(error) = write_user_keymap(&text, cx) {
            self.problem = Some(error.to_string().into());
            return cx.notify();
        }
        let on_saved = self.on_saved.clone();
        OverlayRoot::hide(cx, window, false);
        on_saved(new, window, cx);
    }

    fn render_suggestions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        v_flex()
            .when(!self.suggestions.is_empty(), |this| {
                this.p_1()
                    .rounded_md()
                    .border_1()
                    .border_color(t.border_variant)
                    .bg(t.elevated_surface_background)
            })
            .children(self.suggestions.iter().cloned().enumerate().map(|(ix, name)| {
                let label = humanize(&name);
                div()
                    .id(("suggestion", ix))
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|this| this.bg(t.ghost_element_hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.pick(name.clone(), window, cx)))
                    .child(label)
            }))
    }
}

fn catch_stray_shortcuts(cx: &mut Context<KeybindingDialog>) -> Subscription {
    let dialog = cx.weak_entity();
    cx.intercept_keystrokes(move |event, window, cx| {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let shortcut = modifiers.control || modifiers.alt || modifiers.platform;
        if !shortcut || MODIFIER_KEYS.contains(&keystroke.key.as_str()) || !OverlayRoot::is_open(cx) {
            return;
        }
        let Some(dialog) = dialog.upgrade() else {
            return;
        };
        let (keys, typing) = {
            let dialog = dialog.read(cx);
            let typing = dialog.action.read(cx).focus_handle(cx).is_focused(window)
                || dialog.context.read(cx).focus_handle(cx).is_focused(window);
            (dialog.keys.clone(), typing)
        };
        if typing || keys.read(cx).is_recording() {
            return;
        }
        let stroke = keystroke.unparse(cx.platform_info().os);
        keys.update(cx, |keys, cx| keys.record_from(stroke, window, cx));
        cx.stop_propagation();
    })
}

pub fn binding_of(row: &Row) -> Binding {
    Binding {
        context: row.context.clone(),
        chord: row.chord.clone().unwrap_or_default(),
        action: row.action.clone(),
        args: row.args.as_deref().and_then(|args| serde_json::from_str(args).ok()),
    }
}

fn suggest(names: &[String], query: &str) -> Vec<String> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    names
        .iter()
        .filter(|name| name.as_str() != query)
        .filter(|name| fuzzy_match(query, &humanize(name)).is_some() || fuzzy_match(query, name).is_some())
        .take(MOST_SUGGESTIONS)
        .cloned()
        .collect()
}

fn field(label: &'static str) -> Div {
    v_flex().gap_1().child(div().child(label))
}

fn input_box(input: &Entity<InputState>, window: &Window, cx: &App) -> impl IntoElement {
    let t = Tokens::of(cx);
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    h_flex()
        .min_h(INPUT_HEIGHT)
        .px_2()
        .rounded_md()
        .bg(t.background)
        .border_1()
        .border_color(if focused { t.border_focused } else { t.border_variant })
        .child(Input::new(input).appearance(false).px_0())
}

impl Render for KeybindingDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        let title = match &self.editing {
            Some(row) if row.chord.is_some() => row.title(),
            _ => "Create Keybinding".to_string(),
        };
        let creating = self.editing.as_ref().is_none_or(|row| row.chord.is_none());
        let action_field = creating.then(|| {
            field("Action")
                .child(input_box(&self.action, window, cx))
                .child(self.render_suggestions(cx))
        });
        let message = self
            .problem
            .clone()
            .map(|problem| (problem, cx.theme().danger))
            .or_else(|| self.conflict.clone().map(|conflict| (conflict, t.text_muted)));
        v_flex()
            .id("keybinding-dialog")
            .key_context("KeybindingDialog")
            .w_full()
            .text_sm()
            .child(
                h_flex().px_3().pt_2().pb_1().child(
                    div()
                        .pb_1p5()
                        .mb_1()
                        .border_b_1()
                        .border_color(t.border_variant)
                        .child(title),
                ),
            )
            .child(
                v_flex()
                    .px_3()
                    .pb_2()
                    .gap_2p5()
                    .children(action_field)
                    .child(field("Edit Keystroke").child(self.keys.clone()).children(message.map(|(text, color)| {
                        div().text_xs().text_color(color).child(text)
                    })))
                    .child(field("Edit Context").child(input_box(&self.context, window, cx))),
            )
            .child(
                h_flex()
                    .p_2()
                    .gap_1()
                    .justify_end()
                    .border_t_1()
                    .border_color(t.border_variant)
                    .child(Button::new("cancel", "Cancel").on_click(|_, window, cx| OverlayRoot::hide(cx, window, true)))
                    .child(Button::new("save", "Save").on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))),
            )
    }
}
