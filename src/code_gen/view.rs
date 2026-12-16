use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, StyledExt, h_flex, input::Editor, select::Select};
use gpui_kit::*;

use super::model::CodeScreen;
use crate::ui::{FormControl, IconName, pane_toolbar};

impl Render for CodeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.current_code();
        div()
            .id("code-screen")
            .flex_1()
            .w_full()
            .h_full()
            .v_flex()
            .bg(cx.theme().background)
            .child(
                pane_toolbar(cx).child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .w(rems(8.75))
                                .child(Select::new(&self.lang_picker()).form_control()),
                        )
                        .child(
                            Button::new("code-copy")
                                .form_control()
                                .label("Copy")
                                .icon(IconName::Copy)
                                .tooltip("Copy snippet")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        current.clone(),
                                    ));
                                })),
                        ),
                ),
            )
            .child(
                div().flex_1().w_full().min_h_0().pt_2().child(
                    div().w_full().h_full().overflow_hidden().child(
                        Editor::new(&self.code_editor())
                            .w_full()
                            .h_full()
                            .appearance(false)
                            .readonly(true),
                    ),
                ),
            )
    }
}
