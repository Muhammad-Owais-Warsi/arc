use gpui_kit::component::{ActiveTheme as _, StyledExt as _, TitleBar};
use gpui_kit::*;

use crate::ApiClient;
use crate::theme::UI_FONT;
use super::panel::SettingsPanel;

pub struct SettingsWindow {
    settings_panel: Entity<SettingsPanel>,
    focus: FocusHandle,
}

impl SettingsWindow {
    pub fn new(client: WeakEntity<ApiClient>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings_panel = cx.new(|cx| {
            let mut panel = SettingsPanel::new(cx);
            panel.set_client(client);
            panel
        });
        Self {
            settings_panel,
            focus: cx.focus_handle(),
        }
    }
}

impl Focusable for SettingsWindow {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .track_focus(&self.focus)
            .font_family(UI_FONT)
            .w_full()
            .size_full()
            .bg(theme.background)
            .v_flex()
            .child(
                TitleBar::new()
                    .bg(cx.theme().title_bar)
                    .child(div().px_2().child("Settings")),
            )
            .child(div().flex_1().child(self.settings_panel.clone()))
    }
}
