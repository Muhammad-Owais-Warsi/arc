use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::*;

use super::ghost::GhostButton;

pub fn split(main: impl IntoElement, more: impl IntoElement, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    frame(cx)
        .border_1()
        .border_color(theme.border)
        .child(main)
        .child(div().w(px(1.)).self_stretch().bg(theme.border))
        .child(more)
}

pub fn filled(button: Button, cx: &App) -> Div {
    let theme = cx.theme();
    frame(cx).child(button.inside_split(cx).border_1().border_color(theme.border).rounded(theme.radius))
}

pub fn split_fill(cx: &App) -> Hsla {
    cx.theme().title_bar
}

fn frame(cx: &App) -> Div {
    let theme = cx.theme();
    h_flex()
        .flex_none()
        .rounded(theme.radius)
        .bg(split_fill(cx))
        .overflow_hidden()
}
