use super::wire::ConfigOption;

const SWITCHED_ON: &[&str] = &["on", "true", "yes", "enabled"];
const UNATTENDED_SWITCH: &str = "allowall";
const UNATTENDED_VALUES: &[&str] = &[
    "bypass",
    "autopilot",
    "yolo",
    "fullaccess",
    "allowall",
    "autoapprove",
    "dontask",
];

pub fn skips_approval(option: &ConfigOption) -> bool {
    let current = plain(&option.current);
    let is_switch = plain(&option.id).contains(UNATTENDED_SWITCH);
    (is_switch && SWITCHED_ON.contains(&current.as_str()))
        || UNATTENDED_VALUES.iter().any(|value| current.contains(value))
}

pub fn unattended(config: &[ConfigOption]) -> Option<&ConfigOption> {
    config.iter().find(|option| skips_approval(option))
}

fn plain(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_lowercase()
}
