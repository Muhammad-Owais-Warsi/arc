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

pub fn set_cookie_line(cookie: &crate::http::cookies::StoredCookie) -> String {
    let mut line = format!("{}={}; Path={}", cookie.name, cookie.value, cookie.path);
    if let Some(at) = cookie.expires {
        let at = chrono::DateTime::<chrono::Utc>::from(at);
        line.push_str(&at.format("; Expires=%a, %d %b %Y %H:%M:%S GMT").to_string());
    }
    if cookie.secure {
        line.push_str("; Secure");
    }
    if cookie.http_only {
        line.push_str("; HttpOnly");
    }
    line
}
