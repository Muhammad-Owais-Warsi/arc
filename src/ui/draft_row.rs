use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::table::{TableCell, TableRow};
use gpui_kit::*;

use super::{check_cell, remove_cell};

#[derive(Clone)]
pub struct Draft {
    pub key: Entity<InputState>,
    pub value: Entity<InputState>,
}

pub trait DraftTable: Sized + 'static {
    fn draft_slot(&mut self) -> &mut Option<Draft>;
    fn adopt(&mut self, key: Entity<InputState>, value: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>);
}

pub fn draft<T: DraftTable>(table: &mut T, window: &mut Window, cx: &mut Context<T>) -> Draft {
    if let Some(kept) = table.draft_slot().clone() {
        return kept;
    }
    let key = cx.new(|cx| InputState::new(window, cx).placeholder("Key"));
    let value = cx.new(|cx| InputState::new(window, cx).placeholder("Value"));
    for input in [&key, &value] {
        cx.subscribe_in(input, window, |table: &mut T, typed, event, window, cx| {
            if !matches!(event, InputEvent::Change) || typed.read(cx).value().is_empty() {
                return;
            }
            let Some(filled) = table
                .draft_slot()
                .take_if(|draft| draft.key == *typed || draft.value == *typed)
            else {
                return;
            };
            crate::fs::env_tokens::sync_tokens(typed, window, cx);
            table.adopt(filled.key, filled.value, window, cx);
            cx.notify();
        })
        .detach();
    }
    let made = Draft { key, value };
    *table.draft_slot() = Some(made.clone());
    made
}

pub fn draft_row(cells: impl IntoIterator<Item = TableCell>) -> TableRow {
    TableRow::new()
        .child(check_cell(div()))
        .children(cells)
        .child(remove_cell(div()))
}
