use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::IconName;

const BOX: Rems = rems(0.875);
const TRI_BOX: Rems = rems(1.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    On,
    Off,
    Mixed,
}

pub fn tick_box(
    id: impl Into<ElementId>,
    ticked: bool,
    on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .size(BOX)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .cursor_pointer()
        .map(|tick| match ticked {
            true => tick
                .bg(theme.primary)
                .border_color(theme.primary)
                .child(Icon::new(IconName::Check).xsmall().text_color(theme.primary_foreground)),
            false => tick.bg(theme.input_background()).border_color(theme.input),
        })
        .on_click(move |_, window, cx| on_toggle(!ticked, window, cx))
}

pub fn tri_box(
    id: impl Into<ElementId>,
    tick: Tick,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let mark = match tick {
        Tick::On => Some(IconName::Check),
        Tick::Mixed => Some(IconName::Minus),
        Tick::Off => None,
    };
    div()
        .id(id)
        .size(TRI_BOX)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .cursor_pointer()
        .border_color(theme.border)
        .bg(theme.background)
        .hover(|tick| tick.bg(theme.secondary))
        .children(mark.map(|mark| Icon::new(mark).xsmall().text_color(theme.foreground)))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
}
