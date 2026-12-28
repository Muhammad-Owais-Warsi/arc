#[path = "../src/http/failure.rs"]
mod failure;

use std::net::TcpListener;
use std::time::Duration;

use failure::{Failure, elapsed};

fn send(url: &str, timeout: Duration) -> anyhow::Error {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let sent = client.get(url).timeout(timeout).send().await;
        anyhow::Error::from(sent.expect_err("the request should fail"))
    })
}

#[test]
fn a_server_that_never_answers_times_out() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/slow", silent.local_addr().unwrap());
    let err = send(&url, Duration::from_millis(200));
    let failure = Failure::of(&err);
    assert_eq!(failure, Failure::TimedOut);
    assert_eq!(failure.label(), "Timed out");
    assert_eq!(
        failure.message(Some(&err), Some(Duration::from_millis(1000))),
        "The request timed out after 1 s. Change the timeout in this request's Settings tab."
    );
}

#[test]
fn nothing_listening_is_a_connection_failure() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let err = send(&format!("http://127.0.0.1:{port}/"), Duration::from_secs(5));
    let failure = Failure::of(&err);
    assert_eq!(failure, Failure::Unreachable);
    assert_eq!(failure.label(), "Couldn't connect");
    let message = failure.message(Some(&err), None);
    assert!(message.starts_with("Arc couldn't connect to the server."), "{message}");
}

#[test]
fn other_errors_keep_their_reason() {
    let err = anyhow::anyhow!("Cannot read photo.png: not found");
    let failure = Failure::of(&err);
    assert_eq!(failure, Failure::Failed);
    assert_eq!(failure.message(Some(&err), None), "The request failed.\n\nCannot read photo.png: not found");
    assert_eq!(Failure::Cancelled.message(None, None), "The request was cancelled.");
}

#[test]
fn times_read_naturally() {
    assert_eq!(elapsed(Duration::from_micros(800)), "0.8 ms");
    assert_eq!(elapsed(Duration::from_millis(142)), "142 ms");
    assert_eq!(elapsed(Duration::from_millis(1500)), "1.50 s");
    assert_eq!(elapsed(Duration::from_secs(30)), "30 s");
    assert_eq!(elapsed(Duration::from_secs(125)), "2 min 5 s");
}
