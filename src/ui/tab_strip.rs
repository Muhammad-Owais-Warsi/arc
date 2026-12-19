use std::rc::Rc;

use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const STRIP_HEIGHT: Rems = rems(2.25);

const MARK_HEIGHT: Pixels = px(2.);

pub fn tab_strip(
    id: &'static str,
    labels: impl IntoIterator<Item = &'static str>,
    chosen: usize,
    on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let focus = window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let labels: Vec<_> = labels.into_iter().collect();
    let count = labels.len();
    let theme = cx.theme();
    let (idle, active, mark) = (theme.tab_foreground, theme.tab_active_foreground, theme.primary);
    let on_choose = Rc::new(on_choose);
    let on_key = on_choose.clone();
    h_flex()
        .id(id)
        .track_focus(&focus)
        .on_key_down(move |event, window, cx| {
            let next = match event.keystroke.key.as_str() {
                "left" => (chosen + count - 1) % count,
                "right" => (chosen + 1) % count,
                "home" => 0,
                "end" => count - 1,
                _ => return,
            };
            cx.stop_propagation();
            on_key(next, window, cx);
        })
        .w_full()
        .flex_none()
        .h(STRIP_HEIGHT)
        .px_3()
        .gap_5()
        .items_stretch()
        .border_b_1()
        .border_color(theme.border)
        .children(labels.into_iter().enumerate().map(|(ix, label)| {
            let on_choose = on_choose.clone();
            let focus = focus.clone();
            let selected = ix == chosen;
            h_flex()
                .id((id, ix))
                .relative()
                .flex_none()
                .text_sm()
                .cursor_pointer()
                .text_color(if selected { active } else { idle })
                .hover(|this| this.text_color(active))
                .child(label)
                .when(selected, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(-px(1.))
                            .h(MARK_HEIGHT)
                            .bg(mark),
                    )
                })
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    on_choose(ix, window, cx)
                })
        }))
}
