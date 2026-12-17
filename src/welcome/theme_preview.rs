use gpui_kit::component::{Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::theme::get_theme_config;
use crate::theme_choice::{Appearance, Family};

const HEIGHT: Rems = rems(8.5);
const TITLE_HEIGHT: Rems = rems(0.625);
const TAB_HEIGHT: Rems = rems(0.8125);
const FIELD_HEIGHT: Rems = rems(0.75);
const LINE: Rems = rems(0.1875);
const DOT: Rems = rems(0.25);
const SIDEBAR: f32 = 0.27;
const OPEN_REQUEST: usize = 1;

#[derive(Clone, Copy)]
enum Ink {
    Key,
    Text,
    Number,
    Mark,
}

#[derive(Clone, Copy)]
enum Method {
    Get,
    Post,
    Delete,
}

type Line = (f32, &'static [(Ink, f32)]);

const REQUESTS: &[(f32, Method)] = &[
    (0.5, Method::Get),
    (0.42, Method::Post),
    (0.56, Method::Get),
    (0.38, Method::Delete),
    (0.48, Method::Post),
];

const BODY: &[Line] = &[
    (0., &[(Ink::Mark, 0.02)]),
    (0.06, &[(Ink::Key, 0.12), (Ink::Text, 0.3)]),
    (0.06, &[(Ink::Key, 0.16), (Ink::Text, 0.22)]),
    (0.06, &[(Ink::Key, 0.14), (Ink::Number, 0.06)]),
    (0., &[(Ink::Mark, 0.02)]),
];

const RESPONSE: &[Line] = &[
    (0., &[(Ink::Key, 0.08), (Ink::Number, 0.1)]),
    (0., &[(Ink::Key, 0.14), (Ink::Text, 0.36)]),
];

pub struct FamilyPreview {
    light: Option<ThemePreview>,
    dark: Option<ThemePreview>,
}

impl FamilyPreview {
    pub fn of(family: &Family, cx: &App) -> Self {
        let preview = |mode| ThemePreview::of(family.theme(mode), cx);
        Self {
            light: preview(ThemeMode::Light),
            dark: preview(ThemeMode::Dark),
        }
    }

    pub fn render(&self, appearance: Appearance) -> Option<Div> {
        match appearance {
            Appearance::Light => self.light.as_ref().map(ThemePreview::render),
            Appearance::Dark => self.dark.as_ref().map(ThemePreview::render),
            Appearance::System => self
                .light
                .as_ref()
                .zip(self.dark.as_ref())
                .map(|(light, dark)| side_by_side(light, dark)),
        }
    }
}

struct ThemePreview {
    theme: Theme,
}

impl ThemePreview {
    fn of(name: &'static str, cx: &App) -> Option<Self> {
        let config = get_theme_config(cx, &name.into())?;
        let mut theme = Theme::default();
        theme.apply_config(&config);
        Some(Self { theme })
    }

    fn render(&self) -> Div {
        v_flex()
            .w_full()
            .h(HEIGHT)
            .overflow_hidden()
            .rounded_md()
            .border_1()
            .border_color(self.theme.border)
            .bg(self.theme.background)
            .child(self.render_title())
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(self.render_requests())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(self.render_tabs())
                            .child(self.render_address())
                            .child(v_flex().flex_1().p_1p5().child(self.render_code(BODY)))
                            .child(self.render_response()),
                    ),
            )
    }

    fn render_title(&self) -> Div {
        let ink = self.theme.muted_foreground.opacity(0.6);
        h_flex()
            .flex_none()
            .h(TITLE_HEIGHT)
            .px_1p5()
            .justify_between()
            .rounded_t_md()
            .bg(self.theme.title_bar)
            .border_b_1()
            .border_color(self.theme.border)
            .child(h_flex().flex_1().child(line(0.14, ink)))
            .child(
                h_flex()
                    .gap_1()
                    .children((0..3).map(|_| div().size(LINE).rounded_full().bg(ink))),
            )
    }

    fn render_requests(&self) -> Div {
        let ink = self.theme.muted_foreground;
        v_flex()
            .w(relative(SIDEBAR))
            .flex_none()
            .py_1()
            .rounded_bl_md()
            .bg(self.theme.sidebar)
            .border_r_1()
            .border_color(self.theme.border)
            .child(
                h_flex()
                    .px_1p5()
                    .py_1()
                    .child(line(0.6, ink.opacity(0.8))),
            )
            .children(REQUESTS.iter().enumerate().map(|(ix, (width, method))| {
                h_flex()
                    .w_full()
                    .pl_2p5()
                    .pr_1p5()
                    .py_1()
                    .justify_between()
                    .when(ix == OPEN_REQUEST, |this| this.bg(self.theme.list_active))
                    .child(line(*width, ink.opacity(0.5)))
                    .child(line(0.2, self.method_color(*method)))
            }))
    }

    fn render_tabs(&self) -> Div {
        h_flex()
            .flex_none()
            .h(TAB_HEIGHT)
            .items_stretch()
            .bg(self.theme.tab_bar)
            .border_b_1()
            .border_color(self.theme.border)
            .child(
                h_flex()
                    .w(relative(0.34))
                    .px_1p5()
                    .gap_1()
                    .bg(self.theme.background)
                    .border_r_1()
                    .border_color(self.theme.border)
                    .child(line(0.2, self.method_color(Method::Post)))
                    .child(line(0.44, self.theme.foreground.opacity(0.7)))
                    .child(dot(self.theme.primary)),
            )
    }

    fn render_address(&self) -> Div {
        h_flex()
            .flex_none()
            .p_1p5()
            .gap_1()
            .border_b_1()
            .border_color(self.theme.border)
            .child(
                h_flex()
                    .flex_1()
                    .h(FIELD_HEIGHT)
                    .px_1()
                    .gap_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(self.theme.border)
                    .child(line(0.1, self.method_color(Method::Post)))
                    .child(line(0.2, self.theme.primary.opacity(0.7)))
                    .child(line(0.3, self.theme.foreground.opacity(0.6))),
            )
            .child(
                h_flex()
                    .flex_none()
                    .w(relative(0.16))
                    .h(FIELD_HEIGHT)
                    .justify_center()
                    .rounded_sm()
                    .bg(self.theme.primary)
                    .child(line(0.5, self.theme.primary_foreground)),
            )
    }

    fn render_response(&self) -> Div {
        v_flex()
            .flex_none()
            .p_1p5()
            .gap_1p5()
            .border_t_1()
            .border_color(self.theme.border)
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .child(dot(self.theme.green))
                    .child(line(0.14, self.theme.green))
                    .child(line(0.1, self.theme.muted_foreground.opacity(0.6))),
            )
            .child(self.render_code(RESPONSE))
    }

    fn render_code(&self, lines: &'static [Line]) -> Div {
        v_flex()
            .w_full()
            .gap_1()
            .children(lines.iter().map(|(indent, inks)| {
                h_flex()
                    .w_full()
                    .gap_1()
                    .pl(relative(*indent))
                    .children(inks.iter().map(|(ink, width)| line(*width, self.color(*ink))))
            }))
    }

    fn method_color(&self, method: Method) -> Hsla {
        match method {
            Method::Get => self.theme.green,
            Method::Post => self.theme.blue,
            Method::Delete => self.theme.red,
        }
    }

    fn color(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Key => self.theme.blue,
            Ink::Text => self.theme.green,
            Ink::Number => self.theme.magenta,
            Ink::Mark => self.theme.muted_foreground,
        }
    }
}

fn side_by_side(light: &ThemePreview, dark: &ThemePreview) -> Div {
    let right_half = div()
        .absolute()
        .top_0()
        .right_0()
        .w(relative(0.5))
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .w(relative(2.))
                .child(dark.render()),
        );
    div()
        .relative()
        .w_full()
        .child(light.render())
        .child(right_half)
}

fn dot(color: Hsla) -> Div {
    div().flex_none().size(DOT).rounded_full().bg(color)
}

fn line(width: f32, color: Hsla) -> Div {
    div()
        .flex_none()
        .w(relative(width))
        .h(LINE)
        .rounded_full()
        .bg(color)
}
