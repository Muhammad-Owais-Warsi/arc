use gpui_kit::component::{
    ActiveTheme, StyledExt,
    input::{Editor, Enter, IndentInline},
    select::Select,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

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
            .gap(px(4.))
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(div().w(px(170.)).child(Select::new(&self.kind_select())))
                    .when(raw, |this| {
                        this.child(
                            div()
                                .w(px(110.))
                                .child(Select::new(&self.raw_format_select())),
                        )
                    }),
            )
            .child(if form_body {
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(form)
                    .into_any_element()
            } else {
                div()
                    .flex_basis(DefiniteLength::Fraction(0.75))
                    .min_h(px(0.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_sm()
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
