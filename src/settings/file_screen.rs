
use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Editor, EditorState, InputEvent, TabSize};
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, Theme, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::dock::tabs::Playground;
use crate::fs;
use crate::actions::settings::SaveSettingsFile;
use crate::settings::AppSettings;
use crate::toast::root::ToastRoot;
use crate::toast::view::ToastVariant;
use crate::ui::IconName;
use crate::ui::metrics::space;

pub struct SettingsFileScreen {
    focus: FocusHandle,
    client: WeakEntity<crate::ApiClient>,
    editor: Entity<EditorState>,
    dirty: bool,
}

impl SettingsFileScreen {
    pub fn new(
        client: WeakEntity<crate::ApiClient>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let defaults =
            serde_json::to_string_pretty(&AppSettings::default()).unwrap_or_else(|_| "{}".into());
        let content = match fs::settings::ensure_exists(&defaults) {
            Ok(_) => fs::settings::read(),
            Err(_) => defaults,
        };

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

        editor.update(cx, |editor, cx| {
            editor.lsp_mut().completion_provider =
                Some(crate::settings::completion::SettingsCompletions::new(cx));
        });

        cx.subscribe_in(
            &editor,
            window,
            |this: &mut Self, _editor, event: &InputEvent, _window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                this.dirty = true;
                cx.notify();
            },
        )
        .detach();

        let focus = cx.focus_handle();

        cx.on_focus_in(&focus, window, |this: &mut Self, window, cx| {
            if this.dirty {
                return;
            }
            let on_disk = fs::settings::read();
            if on_disk != this.editor.read(cx).value().to_string() {
                this.editor.update(cx, |editor, cx| {
                    editor.set_value(on_disk, window, cx);
                });
                this.dirty = false;
                cx.notify();
            }
        })
        .detach();

        Self {
            focus,
            client,
            editor,
            dirty: false,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn editor(&self) -> Entity<EditorState> {
        self.editor.clone()
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();

        let parsed: AppSettings = match serde_json::from_str(&text) {
            Ok(parsed) => parsed,
            Err(err) => {
                ToastRoot::show_action(
                    cx,
                    ToastVariant::Error,
                    "Invalid settings file".into(),
                    err.to_string().into(),
                    crate::toast::ToastAction::OpenSettings,
                );
                cx.notify();
                return;
            }
        };

        let known_theme = gpui_kit::component::ThemeRegistry::global(cx)
            .themes()
            .keys()
            .any(|name| name.as_ref() == parsed.theme.name);
        if !known_theme {
            ToastRoot::show_action(
                cx,
                ToastVariant::Error,
                "Unknown theme".into(),
                parsed.theme.name.clone().into(),
                crate::toast::ToastAction::OpenSettings,
            );
            cx.notify();
            return;
        }

        *AppSettings::global_mut(cx) = parsed;

        if let Some(client) = self.client.upgrade() {
            client.update(cx, |client, cx| client.reapply_settings(cx));
        }

        if let Err(err) = fs::settings::write(&text) {
            ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not write settings.json".into(),
                err.to_string().into(),
            );
            cx.notify();
            return;
        }

        self.dirty = false;
        ToastRoot::show(cx, ToastVariant::Success, "Settings saved".into());
        cx.notify();
    }

}

impl Panel for SettingsFileScreen {
    fn panel_name(&self) -> &'static str {
        "settings-file"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for SettingsFileScreen {}

impl Focusable for SettingsFileScreen {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for SettingsFileScreen {
    fn tab_label(&self, _cx: &App) -> SharedString {
        "settings.json".into()
    }

    fn can_close(&self, _cx: &App) -> bool {
        !self.dirty
    }

    fn discard_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_disk = fs::settings::read();
        self.editor.update(cx, |editor, cx| {
            editor.set_value(on_disk, window, cx);
        });
        self.dirty = false;
        cx.notify();
    }

    fn tab_suffix(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.dirty {
            return None;
        }
        Some(crate::ui::dirty_dot(cx).into_any_element())
    }
}

impl Render for SettingsFileScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-file-screen")
            .key_context("SettingsFile")
            .on_action(cx.listener(|this, _: &SaveSettingsFile, _window, cx| {
                this.save(cx);
            }))
            .track_focus(&self.focus)
            .flex_1()
            .w_full()
            .h_full()
            .v_flex()
            .bg(cx.theme().background)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .p(px(space::BASE_12))
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .border_1()
                            .border_color(cx.theme().border)
                            .rounded_sm()
                            .overflow_hidden()
                            .child(
                                Editor::new(&self.editor())
                                    .w_full()
                                    .h_full()
                                    .appearance(false),
                            ),
                    ),
            )
    }
}
