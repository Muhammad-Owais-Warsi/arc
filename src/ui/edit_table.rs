use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::table::{Table, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{ActiveTheme, ChildElement, h_flex, v_flex};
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

pub fn edit_table(
    id: impl Into<ElementId>,
    header: TableHeader,
    count: usize,
    scroll: &UniformListScrollHandle,
    row: impl Fn(usize, &mut Window, &mut App) -> TableRow + 'static,
    cx: &App,
) -> impl IntoElement {
    let background = cx.theme().table;
    let last = count.saturating_sub(1);
    v_flex()
        .size_full()
        .min_h_0()
        .text_sm()
        .child(Table::new().flex_none().child(header))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(id, count, move |range, window, cx| {
                        range
                            .map(|ix| {
                                row(ix, window, cx)
                                    .with_ix(ix)
                                    .bg(background)
                                    .when(ix == last, |row| row.border_b_1())
                            })
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(scroll)
                    .size_full(),
                )
                .vertical_scrollbar(scroll),
        )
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
