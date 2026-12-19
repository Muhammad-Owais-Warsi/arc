use std::time::SystemTime;

const EXPIRY_FORMAT: &str = "%-d %b %Y, %H:%M";

pub fn expiry(expires: Option<SystemTime>) -> String {
    match expires {
        Some(at) => chrono::DateTime::<chrono::Local>::from(at)
            .format(EXPIRY_FORMAT)
            .to_string(),
        None => "Session".into(),
    }
}

pub fn flags(secure: bool, http_only: bool) -> String {
    [(secure, "Secure"), (http_only, "HttpOnly")]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect::<Vec<_>>()
        .join(" · ")
}
