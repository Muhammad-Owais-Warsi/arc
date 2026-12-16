use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::*;

use super::metrics::button;

const HEIGHT: Rems = rems(1.96);
const EDGE: Rems = rems(0.28125);
const DIVIDER_INSET: Rems = rems(-0.09);

pub fn bottom_bar() -> StatusBar {
    StatusBar::new().h(HEIGHT).py_0().px(EDGE)
}

pub fn bottom_bar_group(items: impl IntoIterator<Item = AnyElement>) -> Div {
    h_flex().gap(button::spacing()).children(items)
}

pub fn bottom_bar_divider(cx: &App) -> Div {
    div().w_px().h_4().mx(DIVIDER_INSET).bg(cx.theme().border)
}
