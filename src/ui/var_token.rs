use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{InlineTokenContext, InputToken};
use gpui_kit::*;

use super::var_hover::TokenHover;

pub(crate) const TOKEN_RADIUS: f32 = 3.;
pub(crate) const TOKEN_EDGE: f32 = 0.28;
pub(crate) const TOKEN_FILL: f32 = 0.12;

pub fn render(token: &InlineTokenContext, cx: &App) -> AnyElement {
    let name = token.token().label().clone();
    let start = token.range().start;
    let accent = match crate::fs::variables::is_defined(&name) {
        true => cx.theme().primary,
        false => cx.theme().danger,
    };
    let token = InputToken::new(token)
        .px_1()
        .gap(px(3.))
        .rounded(px(TOKEN_RADIUS))
        .border_color(accent.alpha(TOKEN_EDGE))
        .bg(accent.alpha(TOKEN_FILL))
        .text_color(accent);
    TokenHover::new(("env-token", start), name, token).into_any_element()
}
