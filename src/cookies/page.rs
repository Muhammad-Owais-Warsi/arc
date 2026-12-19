use std::collections::BTreeMap;

use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::text::{expiry, flags};
use crate::agent::icon_button;
use crate::dock::tabs::Playground;
use crate::http::cookies::StoredCookie;
use crate::ui::{GhostButton, IconName};

const TITLE: &str = "Cookies";
const COLUMN_WIDTH: Rems = rems(56.);
const NAME_WIDTH: Rems = rems(11.);
const PATH_WIDTH: Rems = rems(6.);
const EXPIRY_WIDTH: Rems = rems(10.);
const FLAGS_WIDTH: Rems = rems(8.);

pub struct CookiesPage {
    focus: FocusHandle,
}

impl CookiesPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }

    fn summary(cookies: &[StoredCookie], sites: usize) -> String {
        match (cookies.len(), sites) {
            (0, _) => "Cookies that servers set are kept here, for this workspace only.".into(),
            (1, _) => "1 cookie, kept for this workspace only.".into(),
            (count, 1) => format!("{count} cookies for 1 site, kept for this workspace only."),
            (count, sites) => {
                format!("{count} cookies for {sites} sites, kept for this workspace only.")
            }
        }
    }

    fn render_site(
        domain: String,
        cookies: Vec<StoredCookie>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, mono) = (
            theme.muted_foreground,
            theme.table_row_border,
            theme.mono_font_family.clone(),
        );
        let site = domain.clone();
        v_flex()
            .w_full()
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .overflow_hidden()
            .child(
                h_flex()
                    .px_3()
                    .py_1p5()
                    .gap_2()
                    .bg(theme.table_head)
                    .border_b_1()
                    .border_color(border)
                    .child(div().flex_1().min_w_0().text_sm().truncate().child(domain.clone()))
                    .child(
                        Button::new(SharedString::from(format!("clear-site:{domain}")))
                            .label("Clear")
                            .ghost_on_panel(cx)
                            .xsmall()
                            .on_click(move |_, window, _| {
                                if let Some(jar) = crate::fs::workspace::cookie_jar() {
                                    jar.clear_domain(&site);
                                }
                                window.refresh();
                            }),
                    ),
            )
            .children(cookies.into_iter().enumerate().map(|(ix, cookie)| {
                let doomed = cookie.clone();
                h_flex()
                    .px_3()
                    .py_1()
                    .gap_3()
                    .items_center()
                    .text_sm()
                    .when(ix > 0, |row| row.border_t_1().border_color(border))
                    .child(div().w(NAME_WIDTH).flex_none().truncate().child(cookie.name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(mono.clone())
                            .child(cookie.value.clone()),
                    )
                    .child(
                        div()
                            .w(PATH_WIDTH)
                            .flex_none()
                            .truncate()
                            .text_color(muted)
                            .child(cookie.path.clone()),
                    )
                    .child(
                        div()
                            .w(EXPIRY_WIDTH)
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(expiry(cookie.expires)),
                    )
                    .child(
                        div()
                            .w(FLAGS_WIDTH)
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(flags(cookie.secure, cookie.http_only)),
                    )
                    .child(
                        icon_button(
                            SharedString::from(format!(
                                "remove-cookie:{}:{}:{}",
                                cookie.domain, cookie.path, cookie.name
                            )),
                            IconName::Trash,
                            "Delete Cookie",
                            cx,
                        )
                        .on_click(move |_, window, _| {
                            if let Some(jar) = crate::fs::workspace::cookie_jar() {
                                jar.remove(&doomed.domain, &doomed.path, &doomed.name);
                            }
                            window.refresh();
                        }),
                    )
            }))
            .into_any_element()
    }
}

fn column() -> Div {
    div().w_full().max_w(COLUMN_WIDTH).mx_auto().px_4()
}

impl Panel for CookiesPage {
    fn panel_name(&self) -> &'static str {
        "cookies"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for CookiesPage {}

impl Focusable for CookiesPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for CookiesPage {
    fn tab_label(&self, _: &App) -> SharedString {
        TITLE.into()
    }
}

impl Render for CookiesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let jar = crate::fs::workspace::cookie_jar();
        let cookies = jar.as_ref().map(|jar| jar.list()).unwrap_or_default();
        let mut sites: BTreeMap<String, Vec<StoredCookie>> = BTreeMap::new();
        for cookie in cookies.iter().cloned() {
            sites.entry(cookie.domain.clone()).or_default().push(cookie);
        }
        let summary = match jar {
            Some(_) => Self::summary(&cookies, sites.len()),
            None => "Open a workspace to keep cookies.".into(),
        };
        let heading = v_flex().min_w_0().child(div().text_xl().child(TITLE)).child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(summary),
        );
        let clear_all = (!cookies.is_empty()).then(|| {
            Button::new("clear-all-cookies")
                .label("Clear All")
                .ghost_on_panel(cx)
                .small()
                .on_click(|_, window, _| {
                    if let Some(jar) = crate::fs::workspace::cookie_jar() {
                        jar.clear();
                    }
                    window.refresh();
                })
        });
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex_none()
                    .py_4()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        column().child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap_4()
                                .child(heading)
                                .children(clear_all),
                        ),
                    ),
            )
            .child(
                div()
                    .id("cookies-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        column().py_4().child(
                            v_flex().gap_4().children({
                                let cx: &App = cx;
                                sites
                                    .into_iter()
                                    .map(move |(domain, cookies)| Self::render_site(domain, cookies, cx))
                                    .collect::<Vec<_>>()
                            }),
                        ),
                    ),
            )
    }
}
