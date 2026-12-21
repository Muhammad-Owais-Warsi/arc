use gpui_kit::*;

use crate::pasted_rows::{self, PastedRow};

pub trait FillRows: 'static + Sized {
    fn fill_rows(
        &mut self,
        at: usize,
        rows: Vec<PastedRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
}

#[derive(Clone, Copy)]
pub enum Cell {
    Key,
    Value,
}

pub fn handler<T: FillRows>(
    table: WeakEntity<T>,
    at: usize,
    cell: Cell,
) -> impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static {
    move |item, window, cx| {
        let Some(text) = item.text() else {
            return false;
        };
        let rows = match cell {
            Cell::Key => pasted_rows::for_key(&text),
            Cell::Value => pasted_rows::for_value(&text),
        };
        let Some(rows) = rows else {
            return false;
        };
        let table = table.clone();
        window.defer(cx, move |window, cx| {
            let _ = table.update(cx, |table, cx| table.fill_rows(at, rows, window, cx));
        });
        true
    }
}

pub fn first_and_rest(rows: Vec<PastedRow>) -> Option<(PastedRow, Vec<PastedRow>)> {
    let mut rows = rows.into_iter();
    let first = rows.next()?;
    Some((first, rows.collect()))
}
