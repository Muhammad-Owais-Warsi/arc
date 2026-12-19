use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, ColorName, Sizable};
use gpui_kit::*;

use super::tokens::Tokens;

#[derive(IntoElement)]
pub struct MethodTag {
    label: SharedString,
}

pub fn method_tag(method: &str) -> MethodTag {
    MethodTag {
        label: method.to_string().into(),
    }
}

fn hue(method: &str) -> ColorName {
    match method {
        "GET" => ColorName::Green,
        "POST" => ColorName::Blue,
        "PUT" => ColorName::Yellow,
        "PATCH" => ColorName::Orange,
        "DELETE" => ColorName::Red,
        "HEAD" => ColorName::Purple,
        "OPTIONS" => ColorName::Gray,
        _ => ColorName::Neutral,
    }
}

pub fn method_color(method: &str, cx: &App) -> Hsla {
    match cx.theme().is_dark() {
        true => hue(method).scale(300),
        false => hue(method).scale(600),
    }
}

impl RenderOnce for MethodTag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        Tag::color(hue(&self.label))
            .outline()
            .xsmall()
            .flex_none()
            .px_1()
            .py_0()
            .bg(tokens.element_background)
            .border_color(tokens.border)
            .font_family(cx.theme().mono_font_family.clone())
            .child(self.label)
    }
}
