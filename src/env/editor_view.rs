use crate::playground::actions::SaveRequest;
use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::table::{Table, TableRow};
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::editor_model::EnvPlayground;
use crate::table_paste::{self, Cell};
use crate::actions::env::SaveEnv;
use crate::ui::{
    FormControl, IconName, check_cell, edit_cell, edit_head, edit_table_body, edit_table_header,
    pane_toolbar, remove_cell,
};

impl Render for EnvPlayground {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draft = crate::ui::draft_row::draft(self, window, cx);
        let rows = self.row_inputs();
        let is_empty = !self.shows_table();

        let toolbar = pane_toolbar(cx)
            .child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(rems(9.)).child(
                            Input::new(&self.name_input())
                                .form_control()
                                .w_full()
                                .readonly(!self.editing()),
                        ),
                    )
                    .when(!self.editing(), |this| {
                        this.child(
                            Button::new("edit")
                                .icon(IconName::SquarePen)
                                .ghost_on_panel(cx)
                                .small()
                                .size(crate::ui::metrics::button::size())
                                .tooltip("Rename")
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.enable_editing(cx);
                                })),
                        )
                    })
                    .when(self.editing(), |this| {
                        this.child(
                            Button::new("save-name")
                                .icon(IconName::Check)
                                .ghost_on_panel(cx)
                                .small()
                                .size(crate::ui::metrics::button::size())
                                .tooltip("Confirm")
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.commit_name(cx);
                                })),
                        )
                        .child(
                            Button::new("cancel")
                                .icon(IconName::X)
                                .ghost_on_panel(cx)
                                .small()
                                .size(crate::ui::metrics::button::size())
                                .tooltip("Cancel")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.disable_editing(window, cx);
                                })),
                        )
                    }),
            )
            .child(div().flex_1())
            .child(
                Button::new("add-var")
                    .small()
                    .label("Add Variable")
                    .tooltip("Add new variable")
                    .icon(IconName::Plus)
                    .ghost_on_panel(cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_variable(window, cx);
                    })),
            )
            .child(crate::ui::filled(
                Button::new("save-env")
                    .form_control()
                    .label("Save")
                    .tooltip("Save changes")
                    .when(self.is_dirty(), |this| this.child(crate::ui::dirty_dot(cx)))
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.save(cx);
                    })),
                cx,
            ));

        let body = if is_empty {
            div()
                .flex_1()
                .min_h(px(0.))
                .v_flex()
                .items_center()
                .justify_center()
                .gap_1p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().foreground)
                        .child("No variables in this environment"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Reference one from any request as {{name}}."),
                )
                .child(
                    Button::new("add-first-var")
                        .label("Add Variable")
                        .icon(IconName::Plus)
                        .ghost_on_panel(cx)
                        .small()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_variable(window, cx);
                        })),
                )
                .into_any_element()
        } else {
            let table = cx.entity().downgrade();
            let at = rows.len();
            let mut rows: Vec<TableRow> = rows
                .into_iter()
                .enumerate()
                .map(|(i, (key, value, active))| {
                    TableRow::new()
                        .child(check_cell(
                            crate::ui::tick_box::tick_box(
                            format!("env-check-{i}"),
                            active,
                            {
                                let table = cx.entity().downgrade();
                                move |ticked, _, cx| {
                                    let _ = table.update(cx, |this, cx| this.set_variable_active(i, ticked, cx));
                                }
                            },
                            cx,
                        )
                        ))
                        .child(edit_cell().child(
                            Input::new(&key)
                                .form_control()
                                .on_paste(table_paste::handler(table.clone(), i, Cell::Key)),
                        ))
                        .child(edit_cell().child(
                            Input::new(&value)
                                .form_control()
                                .on_paste(table_paste::handler(table.clone(), i, Cell::Value)),
                        ))
                        .child(remove_cell(
                            Button::new(format!("del-var-{i}"))
                                .ghost_on_panel(cx)
                                .small()
                                .size(crate::ui::metrics::button::size())
                                .icon(IconName::Trash)
                                .tooltip("Remove")
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.remove_variable(i, cx);
                                })),
                        ))
                })
                .collect();
            rows.push(crate::ui::draft_row::draft_row([
                edit_cell().child(
                    Input::new(&draft.key)
                        .form_control()
                        .on_paste(table_paste::handler(table.clone(), at, Cell::Key)),
                ),
                edit_cell().child(
                    Input::new(&draft.value)
                        .form_control()
                        .on_paste(table_paste::handler(table.clone(), at, Cell::Value)),
                ),
            ]));
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(
                    Table::new()
                        .child(edit_table_header([
                            edit_head().child("Key"),
                            edit_head().child("Value"),
                        ]))
                        .child(edit_table_body(rows, cx)),
                )
                .into_any_element()
        };

        div()
            .key_context("EnvPlayground")
            .on_action(cx.listener(|this, _: &SaveEnv, _window, cx| {
                this.save(cx);
            }))
            .on_action(cx.listener(|this, _: &SaveRequest, _, cx| this.save(cx)))
            .size_full()
            .min_h(px(0.))
            .v_flex()
            .child(toolbar)
            .child(div().flex_1().min_h(px(0.)).v_flex().child(body))
    }
}
