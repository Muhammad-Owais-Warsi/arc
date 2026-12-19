pub struct Keys {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
    pub key: String,
}

pub fn shortcut_text(chord: &[Keys], is_mac: bool) -> String {
    chord
        .iter()
        .map(|keys| keys_text(keys, is_mac))
        .collect::<Vec<_>>()
        .join(" ")
}

fn keys_text(keys: &Keys, is_mac: bool) -> String {
    let held = if is_mac {
        [
            (keys.control, "⌃"),
            (keys.alt, "⌥"),
            (keys.shift, "⇧"),
            (keys.platform, "⌘"),
        ]
    } else {
        [
            (keys.control, "Ctrl"),
            (keys.alt, "Alt"),
            (keys.shift, "Shift"),
            (keys.platform, "Win"),
        ]
    };
    let mut parts: Vec<String> = held
        .into_iter()
        .filter(|(is_held, _)| *is_held)
        .map(|(_, name)| name.to_string())
        .collect();
    parts.push(key_name(&keys.key));
    parts.join(if is_mac { "" } else { "-" })
}

fn key_name(key: &str) -> String {
    let mut letters = key.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
