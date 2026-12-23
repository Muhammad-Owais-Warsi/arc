use gpui_kit::component::command::{CommandItem, CommandState};
use gpui_kit::component::IndexPath;
use gpui_kit::*;

use super::surface::FloatingSurface;
use super::IconName;

const LINE_HEIGHT: Rems = rems(1.2);
pub const PICKER_WIDTH: Rems = rems(20.);

pub fn picker_rows(picker: impl IntoElement) -> Div {
    div().line_height(LINE_HEIGHT).child(picker)
}

pub fn picker_panel(picker: impl IntoElement, cx: &App) -> Div {
    picker_rows(picker).floating_surface(cx).overflow_hidden()
}

pub fn create_row(
    typed: &str,
    name: &str,
    existing: &[SharedString],
    label: impl FnOnce(&str) -> String,
) -> Option<CommandItem> {
    let name = name.trim();
    let taken = existing.iter().any(|known| known.eq_ignore_ascii_case(name));
    (!name.is_empty() && !taken).then(|| {
        CommandItem::new()
            .label(label(name))
            .icon(IconName::Plus)
            .keywords([typed.trim().to_string()])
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
