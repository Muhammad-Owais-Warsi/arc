use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;

use crate::ui::IconName;
use crate::ui::tree_row::INDENT;

const ICON_BOX: Rems = rems(0.875);

pub fn leading(is_file: bool, expanded: bool, selected: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (icon, color) = match (is_file, expanded) {
        (true, _) if selected => (IconName::DiamondFilled, theme.primary),
        (true, _) => (IconName::Diamond, theme.muted_foreground),
        (false, true) => (IconName::FolderOpenLight, theme.primary),
        (false, false) => (IconName::FolderLight, theme.muted_foreground),
    };
    div()
        .flex_none()
        .size(ICON_BOX)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).small().text_color(color))
        .into_any_element()
}

pub fn folder_name(name: String, is_file: bool, cx: &App) -> AnyElement {
    if is_file {
        return div().child(name).into_any_element();
    }
    div()
        .text_xs()
        .font_family(cx.theme().mono_font_family.clone())
        .child(name.to_uppercase())
        .into_any_element()
}

pub fn guides(depth: usize, cx: &App) -> impl Iterator<Item = AnyElement> + use<> {
    let line = cx.theme().border;
    (0..depth).map(move |level| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(rems((level as f32 - depth as f32) * INDENT + ICON_BOX.0 / 2.0))
            .w(px(1.))
            .bg(line)
            .into_any_element()
    })
}
