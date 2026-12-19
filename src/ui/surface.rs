use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use super::tokens::Tokens;

pub trait FloatingSurface: Styled + Sized {
    fn floating_surface(self, cx: &App) -> Self {
        let dark = cx.theme().is_dark();
        raised(self, cx).shadow(vec![
            ink(0., 2., 3., 0.12),
            ink(0., 1., 0., if dark { 0.06 } else { 0.03 }),
        ])
    }

    fn modal_surface(self, cx: &App) -> Self {
        let dark = cx.theme().is_dark();
        raised(self, cx).shadow(vec![
            ink(0., 2., 3., if dark { 0.12 } else { 0.06 }),
            ink(0., 3., 6., if dark { 0.08 } else { 0.06 }),
            ink(0., 6., 12., 0.04),
            ink(0., 1., 0., if dark { 0.12 } else { 0.04 }),
        ])
    }
}

impl<E: Styled> FloatingSurface for E {}

fn raised<E: Styled>(surface: E, cx: &App) -> E {
    surface
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .rounded_lg()
        .border_1()
        .border_color(Tokens::of(cx).border_variant)
}

fn ink(x: f32, y: f32, blur: f32, opacity: f32) -> BoxShadow {
    BoxShadow::new(px(x), px(y), hsla(0., 0., 0., opacity)).blur_radius(px(blur))
}
