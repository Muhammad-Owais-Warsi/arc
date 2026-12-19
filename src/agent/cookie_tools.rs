use serde_json::json;

use super::bridge::Reply;
use super::redact::HIDDEN;
use super::tools::{DeleteCookies, ListCookies};
use crate::http::cookies::CookieJar;

pub(super) fn list_cookies(list: ListCookies) -> Reply {
    let jar = jar()?;
    let cookies: Vec<_> = jar
        .list()
        .into_iter()
        .filter(|cookie| list.domain.as_ref().is_none_or(|domain| &cookie.domain == domain))
        .map(|cookie| {
            json!({
                "domain": cookie.domain,
                "path": cookie.path,
                "name": cookie.name,
                "value": HIDDEN,
                "expires": crate::cookies::expiry(cookie.expires),
                "flags": crate::cookies::flags(cookie.secure, cookie.http_only),
            })
        })
        .collect();
    Ok(json!({ "cookies": cookies }).to_string())
}

pub(super) fn delete_cookies(delete: DeleteCookies) -> Reply {
    let jar = jar()?;
    let deleted = match (&delete.domain, &delete.name, delete.all) {
        (None, None, true) => {
            let count = jar.list().len();
            jar.clear();
            count
        }
        (Some(domain), Some(name), false) => jar
            .list()
            .into_iter()
            .filter(|cookie| &cookie.domain == domain && &cookie.name == name)
            .filter(|cookie| jar.remove(&cookie.domain, &cookie.path, &cookie.name))
            .count(),
        (Some(domain), None, false) => jar.clear_domain(domain),
        (None, Some(_), _) => return Err("A cookie name needs its domain too".into()),
        _ => return Err("Pass a domain, a domain and a name, or all: true on its own".into()),
    };
    Ok(json!({ "deleted": deleted, "left": jar.list().len() }).to_string())
}

fn jar() -> Result<std::sync::Arc<CookieJar>, String> {
    crate::fs::workspace::cookie_jar().ok_or_else(|| "Open a workspace first: cookies are kept per workspace".into())
}
