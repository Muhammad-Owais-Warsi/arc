use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable, StyledExt, h_flex,
    select::Select,
    tab::{self, Tab, TabBar},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::actions::{CopyURL, SendRequest, StressTest};
use crate::actions::arc::CopyAsCode;
use crate::ui::{
    FormControl, GhostButton, IconName, MenuButton, MenuItem, RightClickMenu, dirty_dot,
};

use super::agent_mark::AgentSpot;
use super::model::RequestPlayground;

impl RequestPlayground {
    fn render_editor_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let url_focus = self.url_input().focus_handle(cx);
        h_flex()
            .w_full()
            .gap(rems(0.5))
            .child(
                div()
                    .w(rems(6.25))
                    .child(Select::new(&self.method_input()).form_control()),
            )
            .child(
                div()
                    .flex_1()
                    .child(crate::ui::var_input::wrap(
                        &self.url_input(),
                        Input::new(&self.url_input()).form_control().suffix(
                            h_flex().gap_1().items_center().child(
                                div()
                                    .flex()
                                    .items_center()
                                    .child(
                                        Clipboard::new("url-clip")
                                            .xsmall()
                                            .tooltip("Copy")
                                            .value(self.url_input().read(cx).value()),
                                    )
                                    .right_click_menu(move |menu, _, _| {
                                        menu.returning_to(url_focus.clone())
                                            .item(MenuItem::action("Copy URL", Box::new(CopyURL)))
                                            .item(MenuItem::action(
                                                "Copy as Code",
                                                Box::new(CopyAsCode),
                                            ))
                                    }),
                            ),
                        ),
                        cx,
                    )),
            )
            .child(
                Button::new("save")
                    .form_control()
                    .secondary()
                    .label("Save")
                    .when(self.is_dirty(), |this| this.child(dirty_dot(cx)))
                    .on_click(cx.listener(|this: &mut Self, _, window, cx| {
                        this.save(window, cx);
                    })),
            )
            .child(self.render_send(cx))
            .into_any_element()
    }

    fn render_send(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sending = self.is_sending();
        let saved = self.path().is_some();
        let page = cx.entity().downgrade();
        h_flex()
            .child(
                Button::new("send")
                    .form_control()
                    .rounded_r_none()
                    .when(sending, |this| this.danger())
                    .when(!sending, |this| this.primary())
                    .icon(if sending {
                        IconName::Stop
                    } else {
                        IconName::Send
                    })
                    .label(if sending { "Stop" } else { "Send" })
                    .on_click(cx.listener(|this: &mut Self, _, window, cx| {
                        if this.is_sending() {
                            this.cancel_pending();
                        } else {
                            this.send_request(window, cx);
                        }
                        cx.notify();
                    })),
            )
            .child(MenuButton::new(
                "send-more",
                Button::new("send-more-trigger")
                    .form_control()
                    .rounded_l_none()
                    .border_l_1()
                    .border_color(cx.theme().primary_foreground.opacity(0.25))
                    .px_1p5()
                    .when(sending, |this| this.danger())
                    .when(!sending, |this| this.primary().bg(cx.theme().primary))
                    .disabled(sending)
                    .icon(IconName::ChevronDown)
                    .tooltip("More Ways to Send"),
                Anchor::TopRight,
                move |menu, _, _| {
                    let sender = page.clone();
                    let tester = page.clone();
                    menu.shortcuts_in("RequestPlayground")
                        .item(
                            MenuItem::new("Send Once", move |window, cx| {
                                let _ = sender
                                    .update(cx, |page, cx| page.send_request(window, cx));
                            })
                            .shortcut(Box::new(SendRequest)),
                        )
                        .item(
                            MenuItem::new("Stress Test", move |_, cx| {
                                let _ = tester.update(cx, |page, cx| page.stress_test(cx));
                            })
                            .shortcut(Box::new(StressTest))
                            .disabled(!saved),
                        )
                },
            ))
    }

    fn render_config_tabs(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = cx.entity().downgrade();
        crate::ui::tab_strip(
            "request-tabs",
            ["Params", "Authorization", "Headers", "Body", "Settings"],
            self.selected_tab(),
            move |ix, _, cx| {
                let _ = page.update(cx, |page, cx| page.select_tab(ix, cx));
            },
            window,
            cx,
        )
        .when_some(self.render_add_row(cx), |tabs, button| {
            tabs.child(div().ml_auto().flex().items_center().child(button))
        })
        .into_any_element()
    }

    fn render_add_row(&self, cx: &App) -> Option<Button> {
        let button = |label: &'static str| {
            Button::new("add-row")
                .small()
                .label(label)
                .tooltip(label)
                .icon(IconName::Plus)
                .ghost_on_panel(cx)
        };
        match self.selected_tab() {
            0 => {
                let params = self.query_view();
                Some(button("Add Param").on_click(move |_, window, cx| {
                    params.update(cx, |params, cx| params.add_row(window, cx));
                }))
            }
            2 => {
                let headers = self.headers_view();
                Some(button("Add Header").on_click(move |_, window, cx| {
                    headers.update(cx, |headers, cx| headers.add_row(window, cx));
                }))
            }
            _ => None,
        }
    }

    fn render_config_content(&self, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .h_full()
            .min_h(px(0.))
            .child(
                div()
                    .w_full()
                    .h_full()
                    .min_h(px(0.))
                    .when(self.selected_tab() != 0, |this| {
                        this.absolute().top_0().left_0().right_0().hidden()
                    })
                    .child(self.query_view()),
            )
            .child(
                div()
                    .w_full()
                    .h_full()
                    .min_h(px(0.))
                    .when(self.selected_tab() != 1, |this| {
                        this.absolute().top_0().left_0().right_0().hidden()
                    })
                    .child(self.auth_view()),
            )
            .child(
                div()
                    .w_full()
                    .h_full()
                    .min_h(px(0.))
                    .when(self.selected_tab() != 2, |this| {
                        this.absolute().top_0().left_0().right_0().hidden()
                    })
                    .child(self.headers_view()),
            )
            .child(
                div()
                    .w_full()
                    .h_full()
                    .min_h(px(0.))
                    .when(self.selected_tab() != 3, |this| {
                        this.absolute().top_0().left_0().right_0().hidden()
                    })
                    .child(self.body_view()),
            )
            .child(
                div()
                    .w_full()
                    .h_full()
                    .min_h(px(0.))
                    .when(self.selected_tab() != 4, |this| {
                        this.absolute().top_0().left_0().right_0().hidden()
                    })
                    .child(self.settings_view()),
            )
            .into_any_element()
    }
}

impl Render for RequestPlayground {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The response lives in the shell's bottom aux slot now; center tabs
        // render the editor only.
        div()
            .key_context("RequestPlayground")
            .on_action((cx.listener(Self::handle_copy_url)))
            .on_action((cx.listener(Self::handle_copy_as_code)))
            .on_action((cx.listener(Self::handle_save_request)))
            .on_action((cx.listener(Self::handle_send_request)))
            .on_action((cx.listener(Self::handle_cancel_request)))
            .on_action((cx.listener(Self::handle_focus_url)))
            .size_full()
            .min_h(px(0.))
            .v_flex()
            .child(
                div().flex_none().v_flex().px_3().pt_3().pb_2().child(
                    div()
                        .relative()
                        .child(self.render_editor_bar(cx))
                        .children(self.agent_mark().glow(AgentSpot::Address, cx)),
                ),
            )
            .child(self.render_config_tabs(window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        div()
                            .size_full()
                            .overflow_y_scrollbar()
                            .child(self.render_config_content(cx)),
                    )
                    .children(self.agent_mark().glow(AgentSpot::Config, cx)),
            )
    }
}
