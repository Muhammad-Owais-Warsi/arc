use gpui_kit::component::input::{InlineTokenContext, InputToken};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

pub fn render(token: &InlineTokenContext, cx: &App) -> AnyElement {
    let name = token.token().label().clone();
    let defined = crate::fs::env::lookup(&name);
    let accent = match defined {
        Some(_) => cx.theme().primary,
        None => cx.theme().danger,
    };
    let hint: SharedString = match &defined {
        Some(value) if value.is_empty() => "empty".into(),
        Some(value) => value.clone().into(),
        None => format!("{name} is not defined in this environment").into(),
    };
    div()
        .id(("env-token", token.range().start))
        .flex()
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .child(
            InputToken::new(token)
                .px(px(4.))
                .gap(px(3.))
                .rounded(px(3.))
                .border_color(accent.alpha(0.28))
                .bg(accent.alpha(0.12))
                .text_color(accent),
        )
        .into_any_element()
}
