use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

const SIZE: Rems = rems(0.375);

pub fn dirty_dot(cx: &App) -> impl IntoElement {
    div().size(SIZE).rounded_full().bg(cx.theme().primary)
}
