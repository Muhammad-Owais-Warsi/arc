#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{AUTHORIZATION, Credentials, Parts, Placement, Scheme};
}

#[path = "."]
mod env {
    #[path = "../src/env/environment.rs"]
    pub mod environment;
    pub use environment::Environment;
}

#[path = "."]
mod fs {
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/scope.rs"]
    pub mod scope;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/format.rs"]
    pub mod format;
    #[path = "../src/fs/env.rs"]
    pub mod env;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/request.rs"]
    pub mod request;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
}

#[path = "."]
mod http {
    #[path = "../src/http/client.rs"]
    pub mod client;
    #[path = "../src/http/cookies.rs"]
    pub mod cookies;
    #[path = "../src/http/request.rs"]
    pub mod request;
    #[path = "../src/http/response.rs"]
    pub mod response;
    #[path = "../src/http/sse.rs"]
    pub mod sse;
}


use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use fs::request::{RequestFileContent, RequestSettings};
use http::client::HttpClient;
use http::cookies::{CookieJar, jar_file};
use http::request::HttpRequest;

fn site() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            let mut sent = String::from("none");
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("cookie")
                {
                    sent = value.trim().to_string();
                }
            }
            let reply = match path.as_str() {
                "/login" => "HTTP/1.1 302 Found\r\nLocation: /home\r\nSet-Cookie: session=abc; Path=/; HttpOnly\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
                "/home" => "HTTP/1.1 200 OK\r\nSet-Cookie: theme=dark; Max-Age=3600; Path=/\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string(),
                _ => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sent}", sent.len()),
            };
            let _ = reader.into_inner().write_all(reply.as_bytes());
        }
    });
    url
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("arc-cookies-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("jar.json")
}

fn request(url: &str, jar: &Arc<CookieJar>, settings: RequestSettings) -> HttpRequest {
    let mut request = HttpRequest::from_file_content(&RequestFileContent {
        url: url.into(),
        method: "GET".into(),
        settings,
        ..Default::default()
    });
    request.cookies = Some(jar.clone());
    request
}

fn send(request: &HttpRequest) -> String {
    HttpClient::runtime()
        .block_on(HttpClient::for_request(request).execute_async(request))
        .unwrap()
        .body
        .body
}

fn names(jar: &CookieJar) -> Vec<String> {
    jar.list().into_iter().map(|cookie| cookie.name).collect()
}

#[test]
fn a_login_redirect_keeps_both_cookies_and_later_requests_send_them() {
    let url = site();
    let jar = CookieJar::open(scratch("login"));
    send(&request(&format!("{url}/login"), &jar, RequestSettings::default()));
    assert_eq!(names(&jar), vec!["session", "theme"]);
    let echoed = send(&request(&format!("{url}/echo"), &jar, RequestSettings::default()));
    assert!(echoed.contains("session=abc") && echoed.contains("theme=dark"), "{echoed}");
}

#[test]
fn session_cookies_survive_reopening_the_jar() {
    let url = site();
    let file = scratch("reopen");
    let jar = CookieJar::open(file.clone());
    send(&request(&format!("{url}/login"), &jar, RequestSettings::default()));
    let reopened = CookieJar::open(file);
    assert_eq!(names(&reopened), vec!["session", "theme"]);
    assert!(reopened.list().iter().any(|cookie| cookie.name == "session" && cookie.expires.is_none()));
}

#[test]
fn switching_off_send_and_save_is_respected() {
    let url = site();
    let jar = CookieJar::open(scratch("switches"));
    let quiet = RequestSettings {
        save_cookies: false,
        ..Default::default()
    };
    send(&request(&format!("{url}/login"), &jar, quiet));
    assert!(names(&jar).is_empty());
    send(&request(&format!("{url}/login"), &jar, RequestSettings::default()));
    let silent = RequestSettings {
        send_cookies: false,
        ..Default::default()
    };
    assert_eq!(send(&request(&format!("{url}/echo"), &jar, silent)), "none");
}

#[test]
fn a_typed_cookie_header_replaces_the_jar() {
    let url = site();
    let jar = CookieJar::open(scratch("typed"));
    send(&request(&format!("{url}/login"), &jar, RequestSettings::default()));
    let mut typed = request(&format!("{url}/echo"), &jar, RequestSettings::default());
    typed.headers.push(("Cookie".into(), "mine=1".into()));
    assert_eq!(send(&typed), "mine=1");
}

#[test]
fn deleting_and_clearing_empty_the_jar() {
    let url = site();
    let jar = CookieJar::open(scratch("delete"));
    send(&request(&format!("{url}/login"), &jar, RequestSettings::default()));
    let session = jar.list().into_iter().find(|cookie| cookie.name == "session").unwrap();
    assert!(jar.remove(&session.domain, &session.path, &session.name));
    assert_eq!(names(&jar), vec!["theme"]);
    jar.clear();
    assert!(jar.list().is_empty());
}

#[test]
fn each_workspace_gets_its_own_jar() {
    let config = Path::new("config");
    let one = jar_file(config, Path::new("C:/work/Demo"));
    let other = jar_file(config, Path::new("D:/elsewhere/Demo"));
    assert_ne!(one, other);
    assert_eq!(one, jar_file(config, Path::new("C:/work/Demo")));
    assert!(one.starts_with("config/cookies"));
}

#[test]
fn a_cookie_added_by_hand_is_sent_to_its_site() {
    let url = site();
    let jar = CookieJar::open(scratch("by-hand"));
    let host = url.trim_start_matches("http://");
    jar.add(&format!("http://{host}"), "token=xyz; Path=/").unwrap();
    assert_eq!(names(&jar), vec!["token"]);
    let echoed = send(&request(&format!("{url}/echo"), &jar, RequestSettings::default()));
    assert!(echoed.contains("token=xyz"), "{echoed}");
}

#[test]
fn a_bare_site_name_is_enough_and_bad_input_is_explained() {
    let jar = CookieJar::open(scratch("bare-site"));
    jar.add("example.test", "lang=en; Path=/docs; Secure").unwrap();
    let kept = &jar.list()[0];
    assert_eq!((kept.domain.as_str(), kept.path.as_str(), kept.secure), ("example.test", "/docs", true));
    assert!(jar.add("", "a=b").is_err());
    assert!(jar.add("example.test", "no equals sign").is_err());
    assert!(jar.add("example.test", "=value").is_err());
}
