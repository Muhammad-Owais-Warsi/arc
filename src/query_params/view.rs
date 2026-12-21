use crate::ui::GhostButton;
use crate::ui::{
    FormControl, IconName, check_cell, edit_cell, edit_head, edit_table_body, edit_table_header,
    remove_cell, var_input,
};
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::table::{Table, TableRow};
use gpui_kit::*;

use crate::ui::draft_row;
use crate::table_paste::{self, Cell};

use super::model::QueryParams;

impl Render for QueryParams {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let table = cx.entity().downgrade();
        let draft = draft_row::draft(self, window, cx);
        let at = self.row_inputs().len();
        let mut rows: Vec<TableRow> = self
            .row_inputs()
            .into_iter()
            .enumerate()
            .map(|(i, (key, value, active))| {
                TableRow::new()
                    .child(check_cell(
                        crate::ui::tick_box::tick_box(
                            format!("qp-check-{i}"),
                            active,
                            {
                                let table = cx.entity().downgrade();
                                move |ticked, _, cx| {
                                    let _ = table.update(cx, |this, cx| this.set_row_active(i, ticked, cx));
                                }
                            },
                            cx,
                        )
                    ))
                    .child(edit_cell().child(var_input::wrap(
                        &key,
                        Input::new(&key)
                            .form_control()
                            .on_paste(table_paste::handler(table.clone(), i, Cell::Key)),
                        cx,
                    )))
                    .child(edit_cell().child(var_input::wrap(
                        &value,
                        Input::new(&value)
                            .form_control()
                            .on_paste(table_paste::handler(table.clone(), i, Cell::Value)),
                        cx,
                    )))
                    .child(remove_cell(
                        Button::new(format!("del-qp-{i}"))
                            .ghost_on_panel(cx)
                            .small()
                            .size(crate::ui::metrics::button::size())
                            .tooltip("Delete")
                            .icon(IconName::Trash)
                            .on_click(cx.listener(move |this: &mut Self, _, _window, cx| {
                                this.remove_row(i, cx);
                            })),
                    ))
            })
            .collect();
        rows.push(draft_row::draft_row([
            edit_cell().child(var_input::wrap(
                &draft.key,
                Input::new(&draft.key)
                    .form_control()
                    .on_paste(table_paste::handler(table.clone(), at, Cell::Key)),
                cx,
            )),
            edit_cell().child(var_input::wrap(
                &draft.value,
                Input::new(&draft.value)
                    .form_control()
                    .on_paste(table_paste::handler(table.clone(), at, Cell::Value)),
                cx,
            )),
        ]));
        Table::new()
            .child(edit_table_header([
                edit_head().child("Key"),
                edit_head().child("Value"),
            ]))
            .child(edit_table_body(rows, cx))
    }
}
