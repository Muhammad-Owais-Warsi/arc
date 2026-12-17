use std::rc::Rc;

use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::tokens::alpha;

const TINT: f32 = 0.1;

pub fn segmented(
    id: &'static str,
    labels: impl IntoIterator<Item = &'static str>,
    chosen: usize,
    on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let (border, primary) = (cx.theme().border, cx.theme().primary);
    let hovered = cx.theme().list_hover;
    let on_choose = Rc::new(on_choose);
    h_flex()
        .flex_none()
        .items_stretch()
        .rounded_md()
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .children(labels.into_iter().enumerate().map(|(ix, label)| {
            let on_choose = on_choose.clone();
            h_flex()
                .id((id, ix))
                .px_3()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .when(ix > 0, |this| this.border_l_1().border_color(border))
                .map(|this| match ix == chosen {
                    true => this.bg(alpha(primary, TINT)).text_color(primary),
                    false => this.hover(|this| this.bg(hovered)),
                })
                .child(label)
                .on_click(move |_, window, cx| on_choose(ix, window, cx))
        }))
}
