
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

pub const SIZE: f32 = 6.;

pub fn dirty_dot(cx: &App) -> impl IntoElement {
    div().size(px(SIZE)).rounded_full().bg(cx.theme().primary)
}
