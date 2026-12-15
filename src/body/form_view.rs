use crate::ui::GhostButton;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, StyledExt};
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::ObjectFit;
use gpui_kit::*;

use crate::ui::IconName;
use crate::ui::metrics::space;
use gpui_kit::component::Icon;

use super::form::FormFields;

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
            .gap(px(4.))
            .pl(px(6.))
            .pr(px(2.))
            .py(px(2.))
            .rounded(px(4.))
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
                            .w(px(360.))
                            .h(px(280.))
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let multipart = self.is_multipart();
        let preview_row = self.preview_row();
        let rows = self.row_inputs();
        let paths: Vec<String> = rows
            .iter()
            .map(|(_, value, _, _, _)| value.read(cx).value().to_string())
            .collect();

        v_flex()
            .gap(rems(0.75))
            .child(
                h_flex().items_center().child(div().flex_1()).child(
                    Button::new("add-form-field")
                        .small()
                        .label("Add Field")
                        .icon(IconName::Plus)
                        .tooltip("Add Field")
                        .ghost_on_panel(cx)
                        .on_click(cx.listener(|this: &mut Self, _, window, cx| {
                            this.add_row(window, cx);
                        })),
                ),
            )
            .child(
                Table::new()
                    .child(
                        TableHeader::new().w_full().child(
                            TableRow::new()
                                .child(
                                    TableHead::new()
                                        .py(px(space::BASE_06))
                                        .w(rems(2.5))
                                        .child(""),
                                )
                                .child(
                                    TableHead::new()
                                        .py(px(space::BASE_06))
                                        .flex_1()
                                        .child("Key"),
                                )
                                .when(multipart, |this| {
                                    this.child(
                                        TableHead::new()
                                            .py(px(space::BASE_06))
                                            .w(rems(4.5))
                                            .child("Type"),
                                    )
                                })
                                .child(
                                    TableHead::new()
                                        .py(px(space::BASE_06))
                                        .flex_1()
                                        .child(if multipart { "Value or path" } else { "Value" }),
                                )
                                .child(
                                    TableHead::new()
                                        .py(px(space::BASE_06))
                                        .w(rems(2.5))
                                        .child(""),
                                ),
                        ),
                    )
                    .child(
                        TableBody::new().children(
                            rows.into_iter().enumerate().map(
                                |(i, (key, value, kind, active, file))| {
                                    let path = paths.get(i).cloned().unwrap_or_default();
                                    let file_row = multipart && file;
                                    let image = file_row && is_image_path(&path);
                                    TableRow::new()
                                        .child(
                                            TableCell::new()
                                                .py(px(space::BASE_06))
                                                .w(rems(2.5))
                                                .child(
                                                    Checkbox::new(format!("form-check-{i}"))
                                                        .checked(active)
                                                        .on_click(cx.listener(
                                                            move |this: &mut Self,
                                                                  checked: &bool,
                                                                  _window,
                                                                  cx| {
                                                                this.set_row_active(
                                                                    i, *checked, cx,
                                                                );
                                                            },
                                                        )),
                                                ),
                                        )
                                        .child(
                                            TableCell::new()
                                                .py(px(space::BASE_06))
                                                .flex_1()
                                                .child(crate::ui::var_input::wrap(&key, Input::new(&key).w_full(), cx)),
                                        )
                                        .when(multipart, |this| {
                                            this.child(
                                                TableCell::new()
                                                    .py(px(space::BASE_06))
                                                    .w(rems(6.))
                                                    .child(Select::new(&kind).w_full()),
                                            )
                                        })
                                        .child(
                                            TableCell::new()
                                                .py(px(space::BASE_06))
                                                .flex_1()
                                                .child(if file_row {
                                                    Self::file_cell(
                                                        i,
                                                        &path,
                                                        image,
                                                        preview_row == Some(i),
                                                        cx,
                                                    )
                                                } else {
                                                    div()
                                                        .w_full()
                                                        .child(crate::ui::var_input::wrap(&value, Input::new(&value).w_full(), cx))
                                                        .into_any_element()
                                                }),
                                        )
                                        .child(
                                            TableCell::new()
                                                .py(px(space::BASE_06))
                                                .w(rems(2.5))
                                                .flex()
                                                .justify_end()
                                                .child(
                                                    Button::new(format!("del-form-{i}"))
                                                        .ghost_on_panel(cx)
                                                        .small()
                                                        .tooltip("Delete")
                                                        .icon(IconName::Trash)
                                                        .on_click(cx.listener(
                                                            move |this: &mut Self,
                                                                  _,
                                                                  _window,
                                                                  cx| {
                                                                this.remove_row(i, cx);
                                                            },
                                                        )),
                                                ),
                                        )
                                },
                            ),
                        ),
                    ),
            )
    }
}
