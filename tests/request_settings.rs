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
use std::thread;
use std::time::{Duration, Instant};

use fs::request::{RequestFileContent, RequestSettings};
use http::client::HttpClient;
use http::request::HttpRequest;

fn serve(reply: impl Fn(&str) -> (String, Option<Duration>) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let target = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
            }
            let (answer, delay) = reply(&target);
            if let Some(delay) = delay {
                thread::sleep(delay);
            }
            let mut stream = reader.into_inner();
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    url
}

fn answer(status: &str, extra: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn redirecting() -> String {
    serve(|target| match target {
        "/final" => (answer("200 OK", "", "landed"), None),
        _ => (answer("302 Found", "Location: /final\r\n", ""), None),
    })
}

fn send(url: &str, settings: RequestSettings) -> anyhow::Result<http::response::Response> {
    let content = RequestFileContent {
        url: url.into(),
        method: "GET".into(),
        settings,
        ..Default::default()
    };
    let request = HttpRequest::from_file_content(&content);
    HttpClient::runtime()
        .block_on(async { HttpClient::for_settings(&request.settings).execute_async(&request).await })
}

#[test]
fn redirects_are_followed_by_default() {
    let response = send(&redirecting(), RequestSettings::default()).unwrap();
    assert_eq!(response.status_code, 200);
    assert_eq!(response.body.body, "landed");
}

#[test]
fn redirects_can_be_left_unfollowed() {
    let settings = RequestSettings {
        follow_redirects: false,
        ..RequestSettings::default()
    };
    let response = send(&redirecting(), settings).unwrap();
    assert_eq!(response.status_code, 302);
}

#[test]
fn a_timeout_stops_waiting_for_a_slow_server() {
    let url = serve(|_| (answer("200 OK", "", "late"), Some(Duration::from_secs(3))));
    let settings = RequestSettings {
        timeout_ms: 300,
        ..RequestSettings::default()
    };
    let started = Instant::now();
    let Err(failed) = send(&url, settings) else {
        panic!("a slow server should time out");
    };
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(format!("{failed:?}").to_lowercase().contains("time"));
}

#[test]
fn default_settings_are_left_out_of_the_file() {
    let saved = serde_json::to_value(RequestFileContent::default()).unwrap();
    assert!(saved.get("settings").is_none());
    let changed = RequestFileContent {
        settings: RequestSettings {
            timeout_ms: 5000,
            follow_redirects: false,
            verify_ssl: false,
            ..RequestSettings::default()
        },
        ..Default::default()
    };
    let saved = serde_json::to_value(&changed).unwrap();
    assert_eq!(saved["settings"]["timeout_ms"], 5000);
    assert_eq!(saved["settings"]["http_version"], "auto");
    let read: RequestFileContent = serde_json::from_value(saved).unwrap();
    assert_eq!(read.settings, changed.settings);
}

#[test]
fn missing_settings_read_as_the_defaults() {
    let read: RequestFileContent = serde_json::from_value(serde_json::json!({
        "name": "old", "url": "", "method": "GET", "params": [], "headers": [],
        "body": {"body_type": "JSON", "body": ""},
        "settings": {"timeout_ms": 1500}
    }))
    .unwrap();
    assert_eq!(read.settings.timeout_ms, 1500);
    assert!(read.settings.follow_redirects);
    assert!(read.settings.verify_ssl);
}

#[test]
fn the_redirect_limit_is_kept() {
    let url = serve(|target| {
        let step: u32 = target.trim_start_matches('/').parse().unwrap_or(0);
        (answer("302 Found", &format!("Location: /{}\r\n", step + 1), ""), None)
    });
    let settings = RequestSettings {
        max_redirects: 2,
        ..RequestSettings::default()
    };
    let Err(failed) = send(&url, settings) else {
        panic!("an endless redirect should stop");
    };
    assert!(format!("{failed:?}").to_lowercase().contains("redirect"));
}

#[test]
fn only_http_1_can_be_asked_for() {
    let settings = RequestSettings {
        http_version: fs::request::HttpVersion::Http1,
        ..RequestSettings::default()
    };
    let response = send(&redirecting(), settings).unwrap();
    assert_eq!(response.status_code, 200);
}
