use gpui_kit::component::table::{TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const CHECK_WIDTH: Rems = rems(2.5);
const REMOVE_WIDTH: Rems = rems(3.25);

pub fn pane_toolbar(cx: &App) -> Div {
    h_flex()
        .flex_none()
        .w_full()
        .gap_2()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
}

pub fn edit_head() -> TableHead {
    TableHead::new().py_1p5()
}

pub fn edit_cell() -> TableCell {
    TableCell::new().py_1p5()
}

pub fn edit_table_header(columns: impl IntoIterator<Item = TableHead>) -> TableHeader {
    TableHeader::new().child(
        TableRow::new()
            .child(edit_head().flex_none().min_w_0().w(CHECK_WIDTH).child(""))
            .children(columns)
            .child(edit_head().flex_none().min_w_0().w(REMOVE_WIDTH).child("")),
    )
}

pub fn edit_table_body(rows: Vec<TableRow>, cx: &App) -> TableBody {
    let has_rows = !rows.is_empty();
    TableBody::new().children(rows).when(has_rows, |body| {
        body.border_b_1().border_color(cx.theme().table_row_border)
    })
}

pub fn check_cell(checkbox: impl IntoElement) -> TableCell {
    edit_cell()
        .flex_none()
        .min_w_0()
        .w(CHECK_WIDTH)
        .pl_3()
        .pr_0()
        .child(checkbox)
}

pub fn remove_cell(button: impl IntoElement) -> TableCell {
    edit_cell()
        .flex_none()
        .min_w_0()
        .w(REMOVE_WIDTH)
        .pl_0()
        .pr_3()
        .justify_end()
        .child(button)
}
