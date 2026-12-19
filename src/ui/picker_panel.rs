use gpui_kit::component::input::Enter;
use gpui_kit::component::button::Button;
use gpui_kit::component::command::CommandState;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IndexPath, Sizable, h_flex,
};
use gpui_kit::*;

use super::surface::FloatingSurface;
use super::{GhostButton, IconName};

const LINE_HEIGHT: Rems = rems(1.2);
const ACTION_HEIGHT: Rems = rems(1.95);
pub const PICKER_WIDTH: Rems = rems(20.);

pub fn picker_rows(picker: impl IntoElement) -> Div {
    div().line_height(LINE_HEIGHT).child(picker)
}

pub fn picker_panel(
    state: &Entity<CommandState>,
    add: impl Fn(&mut Window, &mut App) + 'static,
    picker: impl IntoElement,
    cx: &App,
) -> Div {
    let state = state.clone();
    picker_rows(picker)
        .floating_surface(cx)
        .overflow_hidden()
        .capture_action(move |_: &Enter, window, cx| {
            let nothing_to_pick = state.read(cx).matched_count() == 0;
            if nothing_to_pick && !state.read(cx).query(cx).trim().is_empty() {
                cx.stop_propagation();
                add(window, cx);
            }
        })
}

pub fn prepare_picker(
    picker: &Entity<CommandState>,
    active: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    picker.update(cx, |state, cx| state.set_query("", window, cx));
    let focused = picker.clone();
    window.defer(cx, move |window, cx| {
        focused.update(cx, |state, cx| state.focus(window, cx));
    });
    let Some(active) = active else {
        return;
    };
    let highlighted = picker.clone();
    after_first_draw(window, move |window, cx| {
        highlighted.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(active)), window, cx);
        });
    });
}

fn after_first_draw(window: &mut Window, action: impl FnOnce(&mut Window, &mut App) + 'static) {
    window.on_next_frame(move |window, _| window.on_next_frame(action));
}

pub fn picker_add_button(
    id: &'static str,
    name: &str,
    existing: &[SharedString],
    cx: &App,
) -> Button {
    let name = name.trim();
    let taken = existing.iter().any(|known| known == name);
    let label = if name.is_empty() {
        SharedString::from("Type a name to add one")
    } else if taken {
        SharedString::from(format!("\"{name}\" already exists"))
    } else {
        SharedString::from(format!("Add \"{name}\""))
    };
    Button::new(id)
        .ghost_on_panel(cx)
        .small()
        .w_full()
        .h(ACTION_HEIGHT)
        .px_2()
        .disabled(name.is_empty() || taken)
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(Icon::new(IconName::Plus).small())
                .child(div().flex_1().min_w_0().truncate().child(label)),
        )
}

pub fn picker_footer(action: Button, cx: &App) -> Div {
    div()
        .flex_none()
        .p_1()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(action)
}
