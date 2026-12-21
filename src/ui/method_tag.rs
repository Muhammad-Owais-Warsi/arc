use gpui_kit::component::{ActiveTheme, ColorName};
use gpui_kit::*;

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

pub fn short_method(method: &str) -> &str {
    match method {
        "DELETE" => "DEL",
        "OPTIONS" => "OPT",
        other => other,
    }
}

impl RenderOnce for MethodTag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = match hue(&self.label) {
            ColorName::Neutral => cx.theme().muted_foreground,
            _ => method_color(&self.label, cx),
        };
        div()
            .flex_none()
            .text_xs()
            .font_family(cx.theme().mono_font_family.clone())
            .text_color(color)
            .child(short_method(&self.label).to_string())
    }
}
