use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::{App, Hsla};

use super::tokens::mix;

pub trait GhostButton {
    fn ghost_on_panel(self, cx: &App) -> Self;
    fn ghost_on_bar(self, cx: &App) -> Self;
    fn ghost_on_row(self, cx: &App) -> Self;
    fn inside_split(self, cx: &App) -> Self;
}

impl GhostButton for Button {
    fn ghost_on_panel(self, cx: &App) -> Self {
        self.custom(panel_ghost(cx))
    }

    fn ghost_on_bar(self, cx: &App) -> Self {
        self.custom(hovering(cx.theme().secondary_active, cx))
    }

    fn ghost_on_row(self, cx: &App) -> Self {
        self.custom(hovering(cx.theme().secondary, cx))
    }

    fn inside_split(self, cx: &App) -> Self {
        let fill = super::split::split_fill(cx);
        let text = cx.theme().foreground;
        self.custom(
            ButtonCustomVariant::new(cx)
                .color(fill)
                .foreground(text)
                .hover(mix(fill, text, 0.06))
                .active(mix(fill, text, 0.1)),
        )
    }
}

pub fn panel_ghost(cx: &App) -> ButtonCustomVariant {
    hovering(cx.theme().accent, cx)
}

fn hovering(background: Hsla, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .hover(background)
        .active(cx.theme().secondary_active)
}
