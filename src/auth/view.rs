use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{
    input::Input,
    select::Select,
    v_flex,
};
use gpui_kit::*;

use super::auth_type::AuthType;
use super::model::Auth;

impl Auth {
    fn basic_auth(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(rems(0.5))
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
                        Input::new(&self.username_input()),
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
                        Input::new(&self.password_input()),
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn bearer_auth(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(rems(0.5))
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
                        Input::new(&self.token_input()),
                        cx,
                    )),
            )
            .into_any_element()
    }
}

impl Render for Auth {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(8.))
            .child(div().w(px(150.)).child(Select::new(&self.auth_type_select())))
            .child(match self.auth_type() {
                AuthType::Bearer => Self::bearer_auth(&self, cx).into_any_element(),
                AuthType::Basic => Self::basic_auth(&self, cx).into_any_element(),
                AuthType::None => div().into_any_element(),
            })
    }
}
