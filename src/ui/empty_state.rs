use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable, v_flex};
use gpui_kit::*;

use super::filled;

pub fn empty_state(
    message: &'static str,
    action: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .child(div().text_color(cx.theme().muted_foreground).child(message))
        .child(filled(
            Button::new(action)
                .small()
                .label(action)
                .on_click(move |_, window, cx| on_click(window, cx)),
            cx,
        ))
}
