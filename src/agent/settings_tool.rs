use gpui_kit::component::Theme;
use gpui_kit::*;
use serde_json::json;

use super::bridge::Reply;
use super::tools::ChangeSettings;
use crate::settings::AppSettings;
use crate::theme::{apply_theme, get_themes};

const FONT_SIZES: std::ops::RangeInclusive<f32> = 8.0..=72.0;

pub(super) fn change_settings(change: ChangeSettings, window: &mut Window, cx: &mut App) -> Reply {
    let themes: Vec<String> = get_themes(cx)
        .into_iter()
        .map(|(name, _)| name.to_string())
        .collect();
    check(&change, &themes, window)?;

    if let Some(theme) = change.theme.as_deref() {
        apply_theme(theme, cx);
    }
    let settings = AppSettings::global_mut(cx);
    if let Some(family) = change.interface_font.clone() {
        settings.font.family = family;
    }
    if let Some(family) = change.code_font.clone() {
        settings.font.buffer_family = family;
    }
    if let Some(size) = change.interface_font_size {
        settings.font.size = size;
    }
    if let Some(size) = change.code_font_size {
        settings.font.buffer_size = size;
    }
    if let Some(save) = change.save_on_close {
        settings.playground.request_playground.save_on_close = save;
    }
    let font = settings.font.clone();
    Theme::update(cx, |theme| {
        theme.font_family = font.family.clone().into();
        theme.mono_font_family = font.buffer_family.clone().into();
        theme.font_size = px(font.size);
        theme.mono_font_size = px(font.buffer_size);
    });
    if change != ChangeSettings::default() {
        AppSettings::save(cx);
        cx.refresh_windows();
    }

    let settings = AppSettings::global(cx);
    Ok(json!({
        "theme": settings.theme.name,
        "interface_font": settings.font.family,
        "interface_font_size": settings.font.size,
        "code_font": settings.font.buffer_family,
        "code_font_size": settings.font.buffer_size,
        "save_on_close": settings.playground.request_playground.save_on_close,
        "themes": themes,
        "not_changeable_by_agents": ["auto_update", "agent_servers"],
    })
    .to_string())
}

fn check(change: &ChangeSettings, themes: &[String], window: &Window) -> Result<(), String> {
    if let Some(theme) = change.theme.as_deref()
        && !themes.iter().any(|known| known == theme)
    {
        return Err(format!("There is no theme called {theme}. Pass nothing to list the themes"));
    }
    for size in [change.interface_font_size, change.code_font_size].into_iter().flatten() {
        if !FONT_SIZES.contains(&size) {
            return Err(format!("Font sizes go from 8 to 72, not {size}"));
        }
    }
    let installed = window.text_system().all_font_names();
    for family in [&change.interface_font, &change.code_font].into_iter().flatten() {
        if !installed.iter().any(|name| name == family) {
            return Err(format!("The font {family} is not installed"));
        }
    }
    Ok(())
}
