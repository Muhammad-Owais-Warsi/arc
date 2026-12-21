
use gpui_kit::component::Theme;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::*;

use crate::ui::metrics;

pub fn apply(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.accent_foreground = theme.foreground;
        theme.sidebar_accent_foreground = theme.sidebar_foreground;
        theme.list_active = theme.secondary_active;
        theme.radius = px(metrics::button::RADIUS);
        theme.radius_lg = px(metrics::popover::RADIUS);
        theme.scrollbar = theme.transparent;
        theme.scrollbar_mode = ScrollbarMode::Hover;
    });
}
