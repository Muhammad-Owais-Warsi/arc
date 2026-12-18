use gpui_kit::component::{ActiveTheme, Icon, Sizable, v_flex};
use gpui_kit::*;

use super::updater::{Stage, Updater};
use crate::ui::{IconName, Spinner};

pub fn update_cover(cx: &mut App) -> Option<AnyElement> {
    let updater = Updater::global(cx);
    let version = match updater.read(cx).stage() {
        Stage::Installing(update) | Stage::Restarting(update) => update.version,
        _ => return None,
    };
    let theme = cx.theme();
    let card = v_flex()
        .items_center()
        .gap_3()
        .px_8()
        .py_6()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .shadow_lg()
        .child(Icon::new(IconName::Arc).large().text_color(theme.foreground))
        .child(div().text_sm().child(format!("Updating to Arc {version}")))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Arc will open again in a moment."),
        )
        .child(Spinner::new().small());
    Some(
        div()
            .id("update-cover")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.overlay)
            .child(card)
            .into_any_element(),
    )
}
