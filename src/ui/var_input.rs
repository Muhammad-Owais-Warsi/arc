use gpui_kit::component::input::{Input, InputState};
use gpui_kit::Focusable as _;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::fs::var_suggest::{self, Suggestion};

#[derive(Default)]
pub struct Suggestions {
    target: Option<EntityId>,
    suggestion: Option<Suggestion>,
    index: usize,
}

impl Global for Suggestions {}

fn state(cx: &App) -> Option<(EntityId, &Suggestion, usize)> {
    let global = cx.try_global::<Suggestions>()?;
    Some((global.target?, global.suggestion.as_ref()?, global.index))
}

pub fn refresh(input: &Entity<InputState>, window: &Window, cx: &mut App) {
    if !input.focus_handle(cx).is_focused(window) {
        return;
    }
    let state = input.read(cx);
    let text = state.value();
    let caret = state.cursor();
    let suggestion = var_suggest::open_span(&text, caret).and_then(|_| {
        let names = crate::fs::variables::names();
        var_suggest::suggest(&text, caret, &names)
    });
    let target = suggestion.as_ref().map(|_| input.entity_id());
    let unchanged = cx
        .try_global::<Suggestions>()
        .is_some_and(|open| open.target == target && open.suggestion == suggestion);
    if unchanged {
        return;
    }
    cx.set_global(Suggestions {
        target,
        suggestion,
        index: 0,
    });
    cx.refresh_windows();
}

pub fn dismiss(cx: &mut App) {
    if cx
        .try_global::<Suggestions>()
        .is_some_and(|open| open.target.is_none())
    {
        return;
    }
    cx.set_global(Suggestions::default());
    cx.refresh_windows();
}

fn step(delta: isize, cx: &mut App) {
    let Some(global) = cx.try_global::<Suggestions>() else {
        return;
    };
    let Some(suggestion) = global.suggestion.as_ref() else {
        return;
    };
    let count = suggestion.matches.len() as isize;
    if count == 0 {
        return;
    }
    let next = (global.index as isize + delta).rem_euclid(count) as usize;
    cx.global_mut::<Suggestions>().index = next;
    cx.refresh_windows();
}

fn accept(input: &Entity<InputState>, index: usize, window: &mut Window, cx: &mut App) {
    let Some(global) = cx.try_global::<Suggestions>() else {
        return;
    };
    let Some(suggestion) = global.suggestion.clone() else {
        return;
    };
    let Some(name) = suggestion.matches.get(index).cloned() else {
        return;
    };
    dismiss(cx);
    input.update(cx, |state, cx| {
        state.set_selected_range(suggestion.span.clone(), cx);
        state.replace(format!("{{{{{name}}}}}"), window, cx);
    });
}

pub fn wrap(input: &Entity<InputState>, element: Input, cx: &App) -> AnyElement {
    let id = input.entity_id();
    let open = state(cx).filter(|(target, _, _)| *target == id);
    let list = open.map(|(_, suggestion, index)| {
        popup(input, suggestion.matches.clone(), index, cx)
    });
    div()
        .relative()
        .w_full()
        .capture_key_down({
            let input = input.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let Some((target, suggestion, index)) = state(cx) else {
                    return;
                };
                if target != input.entity_id() {
                    return;
                }
                let last = suggestion.matches.len();
                match event.keystroke.key.as_str() {
                    "down" => step(1, cx),
                    "up" => step(-1, cx),
                    "escape" => dismiss(cx),
                    "enter" | "tab" if index < last => accept(&input, index, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }
        })
        .on_action({
            let input = input.clone();
            move |_: &crate::actions::arc::MakeVariable, window: &mut Window, cx: &mut App| {
                crate::variables::make::open(&input, window, cx);
            }
        })
        .child(
            element
                .token(|token, _, cx| crate::ui::var_token::render(token, cx))
                .context_menu({
                    let input = input.clone();
                    move |menu, _, cx| {
                        let state = input.read(cx);
                        let capabilities = state.context_menu_capabilities();
                        let menu = match crate::variables::make::can_make(&input, cx) {
                            true => menu
                                .menu("Make Variable…", Box::new(crate::actions::arc::MakeVariable))
                                .separator(),
                            false => menu,
                        };
                        gpui_kit::component::input::default_context_menu(menu, capabilities)
                    }
                }),
        )
        .children(list)
        .into_any_element()
}

fn popup(
    input: &Entity<InputState>,
    matches: Vec<String>,
    selected: usize,
    cx: &App,
) -> AnyElement {
    let (popover, border, accent, muted) = (
        cx.theme().popover,
        cx.theme().border,
        cx.theme().accent,
        cx.theme().muted_foreground,
    );
    deferred(
        v_flex()
            .id("var-suggestions")
            .occlude()
            .on_mouse_down_out(|_, _, cx| dismiss(cx))
            .absolute()
            .top_full()
            .left_0()
            .mt_1()
            .w(rems(17.5))
            .max_h(rems(13.75))
            .overflow_hidden()
            .bg(popover)
            .border_1()
            .border_color(border)
            .rounded_lg()
            .p_1()
            .shadow_md()
            .children(matches.into_iter().enumerate().map(|(index, name)| {
                let value = crate::fs::variables::lookup(&name).unwrap_or_default();
                let input = input.clone();
                h_flex()
                    .id(("var-suggestion", index))
                    .w_full()
                    .px_1p5()
                    .rounded_sm()
                    .py_1()
                    .gap_2()
                    .items_center()
                    .justify_between()
                    .when(index == selected, |this| this.bg(accent))
                    .hover(|this| this.bg(accent))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        accept(&input, index, window, cx);
                    })
                    .child(div().text_sm().flex_none().child(name))
                    .child(
                        div()
                            .min_w(px(0.))
                            .text_xs()
                            .text_color(muted)
                            .text_ellipsis()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(value),
                    )
            })),
    )
    .into_any_element()
}
