use gpui_kit::component::{
    ActiveTheme, Sizable, StyledExt,
    button::Button,
    input::{Editor, Enter, IndentInline},
    scroll::ScrollableElement,
    select::Select,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::{FormControl, GhostButton, IconName, pane_toolbar};

use super::model::{Body, MULTIPART_BODY_TYPE, is_form_body};

impl Render for Body {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body_type = self.body_type(cx);
        let form_body = is_form_body(&body_type);
        let raw = self.is_raw(cx);
        let form = self.form();
        form.update(cx, |fields, _| {
            fields.set_multipart(body_type == MULTIPART_BODY_TYPE);
        });

        div()
            .size_full()
            .v_flex()
            .child(
                pane_toolbar(cx)
                    .child(
                        div()
                            .w(rems(10.625))
                            .child(Select::new(&self.kind_select()).form_control()),
                    )
                    .when(form_body, |toolbar| {
                        let form = form.clone();
                        toolbar.child(div().flex_1()).child(
                            Button::new("add-form-field")
                                .small()
                                .label("Add Field")
                                .icon(IconName::Plus)
                                .tooltip("Add Field")
                                .ghost_on_panel(cx)
                                .on_click(move |_, window, cx| {
                                    form.update(cx, |form, cx| form.add_row(window, cx));
                                }),
                        )
                    })
                    .when(raw, |this| {
                        this.child(
                            div()
                                .w(rems(6.875))
                                .child(Select::new(&self.raw_format_select()).form_control()),
                        )
                    }),
            )
            .child(if form_body {
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .child(form)
                    .into_any_element()
            } else if self.is_graphql(cx) {
                self.render_graphql(cx).into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .pt_2()
                    .overflow_hidden()
                    .capture_action(cx.listener(Self::accept_suggestion_on_tab))
                    .child(
                        Editor::new(&self.body_editor())
                            .size_full()
                            .appearance(false)
                            .bordered(false),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}

impl Body {
    fn render_graphql(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pt_2()
                    .overflow_hidden()
                    .capture_action(cx.listener(Self::accept_suggestion_on_tab))
                    .child(
                        Editor::new(&self.body_editor())
                            .size_full()
                            .appearance(false)
                            .bordered(false),
                    ),
            )
            .child(
                div()
                    .px_2()
                    .py_1()
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child("Variables"),
            )
            .child(
                div()
                    .h(relative(0.35))
                    .min_h(px(72.))
                    .overflow_hidden()
                    .child(
                        Editor::new(&self.graphql_variables_editor())
                            .size_full()
                            .appearance(false)
                            .bordered(false),
                    ),
            )
    }

    fn accept_suggestion_on_tab(
        &mut self,
        _: &IndentInline,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.body_editor().read(cx).completion_menu_state().open {
            return;
        }
        cx.stop_propagation();
        window.dispatch_action(
            Box::new(Enter {
                secondary: false,
                shift: false,
            }),
            cx,
        );
    }
}
