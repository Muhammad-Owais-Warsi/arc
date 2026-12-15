use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{ActiveTheme, Sizable, StyledExt, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::editor_model::EnvPlayground;
use crate::actions::env::SaveEnv;
use crate::ui::IconName;
use crate::ui::metrics::space;

impl Render for EnvPlayground {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.row_inputs();
        let is_empty = rows.is_empty();

        let toolbar = h_flex()
            .w_full()
            .items_center()
            .flex_none()
            .gap(px(space::BASE_06))
            .px(px(space::BASE_16))
            .py(px(space::BASE_08))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(space::BASE_04))
                    .child(
                        div().w(rems(9.)).child(
                            Input::new(&self.name_input())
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
                    .label("Add Variable")
                    .tooltip("Add new variable")
                    .icon(IconName::Plus)
                    .ghost_on_panel(cx)
                    .small()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_variable(window, cx);
                    })),
            )
            .child(
                Button::new("save-env")
                    .outline()
                    .small()
                    .label("Save")
                    .tooltip("Save changes")
                    .when(self.is_dirty(), |this| {
                        this.child(crate::ui::dirty_dot(cx))
                    })
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.save(cx);
                    })),
            );

        let body = if is_empty {
            div()
                .flex_1()
                .min_h(px(0.))
                .v_flex()
                .items_center()
                .justify_center()
                .gap(px(space::BASE_06))
                .child(
                    div()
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
            div()
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scrollbar()
                .child(
                    Table::new()
                        .w_full()
                        .child(
                            TableHeader::new().w_full().child(
                                TableRow::new()
                                    .child(TableHead::new().py(px(space::BASE_06)).w(rems(2.5)).child(""))
                                    .child(TableHead::new().py(px(space::BASE_06)).flex_1().child("Key"))
                                    .child(TableHead::new().py(px(space::BASE_06)).flex_1().child("Value"))
                                    .child(TableHead::new().py(px(space::BASE_06)).w(rems(2.5)).child("")),
                            ),
                        )
                        .child(TableBody::new().children(rows.into_iter().enumerate().map(
                            |(i, (key, value, active))| {
                                TableRow::new()
                                    .child(
                                        TableCell::new().py(px(space::BASE_06)).w(rems(2.5)).child(
                                            Checkbox::new(format!("env-check-{i}"))
                                                .checked(active)
                                                .on_click(cx.listener(
                                                    move |this: &mut Self,
                                                          checked: &bool,
                                                          _window,
                                                          cx| {
                                                        this.set_variable_active(i, *checked, cx);
                                                    },
                                                )),
                                        ),
                                    )
                                    .child(
                                        TableCell::new().py(px(space::BASE_06)).flex_1().child(Input::new(&key).w_full()),
                                    )
                                    .child(
                                        TableCell::new().py(px(space::BASE_06))
                                            .flex_1()
                                            .child(Input::new(&value).w_full()),
                                    )
                                    .child(
                                        TableCell::new().py(px(space::BASE_06)).w(rems(2.5)).flex().justify_end().child(
                                            Button::new(format!("del-var-{i}"))
                                                .ghost_on_panel(cx)
                                                .small()
                                                .icon(IconName::Trash)
                                                .tooltip("Remove")
                                                .on_click(cx.listener(
                                                    move |this, _, _window, cx| {
                                                        this.remove_variable(i, cx);
                                                    },
                                                )),
                                        ),
                                    )
                            },
                        ))),
                )
                .into_any_element()
        };

        div()
            .key_context("EnvPlayground")
            .on_action(cx.listener(|this, _: &SaveEnv, _window, cx| {
                this.save(cx);
            }))
            .size_full()
            .min_h(px(0.))
            .v_flex()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .v_flex()
                    .px(px(space::BASE_16))
                    .py(px(space::BASE_12))
                    .child(body),
            )
    }
}
