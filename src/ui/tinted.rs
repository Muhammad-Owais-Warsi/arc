use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::{App, Styled};

use super::tokens::alpha;

pub(crate) const TINT: f32 = 0.1;
pub(crate) const TINT_HOVER: f32 = 0.2;

pub trait TintedButton {
    fn tinted(self, cx: &App) -> Self;
}

impl TintedButton for Button {
    fn tinted(self, cx: &App) -> Self {
        let primary = cx.theme().primary;
        let look = ButtonCustomVariant::new(cx)
            .foreground(cx.theme().foreground)
            .hover(alpha(primary, TINT_HOVER))
            .active(alpha(primary, TINT_HOVER));
        self.custom(look).bg(alpha(primary, TINT))
    }
}
