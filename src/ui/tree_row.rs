use gpui_kit::component::h_flex;
use gpui_kit::component::list::ListItem;
use gpui_kit::*;

use super::metrics::tab;

const ROW_HEIGHT: Rems = rems(1.5);
pub const EDGE: f32 = 0.375;
pub const INDENT: f32 = 1.25;

pub fn tree_row(id: impl Into<ElementId>, depth: usize) -> ListItem {
    ListItem::new(id)
        .h(ROW_HEIGHT)
        .py_0()
        .pr(rems(EDGE))
        .pl(rems(EDGE + depth as f32 * INDENT))
        .rounded_none()
        .text_sm()
}

pub fn panel_title(title: impl Into<SharedString>) -> impl IntoElement {
    h_flex()
        .flex_none()
        .h(tab::height())
        .px_2()
        .text_sm()
        .child(div().truncate().child(title.into()))
}
