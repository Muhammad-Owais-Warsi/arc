use gpui_kit::component::{Theme, h_flex, v_flex};
use gpui_kit::*;

use crate::theme::get_theme_config;

const HEIGHT: Rems = rems(7.);
const LINE: Rems = rems(0.1875);
const PILL: Rems = rems(0.4375);
const SIDEBAR: f32 = 0.26;
const FILES: &[f32] = &[0.6, 0.8, 0.5, 0.7, 0.45, 0.65];

#[derive(Clone, Copy)]
enum Ink {
    Key,
    Text,
    Number,
    Mark,
}

type Line = (f32, &'static [(Ink, f32)]);

const RESPONSE: &[Line] = &[
    (0., &[(Ink::Mark, 0.03)]),
    (0.08, &[(Ink::Key, 0.1), (Ink::Number, 0.06)]),
    (0.08, &[(Ink::Key, 0.16), (Ink::Text, 0.34)]),
    (0.08, &[(Ink::Key, 0.14), (Ink::Text, 0.46)]),
    (0.08, &[(Ink::Key, 0.2), (Ink::Mark, 0.03)]),
    (0.16, &[(Ink::Key, 0.12), (Ink::Text, 0.28)]),
    (0.16, &[(Ink::Key, 0.18), (Ink::Number, 0.12)]),
    (0.08, &[(Ink::Mark, 0.03)]),
    (0., &[(Ink::Mark, 0.03)]),
];

pub struct ThemePreview {
    theme: Theme,
}

impl ThemePreview {
    pub fn of(name: &'static str, cx: &App) -> Option<Self> {
        let config = get_theme_config(cx, &name.into())?;
        let mut theme = Theme::default();
        theme.apply_config(&config);
        Some(Self { theme })
    }

    pub fn render(&self) -> Div {
        h_flex()
            .w_full()
            .h(HEIGHT)
            .items_stretch()
            .overflow_hidden()
            .rounded_md()
            .border_1()
            .border_color(self.theme.border)
            .bg(self.theme.background)
            .child(self.render_files())
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(self.render_address())
                    .child(self.render_response()),
            )
    }

    fn render_files(&self) -> Div {
        let ink = self.theme.muted_foreground.opacity(0.5);
        v_flex()
            .w(relative(SIDEBAR))
            .flex_none()
            .p_2()
            .gap_1p5()
            .bg(self.theme.sidebar)
            .border_r_1()
            .border_color(self.theme.border)
            .children(FILES.iter().map(|width| line(*width, ink)))
    }

    fn render_address(&self) -> Div {
        let pill = |width: f32, color: Hsla| {
            div()
                .flex_none()
                .w(relative(width))
                .h(PILL)
                .rounded_sm()
                .bg(color)
        };
        h_flex()
            .p_2()
            .gap_1()
            .border_b_1()
            .border_color(self.theme.border)
            .child(pill(0.14, self.theme.green))
            .child(
                h_flex()
                    .flex_1()
                    .child(line(0.7, self.theme.foreground.opacity(0.6))),
            )
            .child(pill(0.14, self.theme.primary))
    }

    fn render_response(&self) -> Div {
        v_flex()
            .p_2()
            .gap_1()
            .children(RESPONSE.iter().map(|(indent, inks)| {
                h_flex()
                    .w_full()
                    .gap_1()
                    .pl(relative(*indent))
                    .children(inks.iter().map(|(ink, width)| line(*width, self.color(*ink))))
            }))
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

fn line(width: f32, color: Hsla) -> Div {
    div()
        .flex_none()
        .w(relative(width))
        .h(LINE)
        .rounded_full()
        .bg(color)
}
