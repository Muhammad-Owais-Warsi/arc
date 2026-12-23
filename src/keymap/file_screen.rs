use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::input::{Editor, EditorState, InputEvent, TabSize};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::actions::settings::SaveSettingsFile;
use crate::dock::tabs::Playground;
use crate::playground::actions::SaveRequest;
use crate::toast::root::ToastRoot;
use crate::toast::view::ToastVariant;
use crate::ui::IconName;

use super::{KeymapFile, default_keymap_text, read_user_keymap, write_user_keymap};

#[derive(Clone, Copy, PartialEq)]
pub enum KeymapText {
    User,
    Default,
}

impl KeymapText {
    fn label(self) -> &'static str {
        match self {
            Self::User => "keymap.json",
            Self::Default => "Default Key Bindings",
        }
    }

    fn read(self) -> String {
        match self {
            Self::User => read_user_keymap(),
            Self::Default => default_keymap_text(),
        }
    }
}

pub struct KeymapFileScreen {
    kind: KeymapText,
    focus: FocusHandle,
    editor: Entity<EditorState>,
    dirty: bool,
}

impl KeymapFileScreen {
    pub fn new(kind: KeymapText, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let content = kind.read();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .tab_size(TabSize {
                    tab_size: 2,
                    hard_tabs: false,
                })
                .language("json")
                .line_number(true)
                .default_value(&content)
        });
        cx.subscribe_in(&editor, window, |this: &mut Self, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) && this.kind == KeymapText::User {
                this.dirty = true;
                cx.notify();
            }
        })
        .detach();
        let focus = cx.focus_handle();
        cx.on_focus_in(&focus, window, |this: &mut Self, window, cx| this.refresh(window, cx))
            .detach();
        Self {
            kind,
            focus,
            editor,
            dirty: false,
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty {
            return;
        }
        let on_disk = self.kind.read();
        if on_disk != self.editor.read(cx).value().as_ref() {
            self.editor.update(cx, |editor, cx| editor.set_value(on_disk, window, cx));
            self.dirty = false;
            cx.notify();
        }
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.kind == KeymapText::Default {
            return;
        }
        let text = self.editor.read(cx).value().to_string();
        if let Err(error) = KeymapFile::parse(&text) {
            ToastRoot::show_detail(cx, ToastVariant::Error, "Invalid keymap file".into(), error.to_string().into());
            return;
        }
        if let Err(error) = write_user_keymap(&text, cx) {
            ToastRoot::show_detail(cx, ToastVariant::Error, "Could not write keymap.json".into(), error.to_string().into());
            return;
        }
        self.dirty = false;
        ToastRoot::show(cx, ToastVariant::Success, "Keymap saved".into());
        cx.notify();
    }
}

impl Panel for KeymapFileScreen {
    fn panel_name(&self) -> &'static str {
        match self.kind {
            KeymapText::User => "keymap-file",
            KeymapText::Default => "default-keymap",
        }
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for KeymapFileScreen {}

impl Focusable for KeymapFileScreen {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for KeymapFileScreen {
    fn tab_label(&self, _cx: &App) -> SharedString {
        self.kind.label().into()
    }

    fn tab_prefix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        (self.kind == KeymapText::Default).then(|| {
            gpui_kit::component::Icon::new(IconName::Lock)
                .xsmall()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        })
    }

    fn has_unsaved_changes(&self, _cx: &App) -> bool {
        self.dirty
    }

    fn save_changes(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.save(cx);
    }

    fn discard_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dirty = false;
        self.refresh(window, cx);
    }

    fn tab_suffix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.dirty.then(|| crate::ui::dirty_dot(cx).into_any_element())
    }
}

impl Render for KeymapFileScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(self.kind.label())
            .key_context("KeymapFile")
            .on_action(cx.listener(|this, _: &SaveSettingsFile, _, cx| this.save(cx)))
            .on_action(cx.listener(|this, _: &SaveRequest, _, cx| this.save(cx)))
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.kind.label()),
            )
            .child(
                Editor::new(&self.editor)
                    .flex_1()
                    .readonly(self.kind == KeymapText::Default)
                    .appearance(false)
                    .bordered(false),
            )
    }
}
