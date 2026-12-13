mod auth {
    #[path = "../../src/auth/auth_type.rs"]
    pub mod auth_type;
    pub use auth_type::AuthType;
}

mod env {
    #[path = "../../src/env/environment.rs"]
    pub mod environment;
    pub use environment::Environment;
}

mod fs {
    #[path = "../../src/fs/env.rs"]
    pub mod env;
    #[path = "../../src/fs/request.rs"]
    pub mod request;
}

mod http {
    #[path = "../../src/http/client.rs"]
    pub mod client;
    #[path = "../../src/http/request.rs"]
    pub mod request;
    #[path = "../../src/http/response.rs"]
    pub mod response;
}

#[path = "support/mock_server.rs"]
mod mock_server;

use fs::request::{Auth, Body, FormField, KeyValue, RequestFileContent};
use http::client::HttpClient;
use http::request::HttpRequest;
use mock_server::MockServer;

fn field(key: &str, value: &str, file: bool) -> FormField {
    FormField {
        key: key.into(),
        value: value.into(),
        active: true,
        file,
    }
}

fn request_for(url: &str, body: Body) -> RequestFileContent {
    RequestFileContent {
        name: "scenario".into(),
        url: url.into(),
        method: "POST".into(),
        params: vec![],
        headers: vec![],
        auth: Auth::default(),
        body,
    }
}

fn send(request: &HttpRequest) -> anyhow::Result<()> {
    HttpClient::runtime().block_on(async {
        HttpClient::global().execute_async(request).await.map(|_| ())
    })
}

fn sample_png() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("arc_send_scenarios");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pixel.png");
    let png: [u8; 67] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(&path, png).unwrap();
    path
}

#[test]
fn urlencoded_form_reaches_the_server_encoded() {
    let server = MockServer::start();
    let content = request_for(
        &server.url,
        Body {
            body_type: "Form".into(),
            body: String::new(),
            form: vec![
                field("name", "ada lovelace", false),
                field("role", "engineer & analyst", false),
            ],
        },
    );

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.method, "POST");
    assert_eq!(got.header("content-type"), "application/x-www-form-urlencoded");
    assert_eq!(got.text(), "name=ada+lovelace&role=engineer+%26+analyst");
}

#[test]
fn inactive_form_rows_are_not_sent() {
    let server = MockServer::start();
    let mut skipped = field("debug", "yes", false);
    skipped.active = false;
    let content = request_for(
        &server.url,
        Body {
            body_type: "Form".into(),
            body: String::new(),
            form: vec![field("keep", "1", false), skipped],
        },
    );

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.text(), "keep=1");
}

#[test]
fn multipart_uploads_a_real_image_with_its_filename() {
    let image = sample_png();
    let server = MockServer::start();
    let content = request_for(
        &server.url,
        Body {
            body_type: "Multipart".into(),
            body: String::new(),
            form: vec![
                field("caption", "a tiny pixel", false),
                field("avatar", image.to_str().unwrap(), true),
            ],
        },
    );

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert!(
        got.header("content-type").starts_with("multipart/form-data; boundary="),
        "content type was {}",
        got.header("content-type")
    );

    let body = got.body;
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("name=\"caption\""));
    assert!(text.contains("a tiny pixel"));
    assert!(text.contains("name=\"avatar\""));
    assert!(text.contains("filename=\"pixel.png\""));
    assert!(
        body.windows(8).any(|w| w == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
        "the PNG signature was not present in the uploaded body"
    );
}

#[test]
fn a_missing_upload_fails_instead_of_sending_an_empty_part() {
    let server = MockServer::start();
    let content = request_for(
        &server.url,
        Body {
            body_type: "Multipart".into(),
            body: String::new(),
            form: vec![field("avatar", "C:/definitely/not/here.png", true)],
        },
    );

    let result = send(&HttpRequest::from_file_content(&content));
    let err = result.expect_err("a missing file should not be sent");
    assert!(
        err.to_string().contains("Cannot read"),
        "unexpected error: {err}"
    );
}

#[test]
fn a_raw_json_body_is_sent_untouched() {
    let server = MockServer::start();
    let mut content = request_for(
        &server.url,
        Body {
            body_type: "JSON".into(),
            body: "{\n  \"title\": \"hello\"\n}".into(),
            form: vec![],
        },
    );
    content.headers = vec![KeyValue {
        key: "Content-Type".into(),
        value: "application/json".into(),
        active: true,
    }];

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.header("content-type"), "application/json");
    assert_eq!(got.text(), "{\n  \"title\": \"hello\"\n}");
}

#[test]
fn headers_query_params_and_bearer_auth_all_arrive() {
    let server = MockServer::start();
    let mut content = request_for(
        &server.url,
        Body {
            body_type: "Form".into(),
            body: String::new(),
            form: vec![field("a", "1", false)],
        },
    );
    content.params = vec![KeyValue {
        key: "page".into(),
        value: "2".into(),
        active: true,
    }];
    content.headers = vec![KeyValue {
        key: "X-Trace".into(),
        value: "abc123".into(),
        active: true,
    }];
    content.auth = Auth {
        auth_type: auth::AuthType::Bearer,
        username: String::new(),
        password: String::new(),
        token: "secret-token".into(),
    };

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.query(), "page=2");
    assert_eq!(got.header("x-trace"), "abc123");
    assert_eq!(got.header("authorization"), "Bearer secret-token");
}

#[test]
fn switching_to_a_form_drops_the_stale_raw_body() {
    let server = MockServer::start();
    let content = request_for(
        &server.url,
        Body {
            body_type: "Form".into(),
            body: "{\"left\":\"over\"}".into(),
            form: vec![field("field", "value", false)],
        },
    );

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.text(), "field=value");
    assert!(!got.text().contains("left"));
}
