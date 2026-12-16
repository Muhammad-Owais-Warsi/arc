use gpui_kit::component::ThemeMode;
use gpui_kit::{App, WindowAppearance};

use crate::settings::AppSettings;
use crate::theme::{apply_theme, get_theme_config};

const SYSTEM: &str = "system";

pub struct Family {
    pub name: &'static str,
    dark: &'static str,
    light: &'static str,
}

pub const FAMILIES: [Family; 3] = [
    Family {
        name: "One",
        dark: "One Dark",
        light: "One Light",
    },
    Family {
        name: "Ayu",
        dark: "Ayu Dark",
        light: "Ayu Light",
    },
    Family {
        name: "Gruvbox",
        dark: "Gruvbox Dark",
        light: "Gruvbox Light",
    },
];

impl Family {
    pub fn current(cx: &App) -> Option<&'static Self> {
        let theme = &AppSettings::global(cx).theme.name;
        FAMILIES
            .iter()
            .find(|family| theme.split(' ').next() == Some(family.name))
    }

    pub fn theme(&self, mode: ThemeMode) -> &'static str {
        if mode.is_dark() { self.dark } else { self.light }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Appearance {
    Light,
    Dark,
    System,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub fn current(cx: &App) -> Self {
        let theme = &AppSettings::global(cx).theme;
        let is_dark = || {
            get_theme_config(cx, &theme.name.clone().into())
                .is_none_or(|config| config.mode.is_dark())
        };
        if theme.mode == SYSTEM {
            Self::System
        } else if is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }

    pub fn mode(self, cx: &App) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
            Self::System => match cx.window_appearance() {
                WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
                WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
            },
        }
    }
}

pub fn choose(family: &Family, appearance: Appearance, cx: &mut App) {
    wear(family.theme(appearance.mode(cx)), appearance, cx);
}

pub fn reapply(cx: &mut App) {
    let appearance = Appearance::current(cx);
    let theme = AppSettings::global(cx).theme.name.clone();
    let fits = get_theme_config(cx, &theme.clone().into())
        .is_some_and(|config| config.mode == appearance.mode(cx));
    match Family::current(cx) {
        Some(family) if !fits => choose(family, appearance, cx),
        _ => wear(&theme, appearance, cx),
    }
}

pub fn follow_system(cx: &mut App) {
    if Appearance::current(cx) == Appearance::System {
        reapply(cx);
    }
}

fn wear(theme: &str, appearance: Appearance, cx: &mut App) {
    apply_theme(theme, cx);
    if appearance == Appearance::System {
        AppSettings::global_mut(cx).theme.mode = SYSTEM.into();
        AppSettings::save(cx);
    }
}
