use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{input::Input, select::Select, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::{FormControl, pane_toolbar};

use super::model::Auth;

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
        let fields: Vec<_> = fields.collect();
        v_flex()
            .child(
                pane_toolbar(cx).child(
                    div()
                        .w(rems(9.375))
                        .child(Select::new(self.picker()).form_control()),
                ),
            )
            .when(!fields.is_empty(), |pane| {
                pane.child(v_flex().p_4().gap(rems(0.75)).children(fields))
            })
    }
}
