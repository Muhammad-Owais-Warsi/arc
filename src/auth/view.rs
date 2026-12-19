use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{h_flex, input::Input, select::Select, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::{FormControl, pane_toolbar};

use super::model::{Auth, Inherited};

impl Render for Auth {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label_color = cx.theme().muted_foreground;
        let fields = self.fields().into_iter().map(|(label, input)| {
            div()
                .child(div().text_xs().text_color(label_color).mb_1().child(label))
                .child(crate::ui::var_input::wrap(
                    input,
                    Input::new(input).form_control(),
                    cx,
                ))
        });
        let mut fields: Vec<_> = fields.collect();
        if let Some(picker) = self.placement_picker() {
            fields.push(
                div()
                    .child(div().text_xs().text_color(label_color).mb_1().child("Add To"))
                    .child(
                        div()
                            .w(rems(9.375))
                            .child(Select::new(picker).form_control()),
                    ),
            );
        }
        v_flex()
            .child(
                pane_toolbar(cx).child(
                    div()
                        .w(rems(12.5))
                        .child(Select::new(self.picker()).form_control()),
                ),
            )
            .when_some(self.inherited().cloned(), |pane, inherited| {
                pane.child(inherited_note(inherited, cx))
            })
            .when(!fields.is_empty(), |pane| {
                pane.child(v_flex().p_3().gap_3().children(fields))
            })
    }
}

fn inherited_note(inherited: Inherited, cx: &mut Context<Auth>) -> Div {
    let note = h_flex()
        .p_3()
        .flex_wrap()
        .text_sm()
        .text_color(cx.theme().muted_foreground);
    let Some((name, path)) = inherited.folder else {
        return note.child("No folder above sets auth, so requests here are sent without any.");
    };
    let link = cx.theme().link;
    let opened = name.clone();
    note.child(format!("Uses {} from\u{a0}", inherited.scheme))
        .child(
            div()
                .id("inherited-folder")
                .text_color(link)
                .cursor_pointer()
                .hover(|this| this.underline())
                .child(name)
                .on_click(cx.listener(move |auth, _, _, cx| {
                    auth.open_folder(path.clone(), opened.clone(), cx)
                })),
        )
        .child(".")
}
