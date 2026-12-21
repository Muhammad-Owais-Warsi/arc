use crate::ui::GhostButton;
use gpui_kit::ObjectFit;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::select::Select;
use gpui_kit::component::table::{Table, TableRow};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::draft_row;
use crate::table_paste::{self, Cell};

use crate::ui::{
    FormControl, IconName, check_cell, edit_cell, edit_head, edit_table_body, edit_table_header,
    remove_cell, var_input,
};

use super::form::FormFields;

const KIND_WIDTH: Rems = rems(6.);
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

fn is_image_path(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

impl FormFields {
    fn file_cell(
        ix: usize,
        path: &str,
        image: bool,
        preview_open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if path.is_empty() {
            return Button::new(("form-pick", ix))
                .ghost_on_panel(cx)
                .small()
                .icon(IconName::Folder)
                .label("Choose file")
                .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                    this.pick_file(ix, window, cx);
                }))
                .into_any_element();
        }

        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        let full = path.to_string();
        let preview = path.to_string();
        let fields = cx.entity().downgrade();

        let mut label = Button::new(("form-badge", ix))
            .ghost_on_panel(cx)
            .xsmall()
            .icon(IconName::File)
            .label(name);
        if image {
            label = label.on_hover(cx.listener(
                move |this: &mut Self, hovered: &bool, _window, cx| {
                    this.set_hover(ix, false, *hovered, cx);
                },
            ));
        } else {
            label = label.tooltip(full);
        }

        h_flex()
            .flex_none()
            .items_center()
            .gap_1()
            .pl_1p5()
            .pr_0p5()
            .py_0p5()
            .rounded_sm()
            .bg(cx.theme().muted)
            .text_xs()
            .text_color(cx.theme().foreground)
            .child(if image {
                Popover::new(("form-preview", ix))
                    .open(preview_open)
                    .overlay_closable(false)
                    .trigger(label)
                    .content(move |_, _, cx| {
                        let preview = preview.clone();
                        let fields = fields.clone();
                        div()
                            .id(("form-preview-body", ix))
                            .w(rems(22.5))
                            .h(rems(17.5))
                            .on_hover(move |hovered: &bool, _window, cx| {
                                let hovered = *hovered;
                                let _ = fields.update(cx, |this, cx| {
                                    this.set_hover(ix, true, hovered, cx);
                                });
                            })
                            .child(
                                img(std::path::PathBuf::from(preview))
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            )
                            .into_any_element()
                    })
                    .into_any_element()
            } else {
                label.into_any_element()
            })
            .child(
                Button::new(("form-clear", ix))
                    .ghost_on_panel(cx)
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip("Remove file")
                    .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                        this.clear_file(ix, window, cx);
                    })),
            )
            .into_any_element()
    }
}

impl Render for FormFields {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let table = cx.entity().downgrade();
        let draft = draft_row::draft(self, window, cx);
        let multipart = self.is_multipart();
        let preview_row = self.preview_row();
        let rows = self.row_inputs();
        let paths: Vec<String> = rows
            .iter()
            .map(|(_, value, _, _, _)| value.read(cx).value().to_string())
            .collect();

        let at = rows.len();
        let mut rows: Vec<TableRow> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (key, value, kind, active, file))| {
                let path = paths.get(i).cloned().unwrap_or_default();
                let file_row = multipart && file;
                let image = file_row && is_image_path(&path);
                let value_cell = if file_row {
                    Self::file_cell(i, &path, image, preview_row == Some(i), cx)
                } else {
                    var_input::wrap(
                        &value,
                        Input::new(&value)
                            .form_control()
                            .on_paste(table_paste::handler(table.clone(), i, Cell::Value)),
                        cx,
                    )
                };
                TableRow::new()
                    .child(check_cell(
                        crate::ui::tick_box::tick_box(
                            format!("form-check-{i}"),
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
                    .when(multipart, |row| {
                        row.child(
                            edit_cell()
                                .w(KIND_WIDTH)
                                .child(Select::new(&kind).form_control().w_full()),
                        )
                    })
                    .child(edit_cell().child(value_cell))
                    .child(remove_cell(
                        Button::new(format!("del-form-{i}"))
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
        let mut cells = vec![edit_cell().child(var_input::wrap(
            &draft.key,
            Input::new(&draft.key)
                .form_control()
                .on_paste(table_paste::handler(table.clone(), at, Cell::Key)),
            cx,
        ))];
        if multipart {
            cells.push(edit_cell().w(KIND_WIDTH));
        }
        cells.push(edit_cell().child(var_input::wrap(
            &draft.value,
            Input::new(&draft.value)
                .form_control()
                .on_paste(table_paste::handler(table.clone(), at, Cell::Value)),
            cx,
        )));
        rows.push(draft_row::draft_row(cells));
        let mut columns = vec![edit_head().child("Key")];
        if multipart {
            columns.push(edit_head().w(KIND_WIDTH).child("Type"));
            columns.push(edit_head().child("Value or path"));
        } else {
            columns.push(edit_head().child("Value"));
        }
        Table::new()
            .child(edit_table_header(columns))
            .child(edit_table_body(rows, cx))
    }
}
