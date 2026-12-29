use crate::ui::GhostButton;
use gpui_kit::ObjectFit;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Editor;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::ResponsePanel;

const SIZE_COLUMN: Rems = rems(4.5);
const COOKIE_NAME: Rems = rems(9.);
const COOKIE_DOMAIN: Rems = rems(9.);
const COOKIE_PATH: Rems = rems(5.);
const COOKIE_EXPIRES: Rems = rems(9.);
const COOKIE_FLAGS: Rems = rems(7.);

use crate::http::Response;
use crate::http::response::ResponseCookie;
use crate::ui::{IconName, MenuButton, MenuItem, Spinner};
use gpui_kit::component::diff::{Diff, DiffChangeIndicator, DiffHunkSeparator};

use super::history::{status_label, when};

impl ResponsePanel {
    fn render_status(data: &Response, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let color = match data.status_code {
            200..=299 => theme.success,
            300..=399 => theme.warning,
            _ => theme.danger,
        };
        let label = match data.status_code {
            0 => data.status_text.clone(),
            code => format!("{code} {}", data.status_text).trim_end().to_string(),
        };

        h_flex()
            .gap_1p5()
            .items_center()
            .text_xs()
            .font_medium()
            .text_color(color)
            .child(div().flex_none().size_1p5().rounded_full().bg(color))
            .child(label)
    }

    fn render_figure(text: String, cx: &App) -> Div {
        div().text_xs().text_color(cx.theme().muted_foreground).child(text)
    }

    fn render_size(data: &Response, cx: &App) -> impl IntoElement {
        let rows = [
            ("Headers", data.request.header_size, data.headers.response_size),
            ("Body", data.request.body_size, data.body.response_size),
            ("Total", data.request.size, data.response_size),
        ];
        Popover::new("response-size-popover")
            .anchor(Anchor::BottomLeft)
            .trigger(
                Button::new("response-size")
                    .label(Self::format_size(data.response_size))
                    .ghost_on_panel(cx)
                    .xsmall()
                    .px_0p5()
                    .text_color(cx.theme().muted_foreground),
            )
            .content(move |_, _window, cx| {
                let theme = cx.theme();
                let (muted, border) = (theme.muted_foreground, theme.border);
                let figure = |text: String| div().w(SIZE_COLUMN).text_right().child(text);
                let heading = |icon: IconName, label: &'static str, color: Hsla| {
                    h_flex()
                        .w(SIZE_COLUMN)
                        .justify_end()
                        .gap_1()
                        .child(Icon::new(icon).xsmall().text_color(color))
                        .child(label)
                };
                v_flex()
                    .py_1()
                    .text_xs()
                    .child(
                        h_flex()
                            .px_3()
                            .py_1()
                            .gap_4()
                            .text_color(muted)
                            .child(div().flex_1().child("Size"))
                            .child(heading(IconName::ArrowUp, "Sent", theme.danger))
                            .child(heading(IconName::ArrowDown, "Received", theme.success)),
                    )
                    .children(rows.iter().map(|(label, sent, received)| {
                        let total = *label == "Total";
                        h_flex()
                            .px_3()
                            .py_1()
                            .gap_4()
                            .when(total, |row| {
                                row.mt_0p5().border_t_1().border_color(border).font_semibold()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .when(!total, |label| label.text_color(muted))
                                    .child(*label),
                            )
                            .child(figure(Self::format_size(*sent)))
                            .child(figure(Self::format_size(*received)))
                    }))
            })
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

    fn render_cookies_table(cookies: &[ResponseCookie], cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, mono) = (
            theme.muted_foreground,
            theme.table_row_border,
            theme.mono_font_family.clone(),
        );
        let cell = |width: Rems| div().w(width).flex_none().px_3().truncate();
        let saved_note = match cookies.is_empty() {
            true => "This response set no cookies.",
            false => "Kept for this workspace, so later requests to the same site send them.",
        };
        v_flex()
            .size_full()
            .child(
                div()
                    .id("response-cookies-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .min_w(rems(40.))
                            .text_sm()
                            .child(
                                h_flex()
                                    .h_7()
                                    .bg(theme.table_head)
                                    .text_color(theme.table_head_foreground)
                                    .border_b_1()
                                    .border_color(border)
                                    .font_semibold()
                                    .child(cell(COOKIE_NAME).child("Name"))
                                    .child(div().flex_1().min_w_0().px_3().child("Value"))
                                    .child(cell(COOKIE_DOMAIN).child("Domain"))
                                    .child(cell(COOKIE_PATH).child("Path"))
                                    .child(cell(COOKIE_EXPIRES).child("Expires"))
                                    .child(cell(COOKIE_FLAGS).child("Flags")),
                            )
                            .children(cookies.iter().map(|cookie| {
                                h_flex()
                                    .h_7()
                                    .border_b_1()
                                    .border_color(border)
                                    .child(cell(COOKIE_NAME).child(cookie.name.clone()))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .px_3()
                                            .truncate()
                                            .font_family(mono.clone())
                                            .child(cookie.value.clone()),
                                    )
                                    .child(
                                        cell(COOKIE_DOMAIN)
                                            .text_color(muted)
                                            .child(cookie.domain.clone().unwrap_or_default()),
                                    )
                                    .child(
                                        cell(COOKIE_PATH)
                                            .text_color(muted)
                                            .child(cookie.path.clone().unwrap_or_default()),
                                    )
                                    .child(
                                        cell(COOKIE_EXPIRES)
                                            .text_xs()
                                            .text_color(muted)
                                            .child(crate::cookies::expiry(cookie.expires)),
                                    )
                                    .child(
                                        cell(COOKIE_FLAGS)
                                            .text_xs()
                                            .text_color(muted)
                                            .child(crate::cookies::flags(cookie.secure, cookie.http_only)),
                                    )
                            })),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .px_3()
                    .py_1p5()
                    .gap_2()
                    .justify_between()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(muted)
                    .child(div().min_w_0().truncate().child(saved_note))
                    .child(
                        Button::new("manage-cookies")
                            .label("Manage Cookies…")
                            .ghost_on_panel(cx)
                            .xsmall()
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(crate::actions::arc::OpenCookies), cx)
                            }),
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

    fn render_held_back(&self, size: usize, cx: &mut Context<Self>) -> AnyElement {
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
                    .child("Large response"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(Self::format_size(size)),
            )
            .child(
                h_flex()
                    .mt_2p5()
                    .gap_2()
                    .child(
                        Button::new("response-show-large")
                            .small()
                            .label("Show response")
                            .on_click(cx.listener(|this, _, window, cx| this.show_held_back(window, cx))),
                    )
                    .child(
                        Button::new("response-save-large")
                            .small()
                            .ghost_on_panel(cx)
                            .label("Save as…")
                            .icon(IconName::ArrowDown)
                            .on_click(cx.listener(|this, _, _window, cx| this.save_body(cx))),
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
                    .min_h(crate::ui::metrics::tab::height())
                    .pl_3()
                    .pr_1()
                    .gap_2()
                    .items_center()
                    .justify_between()
                    .bg(crate::ui::tokens::Tokens::of(cx).tab_bar_background)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().text_sm().flex_none().child("Response"))
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(self.render_live_status(cx).unwrap_or_else(|| self.response_data().map_or_else(
                                || div().into_any_element(),
                                |data| {
                                    h_flex()
                                        .gap_4()
                                        .pr_1p5()
                                        .items_center()
                                        .child(Self::render_status(data, cx))
                                        .child(Self::render_figure(crate::http::failure::elapsed(data.duration), cx))
                                        .when(data.status_code != 0, |bar| bar.child(Self::render_size(data, cx)))
                                        .into_any_element()
                                },
                            )))
                            .when(self.keeps_history(), |bar| bar.child(self.render_history_menu(cx))),
                    ),
            )
            .children(self.render_past_bar(cx))
            .when(self.is_comparing(), |panel| panel.child(self.render_compare(cx)))
            .when(!self.is_comparing(), |panel| panel.child(self.render_tabs_and_content(window, cx)))
    }
}

fn history_label(summary: &crate::fs::history::Summary) -> String {
    let mut parts = vec![
        when(summary.sent_at),
        status_label(summary),
        crate::http::failure::elapsed(std::time::Duration::from_micros(summary.duration_us)),
        ResponsePanel::format_size(summary.size),
    ];
    if !summary.environment.is_empty() {
        parts.push(summary.environment.clone());
    }
    parts.join(" · ")
}

impl ResponsePanel {
    fn render_history_menu(&self, cx: &mut Context<Self>) -> MenuButton {
        let panel = cx.entity().downgrade();
        let entries = self.history().to_vec();
        let shown = self.viewing().map(|summary| summary.id).or(entries.first().map(|summary| summary.id));
        let trigger = Button::new("response-history")
            .ghost_on_panel(cx)
            .xsmall()
            .icon(IconName::History)
            .tooltip("Response History");
        MenuButton::new("response-history-menu", trigger, Anchor::TopRight, move |mut menu, _, _| {
            menu = menu.heading("Response History");
            if entries.is_empty() {
                return menu.item(MenuItem::new("Responses you send are kept here", |_, _| {}).disabled(true));
            }
            for summary in entries.clone() {
                let panel = panel.clone();
                let checked = Some(summary.id) == shown;
                let label = history_label(&summary);
                menu = menu.item(
                    MenuItem::new(label, move |window, cx| {
                        let summary = summary.clone();
                        let _ = panel.update(cx, |panel, cx| panel.show_past(summary, window, cx));
                    })
                    .checked(checked),
                );
            }
            let panel = panel.clone();
            menu.footer().separator().item(
                MenuItem::new("Clear History", move |window, cx| {
                    let _ = panel.update(cx, |panel, cx| panel.clear_history(window, cx));
                })
                .icon(IconName::Trash),
            )
        })
    }

    fn render_past_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let summary = self.viewing()?;
        let mut note = format!("From {}", when(summary.sent_at));
        if !summary.environment.is_empty() {
            note.push_str(&format!(" in {}", summary.environment));
        }
        if summary.cut {
            note.push_str(", body cut short");
        }
        let comparing = self.is_comparing();
        Some(
            h_flex()
                .w_full()
                .flex_none()
                .px_3()
                .py_1()
                .gap_2()
                .items_center()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().tokens.tab_bar)
                .child(Icon::new(IconName::History).xsmall().text_color(cx.theme().muted_foreground))
                .child(div().flex_1().min_w_0().text_xs().text_color(cx.theme().muted_foreground).child(note))
                .when(self.can_compare(), |bar| {
                    bar.child(
                        Button::new("response-compare")
                            .ghost_on_panel(cx)
                            .xsmall()
                            .label(if comparing { "Hide Comparison" } else { "Compare with Latest" })
                            .selected(comparing)
                            .on_click(cx.listener(|panel, _, _, cx| panel.toggle_compare(cx))),
                    )
                })
                .child(
                    Button::new("response-latest")
                        .ghost_on_panel(cx)
                        .xsmall()
                        .label("Back to Latest")
                        .on_click(cx.listener(|panel, _, window, cx| panel.back_to_latest(window, cx))),
                )
                .into_any_element(),
        )
    }

    fn render_compare(&self, cx: &App) -> AnyElement {
        div()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .relative()
            .bg(cx.theme().background)
            .child(
                Diff::new(&self.compare_state())
                    .hunk_separator(DiffHunkSeparator::Simple)
                    .change_indicator(DiffChangeIndicator::Bars)
                    .soft_wrap(true)
                    .border_0()
                    .size_full(),
            )
            .into_any_element()
    }

    fn render_tabs_and_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .v_flex()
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
                    .when(self.selected_tab() == 0, |this| this.child(
                        div()
                            .id("response-body-hscroll")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .overflow_hidden()
                            .v_flex()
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
                                    } else if let Some(size) = self.held_back_size() {
                                        self.render_held_back(size, cx)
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
                    ))
                    .when(self.selected_tab() == 1, |this| this.child({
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
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_hidden()
                                    .child(Self::render_headers_table(headers, cx)),
                            )
                    }))
                    .when(self.selected_tab() == 2, |this| this.child({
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
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_hidden()
                                    .child(Self::render_cookies_table(cookies, cx)),
                            )
                    })),
            )
    }
}
