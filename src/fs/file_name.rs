const FORBIDDEN: &str = "<>:\"/\\|?*";
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const NUMBERED_DEVICES: [&str; 2] = ["COM", "LPT"];
const LONGEST: usize = 120;

pub fn clean(typed: &str) -> Result<String, String> {
    let name = typed.trim();
    if name.is_empty() {
        return Err("Enter a name".into());
    }
    if let Some(letter) = name
        .chars()
        .find(|letter| letter.is_control() || FORBIDDEN.contains(*letter))
    {
        return Err(format!("A name can't contain {}", letter.escape_debug()));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err("A name can't start or end with a dot".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("Keep the name under {LONGEST} characters"));
    }
    if is_reserved(name) {
        return Err(format!("\"{name}\" is reserved by Windows"));
    }
    Ok(name.to_string())
}

pub fn clean_request(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    clean(typed.strip_suffix(".json").unwrap_or(typed))
}

fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim().to_uppercase();
    let numbered = NUMBERED_DEVICES.iter().any(|device| {
        stem.strip_prefix(device)
            .is_some_and(|rest| rest.len() == 1 && rest.chars().all(|digit| digit.is_ascii_digit()))
    });
    numbered || RESERVED.contains(&stem.as_str())
}
