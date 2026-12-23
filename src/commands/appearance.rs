use gpui_kit::*;

use super::font_size::step;
use crate::actions::arc::{
    DecreaseBufferFontSize, DecreaseUiFontSize, IncreaseBufferFontSize, IncreaseUiFontSize,
    Minimize, ResetBufferFontSize, ResetUiFontSize, ToggleFullScreen, Zoom,
};
use crate::actions::theme::ToggleMode;
use crate::settings::AppSettings;
use crate::settings::model::FontSettings;
use crate::theme_choice::{Appearance, Family};

pub fn bind<E: InteractiveElement>(root: E) -> E {
    root.on_action(|_: &IncreaseUiFontSize, _, cx| resize(cx, |font| font.size = step(font.size, 1.)))
        .on_action(|_: &DecreaseUiFontSize, _, cx| resize(cx, |font| font.size = step(font.size, -1.)))
        .on_action(|_: &ResetUiFontSize, _, cx| {
            resize(cx, |font| font.size = FontSettings::default().size)
        })
        .on_action(|_: &IncreaseBufferFontSize, _, cx| {
            resize(cx, |font| font.buffer_size = step(font.buffer_size, 1.))
        })
        .on_action(|_: &DecreaseBufferFontSize, _, cx| {
            resize(cx, |font| font.buffer_size = step(font.buffer_size, -1.))
        })
        .on_action(|_: &ResetBufferFontSize, _, cx| {
            resize(cx, |font| font.buffer_size = FontSettings::default().buffer_size)
        })
        .on_action(|_: &ToggleMode, _, cx| toggle_mode(cx))
        .on_action(|_: &Minimize, window, _| window.minimize_window())
        .on_action(|_: &Zoom, window, _| window.zoom_window())
        .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
}

pub fn wear_fonts(cx: &mut App) {
    let font = AppSettings::global(cx).font.clone();
    crate::ui::zed_theme::update(cx, |theme| {
        theme.font_family = font.family.clone().into();
        theme.mono_font_family = font.buffer_family.clone().into();
        theme.font_size = px(font.size);
        theme.mono_font_size = px(font.buffer_size);
    });
}

fn resize(cx: &mut App, change: impl FnOnce(&mut FontSettings)) {
    change(&mut AppSettings::global_mut(cx).font);
    AppSettings::save(cx);
    wear_fonts(cx);
    cx.refresh_windows();
}

fn toggle_mode(cx: &mut App) {
    let Some(family) = Family::current(cx) else {
        return;
    };
    let opposite = if Appearance::current(cx).mode(cx).is_dark() {
        Appearance::Light
    } else {
        Appearance::Dark
    };
    crate::theme_choice::choose(family, opposite, cx);
    cx.refresh_windows();
}
