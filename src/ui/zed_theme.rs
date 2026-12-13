
use gpui_kit::component::Theme;
use gpui_kit::*;

use crate::ui::metrics;

pub fn apply(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.radius = px(metrics::button::RADIUS);
        theme.radius_lg = px(metrics::popover::RADIUS);
    });
}
