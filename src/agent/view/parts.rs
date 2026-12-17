use crate::ui::metrics::button;
use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::InputToken;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, v_flex};
use gpui_kit::*;

use crate::agent::attachment::{Attachment, Source};
use crate::agent::progress::Stage;
use crate::ui::IconName;

const CODE_TEXT_SCALE: f32 = 0.75;
const PREVIEW_WIDTH: Rems = rems(22.);
const PREVIEW_HEIGHT: Rems = rems(16.);
const DOT_STEPS: [usize; 6] = [0, 1, 2, 5, 4, 3];
const LIT_DOTS: usize = 3;

pub fn muted_icon(icon: IconName, cx: &App) -> Icon {
    Icon::new(icon)
        .small()
        .text_color(cx.theme().muted_foreground)
}

pub fn code_text_size(cx: &App) -> Pixels {
    cx.theme().mono_font_size * CODE_TEXT_SCALE
}

pub fn hint(text: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(text.into()).px_2().py_1()
}

pub fn attachment_icon(attachment: &Attachment) -> IconName {
    match attachment.source {
        Source::Request(_) | Source::File(_) => IconName::File,
        Source::Collection(_) | Source::Folder(_) => IconName::Folder,
        Source::Picture(_) => IconName::Image,
    }
}

pub fn plain_chip(chip: InputToken, cx: &App) -> InputToken {
    chip.border_0().rounded_sm().bg(cx.theme().secondary)
}

pub fn attachment_chip(
    id: impl Into<ElementId>,
    chip: InputToken,
    attachment: Attachment,
    cx: &App,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .max_w_full()
        .child(plain_chip(chip, cx).icon(attachment_icon(&attachment)))
        .tooltip(move |window, cx| attachment_hint(&attachment).build(window, cx))
}

fn attachment_hint(attachment: &Attachment) -> Tooltip {
    match attachment.picture().cloned() {
        Some(picture) => Tooltip::element(move |_, _| {
            img(picture.clone())
                .object_fit(ObjectFit::ScaleDown)
                .max_w(PREVIEW_WIDTH)
                .max_h(PREVIEW_HEIGHT)
        })
        .p_1(),
        None => hint(attachment.location.clone()).max_w(PREVIEW_WIDTH),
    }
}

pub fn tinted(icon: IconName, color: Hsla) -> Icon {
    Icon::new(icon).text_color(color)
}

fn menu_is_open(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains("PopupMenu"))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    tooltip: impl Into<SharedString>,
    cx: &App,
) -> Button {
    icon_button_with(id, icon, tooltip, |hint| hint, cx)
}

pub fn icon_button_with(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    tooltip: impl Into<SharedString>,
    detail: impl Fn(Tooltip) -> Tooltip + 'static,
    cx: &App,
) -> Button {
    let tooltip = tooltip.into();
    let mut icon_button = Button::new(id)
        .ghost_on_panel(cx)
        .small()
        .size(button::size())
        .icon(icon)
        .accessibility_label(tooltip.clone());
    icon_button
        .interactivity()
        .tooltip(move |window, cx| {
            if menu_is_open(window) {
                cx.new(|_| EmptyView).into()
            } else {
                detail(hint(tooltip.clone())).build(window, cx)
            }
        });
    icon_button
}

pub fn install_progress(id: impl Into<ElementId>, stage: Stage, cx: &App) -> Div {
    let bar = Progress::new(id)
        .xsmall()
        .accessibility_label("Install progress");
    let bar = match stage.percent() {
        Some(percent) => bar.value(percent),
        None => bar.loading(true),
    };
    v_flex().w_full().gap_1p5().child(bar).child(
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(stage.text()),
    )
}

pub fn working_dots(frame: usize, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    let dot = move |position: usize| {
        let step = DOT_STEPS.iter().position(|place| *place == position);
        let age = step.map_or(0, |step| (frame + DOT_STEPS.len() - step) % DOT_STEPS.len());
        div()
            .size(rems(0.15))
            .rounded_full()
            .bg(color)
            .opacity(if age < LIT_DOTS { 1. } else { 0. })
    };
    let column = |first: usize| {
        v_flex()
            .gap(rems(0.1))
            .children((first..first + 3).map(dot))
    };
    div()
        .flex()
        .flex_none()
        .justify_center()
        .gap(rems(0.1))
        .w(rems(0.875))
        .child(column(0))
        .child(column(3))
}

pub fn indented(cx: &App) -> Div {
    v_flex()
        .ml_2()
        .pl_4()
        .border_l_1()
        .border_color(cx.theme().border)
}
