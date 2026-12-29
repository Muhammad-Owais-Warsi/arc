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

use fs::request::RequestFileContent;
use http::client::{HttpClient, StreamNews};
use http::request::HttpRequest;
use http::sse::{SseEvent, SseParser, is_stream, parse_all};

fn names(events: &[SseEvent]) -> Vec<(&str, &str)> {
    events.iter().map(|event| (event.event.as_str(), event.data.as_str())).collect()
}

#[test]
fn events_split_across_chunks_come_out_whole() {
    let mut parser = SseParser::default();
    let mut events = parser.feed(b"event: tick\nda", Duration::ZERO);
    assert!(events.is_empty());
    events.extend(parser.feed(b"ta: one\n\ndata: two\r\n\r\n", Duration::ZERO));
    assert_eq!(names(&events), vec![("tick", "one"), ("message", "two")]);
}

#[test]
fn data_lines_join_and_comments_are_skipped() {
    let events = parse_all(": keep-alive\ndata: first\ndata: second\nid: 7\n\n");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].data, "first\nsecond");
    assert_eq!(events[0].id.as_deref(), Some("7"));
}

#[test]
fn a_carriage_return_at_a_chunk_edge_is_one_line_end() {
    let mut parser = SseParser::default();
    let mut events = parser.feed(b"data: a\r", Duration::ZERO);
    events.extend(parser.feed(b"\n\r\n", Duration::ZERO));
    assert_eq!(names(&events), vec![("message", "a")]);
}

#[test]
fn a_letter_split_between_chunks_survives() {
    let text = "data: café\n\n".as_bytes();
    let split = text.iter().position(|byte| *byte == 0xc3).unwrap() + 1;
    let mut parser = SseParser::default();
    let mut events = parser.feed(&text[..split], Duration::ZERO);
    events.extend(parser.feed(&text[split..], Duration::ZERO));
    assert_eq!(events[0].data, "café");
}

#[test]
fn an_event_without_data_is_not_sent() {
    assert!(parse_all("event: empty\n\n").is_empty());
}

#[test]
fn only_event_streams_count() {
    assert!(is_stream("text/event-stream; charset=utf-8"));
    assert!(!is_stream("application/json"));
}

fn stream_server(events: usize, gap: Duration, end: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            let mut reader = BufReader::new(stream);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
            }
            let mut stream = reader.into_inner();
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
            );
            for number in 0..events {
                if stream
                    .write_all(format!("event: tick\ndata: {number}\n\n").as_bytes())
                    .is_err()
                {
                    return;
                }
                let _ = stream.flush();
                thread::sleep(gap);
            }
            if !end {
                thread::sleep(Duration::from_secs(30));
            }
        }
    });
    url
}

fn request(url: &str) -> HttpRequest {
    HttpRequest::from_file_content(&RequestFileContent {
        url: url.into(),
        method: "GET".into(),
        ..Default::default()
    })
}

fn heard_events(news: &mut tokio::sync::mpsc::UnboundedReceiver<StreamNews>) -> (bool, usize) {
    let (mut opened, mut events) = (false, 0);
    while let Ok(item) = news.try_recv() {
        match item {
            StreamNews::Opened { .. } => opened = true,
            StreamNews::Events(batch) => events += batch.len(),
        }
    }
    (opened, events)
}

#[test]
fn events_arrive_while_the_stream_is_open_and_the_body_keeps_them_all() {
    let url = stream_server(3, Duration::from_millis(50), true);
    let pending = HttpClient::global().send(&request(&url), None);
    let (answer, mut news) = pending.split();
    let response = HttpClient::runtime().block_on(answer).unwrap().unwrap();
    let (opened, events) = heard_events(&mut news);
    assert!(opened);
    assert_eq!(events, 3);
    assert_eq!(parse_all(&response.body.body).len(), 3);
    assert!(is_stream(&response.body.content_type));
}

#[test]
fn stopping_keeps_what_arrived() {
    let url = stream_server(2, Duration::from_millis(20), false);
    let pending = HttpClient::global().send(&request(&url), None);
    let stop = pending.stopper();
    let (answer, mut news) = pending.split();
    let started = Instant::now();
    let response = HttpClient::runtime().block_on(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        stop.notify_one();
        answer.await
    });
    let response = response.unwrap().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(response.status_code, 200);
    assert_eq!(parse_all(&response.body.body).len(), 2);
    assert_eq!(heard_events(&mut news).1, 2);
}

#[test]
fn a_listening_limit_ends_an_endless_stream() {
    let url = stream_server(1, Duration::ZERO, false);
    let pending = HttpClient::global().send(&request(&url), Some(Duration::from_millis(500)));
    let (answer, _news) = pending.split();
    let started = Instant::now();
    let response = HttpClient::runtime().block_on(answer).unwrap().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(parse_all(&response.body.body).len(), 1);
}
