use std::collections::HashMap;
use std::sync::OnceLock;

use gpui_kit::component::{ActiveTheme, try_parse_color};
use gpui_kit::*;
use serde_json::Value;

use crate::assets::Assets;

const THEME_FILES: &[&str] = &["themes/one.json", "themes/ayu.json", "themes/gruvbox.json"];

#[derive(Clone, Copy)]
pub struct GitColors {
    pub added: Hsla,
    pub deleted: Hsla,
    pub modified: Hsla,
}

#[derive(Clone, Copy, Default)]
struct Declared {
    added: Option<Hsla>,
    deleted: Option<Hsla>,
    modified: Option<Hsla>,
}

pub fn git_colors(cx: &App) -> GitColors {
    let theme = cx.theme();
    let declared = declared().get(theme.theme_name().as_ref()).copied().unwrap_or_default();
    GitColors {
        added: declared.added.unwrap_or(theme.success),
        deleted: declared.deleted.unwrap_or(theme.danger),
        modified: declared.modified.unwrap_or(theme.warning),
    }
}

fn declared() -> &'static HashMap<String, Declared> {
    static DECLARED: OnceLock<HashMap<String, Declared>> = OnceLock::new();
    DECLARED.get_or_init(|| THEME_FILES.iter().filter_map(|file| Assets::get(file)).flat_map(|file| themes_in(&file.data)).collect())
}

fn themes_in(data: &[u8]) -> Vec<(String, Declared)> {
    let Ok(file) = serde_json::from_slice::<Value>(data) else {
        return Vec::new();
    };
    let themes = file["themes"].as_array().cloned().unwrap_or_default();
    themes
        .iter()
        .filter_map(|theme| {
            let name = theme["name"].as_str()?.to_string();
            let colors = &theme["colors"];
            let color = |key: &str| colors[key].as_str().and_then(|hex| try_parse_color(hex).ok());
            Some((
                name,
                Declared {
                    added: color("version_control.added"),
                    deleted: color("version_control.deleted"),
                    modified: color("version_control.modified"),
                },
            ))
        })
        .collect()
}
