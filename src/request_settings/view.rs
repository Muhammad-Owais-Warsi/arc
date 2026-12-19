use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::RequestSettingsPane;
use crate::ui::FormControl;

const FIELD_WIDTH: Rems = rems(9.375);

impl Render for RequestSettingsPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.settings(cx);
        let pane = cx.entity().downgrade();
        let unit = |cx: &App| div().text_xs().text_color(cx.theme().muted_foreground);
        v_flex()
            .p_3()
            .gap_4()
            .child(row(
                "Timeout",
                "Stop waiting for a response after this many milliseconds. Leave it empty to wait as long as it takes.",
                div().w(FIELD_WIDTH).child(
                    Input::new(self.timeout_input())
                        .form_control()
                        .suffix(unit(cx).child("ms")),
                ),
                cx,
            ))
            .child(row(
                "HTTP Version",
                "The protocol to speak. Auto lets the server choose.",
                div()
                    .w(FIELD_WIDTH)
                    .child(Select::new(self.version_picker()).form_control()),
                cx,
            ))
            .child(row(
                "Verify SSL Certificates",
                "Refuse servers whose certificate is self-signed, expired or for another address. Turn this off only for servers you trust.",
                switch("verify-ssl", settings.verify_ssl, pane.clone(), |pane, on, cx| {
                    pane.set_verify_ssl(on, cx)
                }),
                cx,
            ))
            .child(row(
                "Follow Redirects",
                "Go to the new address on its own when the server answers with a redirect.",
                switch("follow-redirects", settings.follow_redirects, pane.clone(), |pane, on, cx| {
                    pane.set_follow_redirects(on, cx)
                }),
                cx,
            ))
            .when(settings.follow_redirects, |this| {
                this.child(row(
                    "Maximum Redirects",
                    "Give up after this many redirects in a row.",
                    div()
                        .w(FIELD_WIDTH)
                        .child(Input::new(self.max_redirects_input()).form_control()),
                    cx,
                ))
                .child(row(
                    "Send Referer on Redirect",
                    "Tell the next server which address sent you there.",
                    switch("send-referer", settings.send_referer, pane.clone(), |pane, on, cx| {
                        pane.set_send_referer(on, cx)
                    }),
                    cx,
                ))
            })
            .child(row(
                "Send Cookies",
                "Send the workspace's saved cookies that match this address. A Cookie header you add yourself replaces them.",
                switch("send-cookies", settings.send_cookies, pane.clone(), |pane, on, cx| {
                    pane.set_send_cookies(on, cx)
                }),
                cx,
            ))
            .child(row(
                "Save Cookies",
                "Keep the cookies the server sets, so later requests can send them.",
                switch("save-cookies", settings.save_cookies, pane, |pane, on, cx| {
                    pane.set_save_cookies(on, cx)
                }),
                cx,
            ))
    }
}

fn switch(
    id: &'static str,
    checked: bool,
    pane: WeakEntity<RequestSettingsPane>,
    set: fn(&mut RequestSettingsPane, bool, &mut Context<RequestSettingsPane>),
) -> Switch {
    Switch::new(id).checked(checked).on_click(move |on, _, cx| {
        let _ = pane.update(cx, |pane, cx| set(pane, *on, cx));
    })
}

fn row(title: &'static str, description: &'static str, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(description),
                ),
        )
        .child(div().flex_none().child(control))
}
