use gpui_kit::component::button::Button;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::updater::{Stage, Updater};
use crate::actions::arc::{CheckForUpdates, RestartToUpdate, ShowWhatsNew};
use crate::ui::metrics::button;
use crate::ui::{GhostButton, IconName, Spinner};

struct Notice {
    icon: AnyElement,
    label: &'static str,
    hint: Option<String>,
    action: Option<Box<dyn Action>>,
    can_dismiss: bool,
}

pub fn update_button(cx: &mut App) -> Option<AnyElement> {
    let updater = Updater::global(cx);
    let notice = notice(updater.read(cx), cx)?;
    let content = h_flex()
        .h_full()
        .px(button::spacing())
        .gap_1()
        .child(notice.icon)
        .child(notice.label);
    let mut main = Button::new("update")
        .ghost_on_bar(cx)
        .xsmall()
        .h_full()
        .p_0()
        .rounded_none()
        .child(content)
        .when_some(notice.action, |button, action| {
            button.on_click(move |_, window, cx| {
                window.dispatch_action(action.boxed_clone(), cx);
            })
        });
    if notice.hint.is_some() {
        main.interactivity().tooltip(|window, cx| {
            Tooltip::element(|_, cx| div().children(current_hint(cx))).build(window, cx)
        });
    }
    let dismiss = Button::new("update-dismiss")
        .ghost_on_bar(cx)
        .xsmall()
        .h_full()
        .px(button::spacing())
        .rounded_none()
        .icon(Icon::new(IconName::X).xsmall())
        .accessibility_label("Dismiss")
        .on_click(move |_, _, cx| updater.update(cx, |updater, cx| updater.dismiss(cx)));
    let line = cx.theme().border;
    let pill = h_flex()
        .occlude()
        .h(button::size())
        .rounded_sm()
        .border_1()
        .border_color(line)
        .overflow_hidden()
        .child(main)
        .when(notice.can_dismiss, |pill| {
            pill.child(div().h_full().w_px().bg(line)).child(dismiss)
        });
    Some(pill.into_any_element())
}

fn current_hint(cx: &mut App) -> Option<String> {
    let updater = Updater::global(cx);
    notice(updater.read(cx), cx)?.hint
}

fn notice(updater: &Updater, cx: &App) -> Option<Notice> {
    if updater.is_quiet() {
        return None;
    }
    let spinner = || Spinner::new().xsmall().into_any_element();
    let download = || Icon::new(IconName::Download).xsmall().into_any_element();
    let notice = match updater.stage() {
        Stage::Resting => return None,
        Stage::Checking => Notice {
            icon: spinner(),
            label: "Checking for Arc Updates…",
            hint: None,
            action: None,
            can_dismiss: false,
        },
        Stage::UpToDate => Notice {
            icon: Icon::new(IconName::Check).xsmall().into_any_element(),
            label: "Up to Date",
            hint: None,
            action: None,
            can_dismiss: false,
        },
        Stage::Available(update) => Notice {
            icon: download(),
            label: "Update Available",
            hint: Some(format!("Update to Version: {}", update.version)),
            action: Some(Box::new(ShowWhatsNew)),
            can_dismiss: true,
        },
        Stage::Downloading(update, percent) => Notice {
            icon: ProgressCircle::new("update-progress")
                .small()
                .color(cx.theme().foreground)
                .value(*percent)
                .accessibility_label("Download progress")
                .into_any_element(),
            label: "Downloading Arc Update…",
            hint: Some(format!(
                "Update to Version: {} ({percent:.0}% downloaded)",
                update.version
            )),
            action: Some(Box::new(ShowWhatsNew)),
            can_dismiss: false,
        },
        Stage::Restarting(update) => Notice {
            icon: spinner(),
            label: "Opening the New Version…",
            hint: Some(format!("Update to Version: {}", update.version)),
            action: None,
            can_dismiss: false,
        },
        Stage::Installing(update) => Notice {
            icon: spinner(),
            label: "Installing Arc Update…",
            hint: Some(format!("Update to Version: {}", update.version)),
            action: None,
            can_dismiss: false,
        },
        Stage::Ready(update) => Notice {
            icon: download(),
            label: "Restart to Update",
            hint: Some(format!("Update to Version: {}", update.version)),
            action: Some(Box::new(RestartToUpdate)),
            can_dismiss: true,
        },
        Stage::Failed(reason) => Notice {
            icon: Icon::new(IconName::CircleAlert)
                .xsmall()
                .text_color(cx.theme().danger)
                .into_any_element(),
            label: "Failed to Update",
            hint: Some(format!("{}. Click to try again.", reason.trim_end_matches('.'))),
            action: Some(Box::new(CheckForUpdates)),
            can_dismiss: true,
        },
    };
    Some(notice)
}
