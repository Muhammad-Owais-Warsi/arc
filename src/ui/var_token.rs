use gpui_kit::component::input::{InlineTokenContext, InputToken};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::fs::scope::{Found, Place};
use crate::theme::MONO_FONT;
use crate::ui::IconName;

const CARD_WIDTH: Rems = rems(18.);
const SECRET_DOTS: &str = "••••••••";

pub(crate) const TOKEN_RADIUS: f32 = 3.;
pub(crate) const TOKEN_EDGE: f32 = 0.28;
pub(crate) const TOKEN_FILL: f32 = 0.12;

pub fn render(token: &InlineTokenContext, cx: &App) -> AnyElement {
    let name = token.token().label().clone();
    let found = crate::fs::variables::current().get(&name).cloned();
    let accent = match found {
        Some(_) => cx.theme().primary,
        None => cx.theme().danger,
    };
    div()
        .id(("env-token", token.range().start))
        .flex()
        .tooltip(move |window, cx| {
            let name = name.clone();
            let found = found.clone();
            Tooltip::element(move |_, cx| card(&name, found.as_ref(), cx))
                .p_0()
                .build(window, cx)
        })
        .child(
            InputToken::new(token)
                .px_1()
                .gap(px(3.))
                .rounded(px(TOKEN_RADIUS))
                .border_color(accent.alpha(TOKEN_EDGE))
                .bg(accent.alpha(TOKEN_FILL))
                .text_color(accent),
        )
        .into_any_element()
}

fn card(name: &SharedString, found: Option<&Found>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let header = h_flex()
        .justify_between()
        .gap_2()
        .child(div().font_family(MONO_FONT).text_xs().text_color(muted).truncate().child(name.clone()))
        .when_some(found, |this, found| this.child(environment_chip(&found.environment, cx)));
    let body = match found {
        Some(found) => defined(found, cx),
        None => missing(cx),
    };
    v_flex()
        .w(CARD_WIDTH)
        .px_2p5()
        .py_2()
        .gap_1p5()
        .child(header)
        .children(body)
        .into_any_element()
}

fn defined(found: &Found, cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let value = match (found.secret, found.value.is_empty()) {
        (_, true) => div().text_sm().italic().text_color(muted).child("Empty"),
        (true, false) => h_flex()
            .gap_1p5()
            .text_sm()
            .child(Icon::new(IconName::Lock).xsmall().text_color(muted))
            .child(div().font_family(MONO_FONT).child(SECRET_DOTS)),
        (false, false) => div()
            .font_family(MONO_FONT)
            .text_sm()
            .text_color(theme.foreground)
            .line_clamp(4)
            .child(found.value.clone()),
    };
    let (icon, place) = match &found.place {
        Place::Request => (IconName::File, "This request".to_string()),
        Place::Folder(name) => (IconName::Folder, name.clone()),
        Place::Workspace => (IconName::BriefcaseBusiness, "Workspace".to_string()),
    };
    let source = h_flex()
        .pt_1p5()
        .gap_1p5()
        .border_t_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(muted)
        .child(Icon::new(icon).xsmall())
        .child(div().truncate().child(place));
    vec![value.into_any_element(), source.into_any_element()]
}

fn missing(cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let active = crate::fs::env::read_active();
    let headline = match active.is_empty() {
        true => "Not set".to_string(),
        false => format!("Not set for {active}"),
    };
    vec![
        div().text_sm().text_color(theme.danger).child(headline).into_any_element(),
        div()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child("Add it in the Variables tab of this request, a folder, or the workspace.")
            .into_any_element(),
    ]
}

fn environment_chip(environment: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let every = environment.is_empty();
    let color = if every { theme.muted_foreground } else { theme.primary };
    let label: SharedString = if every { "All environments".into() } else { environment.to_string().into() };
    div()
        .flex_none()
        .px_1p5()
        .rounded(px(3.))
        .text_xs()
        .text_color(color)
        .bg(color.alpha(0.12))
        .child(label)
        .into_any_element()
}
