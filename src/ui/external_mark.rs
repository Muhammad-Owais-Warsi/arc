use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;

use super::IconName;

pub fn external_mark(cx: &App) -> Icon {
    Icon::new(IconName::ArrowUpRight)
        .xsmall()
        .flex_none()
        .text_color(cx.theme().muted_foreground)
}
