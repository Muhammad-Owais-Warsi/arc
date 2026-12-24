

use gpui_kit::component::Theme;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::*;

use crate::ui::metrics;


pub fn apply(cx: &mut App) {
    update(cx, |theme| {
        theme.accent_foreground = theme.foreground;
        theme.sidebar_accent_foreground = theme.sidebar_foreground;
        theme.list_active = theme.secondary_active;
        theme.radius = px(metrics::button::RADIUS);
        theme.radius_lg = px(metrics::popover::RADIUS);
        theme.scrollbar = theme.transparent;
        theme.scrollbar_mode = ScrollbarMode::Hover;
        theme.cursor_blink = super::caret::system_blink();
    });
}

pub fn update(cx: &mut App, change: impl FnOnce(&mut Theme)) {
    Theme::update(cx, change);
    square_scrollbars(cx);
}

fn square_scrollbars(cx: &mut App) {
    let resting = Theme::global(cx).tokens.scrollbar_thumb;
    let base = cx.global_mut::<gpui_kit::base::Theme>();
    let styles = base
        .scrollbar
        .styles()
        .clone()
        .thumb(|thumb| thumb.radius(Pixels::ZERO))
        .thumb_hover(|thumb| thumb.radius(Pixels::ZERO))
        .thumb_active(|thumb| thumb.radius(Pixels::ZERO).bg(resting));
    base.scrollbar = base.scrollbar.clone().with_styles(styles);
}
