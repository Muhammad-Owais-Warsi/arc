use crate::ui::GhostButton;
use gpui_kit::ObjectFit;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Editor;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tab::{self, Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, ColorName, Icon, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::ResponsePanel;

use crate::http::Response;
use crate::ui::{IconName, Spinner};

impl ResponsePanel {
    fn render_status_tag(data: &Response) -> impl IntoElement {
        let color = match data.status_code {
            200..=299 => ColorName::Green,
            300..=399 => ColorName::Yellow,
            _ => ColorName::Red,
        };

        h_flex().gap_2().items_center().child(
            Tag::color(color)
                .child(format!(
                    "{} {}",
                    data.status_code.to_string(),
                    data.status_text.to_string()
                ))
                .outline()
                .xsmall(),
        )
    }

    fn render_size(data: &Response, cx: &App) -> impl IntoElement {
        let req_hdr = Self::format_size(data.request.header_size);
        let req_body = Self::format_size(data.request.body_size);
        let req_total = Self::format_size(data.request.size);

        let res_hdr = Self::format_size(data.headers.response_size);
        let res_body = Self::format_size(data.body.response_size);
        let res_total = Self::format_size(data.response_size);

        Popover::new("response-size-popover")
            .anchor(Anchor::BottomLeft)
            .trigger(
                Button::new("response-size")
                    .label(res_total.clone())
                    .ghost_on_panel(cx)
                    .xsmall(),
            )
            .content(move |_, _window, cx| {
                let theme = cx.theme();

                let row = |label: SharedString, value: SharedString| {
                    h_flex()
                        .justify_between()
                        .items_center()
                        .w_full()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(label),
                        )
                        .child(div().text_xs().child(value))
                };

                v_flex()
                    .p_2p5()
                    .gap_2p5()
                    .min_w(rems(13.75))
                    // Request
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Icon::new(IconName::ArrowUp)
                                            .small()
                                            .text_color(theme.danger),
                                    )
                                    .child(div().text_sm().child("Request")),
                            )
                            .child(row("Headers".into(), req_hdr.clone().into()))
                            .child(row("Body".into(), req_body.clone().into()))
                            .child(row("Total".into(), req_total.clone().into())),
                    )
                    .child(div().h(rems(0.0625)).w_full().bg(theme.border))
                    // Response
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Icon::new(IconName::ArrowDown)
                                            .small()
                                            .text_color(theme.success),
                                    )
                                    .child(div().text_sm().child("Response")),
                            )
                            .child(row("Headers".into(), res_hdr.clone().into()))
                            .child(row("Body".into(), res_body.clone().into()))
                            .child(row("Total".into(), res_total.clone().into())),
                    )
            })
    }

    fn render_duration(data: &Response, cx: &App) -> impl IntoElement {
        let ms = data.duration.as_secs_f64() * 1000.0;

        Button::new("time-duration")
            .label(format!("{:.2} ms", ms))
            .ghost_on_panel(cx)
            .xsmall()
    }

    fn render_headers_table(headers: &[(String, String)], cx: &App) -> impl IntoElement {
        let theme = cx.theme();

        div()
            .id("response-headers-vscroll")
            .w_full()
            .h_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_y_scrollbar()
            .child(
                div()
                    .id("response-headers-hscroll")
                    .w_full()
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex_col()
                            .w_full()
                            .min_w(rems(27.))
                            .child(
                                h_flex()
                                    .flex_none()
                                    .h_7()
                                    .items_center()
                                    .bg(theme.table_head)
                                    .text_color(theme.table_head_foreground)
                                    .border_b_1()
                                    .border_color(theme.table_row_border)
                                    .child(
                                        div()
                                            .w(rems(12.5))
                                            .flex_none()
                                            .px_3()
                                            .text_sm()
                                            .font_semibold()
                                            .child("Key"),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(rems(14.5))
                                            .px_3()
                                            .text_sm()
                                            .font_semibold()
                                            .child("Value"),
                                    ),
                            )
                            .children(headers.iter().map(|(key, value)| {
                                h_flex()
                                    .flex_none()
                                    .h_7()
                                    .items_center()
                                    .border_b_1()
                                    .border_color(theme.table_row_border)
                                    .child(
                                        div()
                                            .w(rems(12.5))
                                            .flex_none()
                                            .px_3()
                                            .text_sm()
                                            .text_ellipsis()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(key.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(rems(14.5))
                                            .px_3()
                                            .text_sm()
                                            .text_ellipsis()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(value.clone()),
                                    )
                            })),
                    ),
            )
    }

    fn render_cookies_table(cookies: &[(String, String)], cx: &App) -> impl IntoElement {
        let theme = cx.theme();

        div()
            .id("response-cookies-vscroll")
            .w_full()
            .h_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_y_scrollbar()
            .child(
                div()
                    .id("response-cookies-hscroll")
                    .w_full()
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex_col()
                            .w_full()
                            .min_w(rems(27.))
                            .child(
                                h_flex()
                                    .flex_none()
                                    .h_7()
                                    .items_center()
                                    .bg(theme.table_head)
                                    .text_color(theme.table_head_foreground)
                                    .border_b_1()
                                    .border_color(theme.table_row_border)
                                    .child(
                                        div()
                                            .w(rems(12.5))
                                            .flex_none()
                                            .px_3()
                                            .text_sm()
                                            .font_semibold()
                                            .child("Key"),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(rems(14.5))
                                            .px_3()
                                            .text_sm()
                                            .font_semibold()
                                            .child("Value"),
                                    ),
                            )
                            .children(cookies.iter().map(|(key, value)| {
                                h_flex()
                                    .flex_none()
                                    .h_7()
                                    .items_center()
                                    .border_b_1()
                                    .border_color(theme.table_row_border)
                                    .child(
                                        div()
                                            .w(rems(12.5))
                                            .flex_none()
                                            .px_3()
                                            .text_sm()
                                            .text_ellipsis()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(key.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(rems(14.5))
                                            .px_3()
                                            .text_sm()
                                            .text_ellipsis()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(value.clone()),
                                    )
                            })),
                    ),
            )
    }
}

impl ResponsePanel {
    fn render_binary(
        &self,
        kind: SharedString,
        detail: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.hex_open() {
            return v_flex()
                .size_full()
                .child(self.render_binary_bar(kind, detail, cx))
                .child(
                    div()
                        .id("response-hex")
                        .flex_1()
                        .min_h(px(0.))
                        .w_full()
                        .overflow_scroll()
                        .p_3()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(self.hex_text().unwrap_or_default()),
                )
                .into_any_element();
        }

        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_1p5()
            .child(
                Icon::new(IconName::File)
                    .size_7()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(kind.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail.clone()),
            )
            .child(
                h_flex()
                    .mt_2p5()
                    .gap_2()
                    .child(
                        Button::new("response-save")
                            .small()
                            .label("Save as…")
                            .icon(IconName::ArrowDown)
                            .on_click(cx.listener(|this, _, _window, cx| this.save_body(cx))),
                    )
                    .child(
                        Button::new("response-hex-open")
                            .small()
                            .ghost_on_panel(cx)
                            .label("View as hex")
                            .on_click(cx.listener(|this, _, _window, cx| this.toggle_hex(cx))),
                    ),
            )
            .into_any_element()
    }

    fn render_html(&self, cx: &mut Context<Self>) -> AnyElement {
        let preview = self.html_preview();
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .h_7()
                    .items_center()
                    .justify_end()
                    .px_3()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("response-html-source")
                            .xsmall()
                            .ghost_on_panel(cx)
                            .selected(!preview)
                            .label("Source")
                            .on_click(cx.listener(|this, _, _window, cx| {
                                if this.html_preview() {
                                    this.toggle_html_preview(cx);
                                }
                            })),
                    )
                    .child(
                        Button::new("response-html-preview")
                            .xsmall()
                            .ghost_on_panel(cx)
                            .selected(preview)
                            .label("Preview")
                            .on_click(cx.listener(|this, _, _window, cx| {
                                if !this.html_preview() {
                                    this.toggle_html_preview(cx);
                                }
                            })),
                    ),
            )
            .child(if preview {
                div()
                    .id("response-html-preview-body")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_scroll()
                    .p_3()
                    .text_color(cx.theme().foreground)
                    .child(gpui_kit::component::text::html(
                        self.html_source().unwrap_or_default(),
                    ))
                    .into_any_element()
            } else {
                Editor::new(&self.body_editor())
                    .w_full()
                    .flex_1()
                    .appearance(false)
                    .readonly(true)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_binary_bar(
        &self,
        kind: SharedString,
        detail: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        h_flex()
            .flex_none()
            .w_full()
            .h_7()
            .items_center()
            .gap_2()
            .px_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child(kind),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
            .child(
                Button::new("response-save-bar")
                    .xsmall()
                    .ghost_on_panel(cx)
                    .label("Save as…")
                    .on_click(cx.listener(|this, _, _window, cx| this.save_body(cx))),
            )
            .child(
                Button::new("response-hex-close")
                    .xsmall()
                    .ghost_on_panel(cx)
                    .label("Hide hex")
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_hex(cx))),
            )
            .into_any_element()
    }
}

impl Render for ResponsePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("response-panel")
            .key_context("ResponsePanel")
            .w_full()
            .min_w(px(0.))
            .h_full()
            .min_h(px(0.))
            .v_flex()
            .bg(cx.theme().tokens.sidebar)
            .child(
                h_flex()
                    .w_full()
                    .flex_none()
                    .px_3()
                    .py_1p5()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_sm().child("Response"))
                    .child(self.render_live_status(cx).unwrap_or_else(|| self.response_data().map_or_else(
                        || div().into_any_element(),
                        |data| {
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(Self::render_status_tag(data))
                                .child(Self::render_duration(data, cx))
                                .child(Self::render_size(data, cx))
                                .into_any_element()
                        },
                    ))),
            )
            .child(
                crate::ui::tab_strip(
                    "response-config",
                    ["Body", "Headers", "Cookies"],
                    self.selected_tab(),
                    {
                        let panel = cx.entity().downgrade();
                        move |ix, _, cx| {
                            let _ = panel.update(cx, |panel, cx| panel.select_tab(ix, cx));
                        }
                    },
                    window,
                    cx,
                )
                .bg(cx.theme().tokens.tab_bar),
            )
            // Content area: flex_1 takes remaining height after header+tabbar.
            // All three tab panes are absolute-positioned inside so they fill
            // this box; inactive ones are hidden.
            .child(
                div()
                    .id("response-content")
                    .relative()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .bg(cx.theme().background)
                    // Body tab
                    .child(
                        div()
                            .id("response-body-hscroll")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .v_flex()
                            .when(self.selected_tab() != 0, |this| this.hidden())
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_hidden()
                                    .child(if let Some(image) = self.image() {
                                        div()
                                            .size_full()
                                            .p_3()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                img(image)
                                                    .max_w_full()
                                                    .max_h_full()
                                                    .object_fit(ObjectFit::Contain),
                                            )
                                            .into_any_element()
                                    } else if let Some((kind, detail)) = self.binary() {
                                        self.render_binary(kind, detail, cx)
                                    } else if self.is_html() {
                                        self.render_html(cx)
                                    } else if self.is_formatting() {
                                        div()
                                            .size_full()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap_2()
                                            .child(
                                                Spinner::new()
                                                    .large()
                                                    .color(cx.theme().muted_foreground),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Formatting…"),
                                            )
                                            .into_any_element()
                                    } else if self.is_stream() {
                                        let raw = Editor::new(&self.body_editor())
                                            .w_full()
                                            .h_full()
                                            .appearance(false)
                                            .readonly(true)
                                            .into_any_element();
                                        self.render_stream_body(raw, cx)
                                    } else {
                                        Editor::new(&self.body_editor())
                                            .w_full()
                                            .h_full()
                                            .appearance(false)
                                            .readonly(true)
                                            .into_any_element()
                                    }),
                            ),
                    )
                    // Headers tab
                    .child({
                        let headers = self
                            .response_data()
                            .map(|d| d.headers.headers.as_slice())
                            .unwrap_or(&[]);
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .v_flex()
                            .when(self.selected_tab() != 1, |this| this.hidden())
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_hidden()
                                    .child(Self::render_headers_table(headers, cx)),
                            )
                    })
                    // Cookies tab
                    .child({
                        let cookies = self
                            .response_data()
                            .map(|d| d.cookies.as_slice())
                            .unwrap_or(&[]);
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .v_flex()
                            .when(self.selected_tab() != 2, |this| this.hidden())
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_hidden()
                                    .child(Self::render_cookies_table(cookies, cx)),
                            )
                    }),
            )
    }
}
