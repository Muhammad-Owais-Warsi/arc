pub mod agent_change;
pub mod dialog;
pub mod edit;
pub mod editor;
mod file;
pub mod file_screen;
pub mod recorder;
pub mod rows;
pub mod table;

pub use file::KeymapFile;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gpui_kit::{App, Global, KeyBinding, KeyBindingMetaIndex};

use crate::assets::Assets;
use crate::toast::root::ToastRoot;
use crate::toast::view::ToastVariant;

pub const DEFAULT_META: KeyBindingMetaIndex = KeyBindingMetaIndex(2);
pub const USER_META: KeyBindingMetaIndex = KeyBindingMetaIndex(0);
const WATCH_PAUSE: Duration = Duration::from_secs(1);

struct ComponentDefaults {
    bindings: Vec<KeyBinding>,
}

impl Global for ComponentDefaults {}

struct LastSeen(Option<SystemTime>);

impl Global for LastSeen {}

fn default_asset_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "keymaps/default-macos.json"
    } else if cfg!(target_os = "windows") {
        "keymaps/default-windows.json"
    } else {
        "keymaps/default-linux.json"
    }
}

fn initial_template_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "keymaps/initial-keymap-macos.json"
    } else if cfg!(target_os = "windows") {
        "keymaps/initial-keymap-windows.json"
    } else {
        "keymaps/initial-keymap-linux.json"
    }
}

pub fn user_keymap_path() -> PathBuf {
    crate::fs::folders::config_dir().join("keymap.json")
}

pub fn default_keymap_text() -> String {
    Assets::get(default_asset_name())
        .map(|raw| String::from_utf8_lossy(raw.data.as_ref()).into_owned())
        .unwrap_or_default()
}

pub fn read_user_keymap() -> String {
    ensure_user_keymap();
    read_keymap_file().unwrap_or_default()
}

fn read_keymap_file() -> std::io::Result<String> {
    let text = std::fs::read_to_string(user_keymap_path())?;
    Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

pub fn write_user_keymap(text: &str, cx: &mut App) -> std::io::Result<()> {
    crate::fs::atomic::write(&user_keymap_path(), text)?;
    reload_and_report(cx);
    Ok(())
}

pub fn ensure_user_keymap() {
    let path = user_keymap_path();
    if path.exists() {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Some(template) = Assets::get(initial_template_name()) {
        let _ = std::fs::write(&path, template.data.as_ref());
    }
}

pub fn reload_and_report(cx: &mut App) {
    let problems = reload_keymaps(cx);
    if problems.is_empty() {
        return;
    }
    ToastRoot::show_detail(
        cx,
        ToastVariant::Error,
        "keymap.json has a problem".into(),
        problems.join("\n").into(),
    );
}

pub fn watch(cx: &mut App) {
    cx.set_global(LastSeen(modified()));
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(WATCH_PAUSE).await;
            let now = modified();
            let changed = cx.update(|cx| {
                let changed = cx.global::<LastSeen>().0 != now;
                if changed {
                    cx.set_global(LastSeen(now));
                }
                changed
            });
            if changed {
                cx.update(reload_and_report);
            }
        }
    })
    .detach();
}

fn modified() -> Option<SystemTime> {
    std::fs::metadata(user_keymap_path()).and_then(|meta| meta.modified()).ok()
}

pub fn reload_keymaps(cx: &mut App) -> Vec<String> {
    if !cx.has_global::<ComponentDefaults>() {
        let snapshot: Vec<KeyBinding> = cx.key_bindings().borrow().bindings().cloned().collect();
        cx.set_global(ComponentDefaults { bindings: snapshot });
    }
    if cx.has_global::<LastSeen>() {
        cx.set_global(LastSeen(modified()));
    }
    let component = cx.global::<ComponentDefaults>().bindings.clone();
    cx.clear_key_bindings();
    cx.bind_keys(component);

    let mut problems = Vec::new();
    match KeymapFile::parse(&default_keymap_text()) {
        Ok(file) => {
            let (bindings, mut errors) = file.load(cx, DEFAULT_META);
            problems.append(&mut errors);
            cx.bind_keys(bindings);
        }
        Err(error) => problems.push(format!("{}: {error}", default_asset_name())),
    }
    match read_keymap_file() {
        Ok(text) => match KeymapFile::parse(&text) {
            Ok(file) => {
                let (bindings, mut errors) = file.load(cx, USER_META);
                problems.append(&mut errors);
                cx.bind_keys(bindings);
            }
            Err(error) => problems.push(error.to_string()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => problems.push(error.to_string()),
    }
    problems
}
