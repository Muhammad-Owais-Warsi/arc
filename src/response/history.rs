use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{Local, TimeZone};

use crate::fs::history::{Cookie, Saved, Sizes, Summary};
use crate::git::diff;
use crate::http::response::ResponseCookie;
use crate::http::{RequestStats, Response, ResponseBody, ResponseHeaders};

use super::json_pretty::pretty;

pub const KEEP_CHOICES: [usize; 6] = [0, 5, 10, 20, 50, 100];

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

pub fn saved_of(response: &Response, environment: String, sent_at: i64) -> Saved {
    Saved {
        summary: Summary {
            id: 0,
            sent_at,
            environment,
            status_code: response.status_code,
            status_text: response.status_text.clone(),
            duration_us: response.duration.as_micros() as u64,
            size: response.response_size,
            cut: false,
        },
        content_type: response.body.content_type.clone(),
        headers: response.headers.headers.clone(),
        body: response.body.body.clone(),
        raw_base64: response.body.raw.as_ref().map(|raw| STANDARD.encode(raw.as_slice())),
        cookies: response.cookies.iter().map(cookie_of).collect(),
        sent: Sizes {
            headers: response.request.header_size,
            body: response.request.body_size,
            total: response.request.size,
        },
        received: Sizes {
            headers: response.headers.response_size,
            body: response.body.response_size,
            total: response.response_size,
        },
    }
}

pub fn response_of(saved: Saved) -> Response {
    Response {
        status_code: saved.summary.status_code,
        status_text: saved.summary.status_text,
        headers: ResponseHeaders {
            headers: saved.headers,
            response_size: saved.received.headers,
        },
        body: ResponseBody {
            body: saved.body,
            response_size: saved.received.body,
            content_type: saved.content_type,
            raw: saved
                .raw_base64
                .and_then(|raw| STANDARD.decode(raw).ok())
                .map(std::sync::Arc::new),
        },
        cookies: saved.cookies.into_iter().map(response_cookie_of).collect(),
        request: RequestStats {
            header_size: saved.sent.headers,
            body_size: saved.sent.body,
            size: saved.sent.total,
        },
        response_size: saved.received.total,
        duration: Duration::from_micros(saved.summary.duration_us),
    }
}

fn cookie_of(cookie: &ResponseCookie) -> Cookie {
    Cookie {
        name: cookie.name.clone(),
        value: cookie.value.clone(),
        domain: cookie.domain.clone(),
        path: cookie.path.clone(),
        expires: cookie.expires.and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map(|since| since.as_secs() as i64),
        secure: cookie.secure,
        http_only: cookie.http_only,
    }
}

fn response_cookie_of(cookie: Cookie) -> ResponseCookie {
    ResponseCookie {
        name: cookie.name,
        value: cookie.value,
        domain: cookie.domain,
        path: cookie.path,
        expires: cookie.expires.map(|secs| UNIX_EPOCH + Duration::from_secs(secs.max(0) as u64)),
        secure: cookie.secure,
        http_only: cookie.http_only,
    }
}

pub fn when(sent_at: i64) -> String {
    let Some(at) = Local.timestamp_millis_opt(sent_at).single() else {
        return String::new();
    };
    let today = Local::now().date_naive();
    match at.date_naive() {
        day if day == today => at.format("%H:%M").to_string(),
        day if Some(day) == today.pred_opt() => at.format("Yesterday %H:%M").to_string(),
        _ => at.format("%b %-d, %H:%M").to_string(),
    }
}

pub fn status_label(summary: &Summary) -> String {
    format!("{} {}", summary.status_code, summary.status_text).trim_end().to_string()
}

pub fn patch(before: &Response, after: &Response) -> String {
    let parts = [
        ("Status", status_text(before), status_text(after)),
        ("Headers", headers_text(before), headers_text(after)),
        (body_name(after), body_text(before), body_text(after)),
    ];
    parts
        .into_iter()
        .map(|(name, old, new)| file_patch(name, &old, &new))
        .collect()
}

fn file_patch(name: &str, old: &str, new: &str) -> String {
    let header = format!("diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n");
    let hunks = diff::between(old, new)
        .or_else(|| diff::between(&too_long(old), &too_long(new)))
        .unwrap_or_default();
    format!("{header}{}", diff::counted(&hunks))
}

fn too_long(text: &str) -> String {
    format!(
        "Too long to compare line by line\n{} lines, {} bytes\n",
        text.lines().count(),
        text.len()
    )
}

fn status_text(response: &Response) -> String {
    format!("{} {}\n", response.status_code, response.status_text)
}

fn headers_text(response: &Response) -> String {
    let mut headers = response.headers.headers.clone();
    headers.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    headers.iter().map(|(name, value)| format!("{name}: {value}\n")).collect()
}

fn body_name(response: &Response) -> &'static str {
    match crate::http::response::highlighter_for(&response.body.content_type) {
        "json" => "Body.json",
        _ => "Body",
    }
}

fn body_text(response: &Response) -> String {
    let body = &response.body.body;
    pretty(body).unwrap_or_else(|| body.clone())
}
