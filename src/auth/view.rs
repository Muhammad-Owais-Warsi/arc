use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{input::Input, select::Select, v_flex};
use gpui_kit::*;

use crate::ui::{FormControl, pane_toolbar};

use super::auth_type::AuthType;
use super::model::Auth;

impl Auth {
    fn basic_auth(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(rems(0.75))
            .child(
                div()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .mb_1()
                            .child("Username"),
                    )
                    .child(crate::ui::var_input::wrap(
                        &self.username_input(),
                        Input::new(&self.username_input()).form_control(),
                        cx,
                    )),
            )
            .child(
                div()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .mb_1()
                            .child("Password"),
                    )
                    .child(crate::ui::var_input::wrap(
                        &self.password_input(),
                        Input::new(&self.password_input()).form_control(),
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn bearer_auth(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(rems(0.75))
            .child(
                div()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .mb_1()
                            .child("Token"),
                    )
                    .child(crate::ui::var_input::wrap(
                        &self.token_input(),
                        Input::new(&self.token_input()).form_control(),
                        cx,
                    )),
            )
            .into_any_element()
    }
}

impl Render for Auth {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .child(
                pane_toolbar(cx).child(
                    div()
                        .w(rems(9.375))
                        .child(Select::new(&self.auth_type_select()).form_control()),
                ),
            )
            .child(match self.auth_type() {
                AuthType::Bearer => div().p_4().child(self.bearer_auth(cx)).into_any_element(),
                AuthType::Basic => div().p_4().child(self.basic_auth(cx)).into_any_element(),
                AuthType::None => div().into_any_element(),
            })
    }
}
