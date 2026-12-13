use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{
    ActiveTheme, Sizable, StyledExt, h_flex,
    input::Editor,
    select::Select,
};
use gpui_kit::*;

use super::model::CodeScreen;
use crate::ui::IconName;
use crate::ui::metrics::space;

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
                h_flex()
                    .flex_none()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .px(px(space::BASE_12))
                    .py(px(space::BASE_06))
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                        .child(div().w(px(140.)).child(Select::new(&self.lang_picker())))
                        .child(
                            Button::new("code-copy")
                            .small()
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
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .p(px(space::BASE_16))
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .border_1()
                            .border_color(cx.theme().border)
                            .rounded_sm()
                            .overflow_hidden()
                            .child(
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
