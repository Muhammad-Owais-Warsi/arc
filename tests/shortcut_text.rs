#[path = "../src/ui/shortcut.rs"]
mod shortcut;

use shortcut::{Keys, shortcut_text};

fn keys(control: bool, alt: bool, shift: bool, key: &str) -> Keys {
    Keys {
        control,
        alt,
        shift,
        platform: false,
        key: key.into(),
    }
}

#[test]
fn shortcuts_read_like_zed_on_windows_and_linux() {
    assert_eq!(shortcut_text(&[keys(true, false, false, ",")], false), "Ctrl-,");
    assert_eq!(shortcut_text(&[keys(true, true, false, "n")], false), "Ctrl-Alt-N");
    assert_eq!(shortcut_text(&[keys(false, false, false, "f2")], false), "F2");
    assert_eq!(shortcut_text(&[keys(true, false, false, "backspace")], false), "Ctrl-Backspace");
}

#[test]
fn chords_are_spaced_apart() {
    let chord = [keys(true, false, false, "k"), keys(true, false, false, "t")];
    assert_eq!(shortcut_text(&chord, false), "Ctrl-K Ctrl-T");
}

#[test]
fn mac_uses_symbols_without_hyphens() {
    let save = Keys {
        control: false,
        alt: false,
        shift: true,
        platform: true,
        key: "s".into(),
    };
    assert_eq!(shortcut_text(&[save], true), "⇧⌘S");
}
