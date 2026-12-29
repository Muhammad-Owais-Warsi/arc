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

#[path = "support/mock_server.rs"]
mod mock_server;

use fs::request::{Body, FormField, KeyValue, RequestFileContent};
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
        auth: auth::Credentials::None,
        body,
        settings: Default::default(),
        variables: vec![],
    }
}

fn send(request: &HttpRequest) -> anyhow::Result<()> {
    HttpClient::runtime().block_on(async {
        HttpClient::global().execute_async(request).await.map(|_| ())
    })
}

static SAMPLE_PNG: std::sync::LazyLock<std::path::PathBuf> = std::sync::LazyLock::new(write_sample_png);

fn sample_png() -> std::path::PathBuf {
    SAMPLE_PNG.clone()
}

fn write_sample_png() -> std::path::PathBuf {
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
    content.auth = auth::Credentials::Bearer {
        token: "secret-token".into(),
    };

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.query(), "page=2");
    assert_eq!(got.header("x-trace"), "abc123");
    assert_eq!(got.header("authorization"), "Bearer secret-token");
}

#[test]
fn an_api_key_arrives_in_a_header_or_the_query() {
    let server = MockServer::start();
    let mut content = request_for(
        &server.url,
        Body {
            body_type: "Raw".into(),
            body: String::new(),
            form: vec![],
        },
    );
    content.auth = auth::Credentials::ApiKey {
        key: "X-API-Key".into(),
        value: "k1".into(),
        placement: auth::Placement::Header,
    };
    send(&HttpRequest::from_file_content(&content)).unwrap();
    assert_eq!(server.next_request().header("x-api-key"), "k1");

    content.auth = auth::Credentials::ApiKey {
        key: "api_key".into(),
        value: "k2".into(),
        placement: auth::Placement::Query,
    };
    send(&HttpRequest::from_file_content(&content)).unwrap();
    let got = server.next_request();
    assert_eq!(got.query(), "api_key=k2");
    assert_eq!(got.header("authorization"), "");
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

fn send_for_response(request: &HttpRequest) -> http::response::Response {
    HttpClient::runtime()
        .block_on(async { HttpClient::global().execute_async(request).await })
        .unwrap()
}

fn get_from(server: &MockServer) -> HttpRequest {
    let mut content = request_for(&server.url, Body::default());
    content.method = "GET".into();
    HttpRequest::from_file_content(&content)
}

#[test]
fn an_image_response_keeps_its_bytes_intact() {
    let png = std::fs::read(sample_png()).unwrap();
    let server = MockServer::start_with_reply("image/png", png.clone());

    let response = send_for_response(&get_from(&server));

    assert_eq!(response.body.content_type, "image/png");
    let raw = response
        .body
        .raw
        .as_ref()
        .expect("an image response must keep its bytes");
    assert_eq!(raw.as_ref(), &png);
    assert!(response.body.body.is_empty());
}

#[test]
fn a_text_response_is_not_duplicated_as_bytes() {
    let server = MockServer::start();

    let response = send_for_response(&get_from(&server));

    assert!(response.body.raw.is_none());
    assert_eq!(response.body.body, "{\"ok\":true}");
}

#[test]
fn the_highlighter_follows_the_content_type() {
    use http::response::highlighter_for;
    assert_eq!(highlighter_for("application/json"), "json");
    assert_eq!(highlighter_for("application/vnd.api+json"), "json");
    assert_eq!(highlighter_for("text/html; charset=utf-8"), "html");
    assert_eq!(highlighter_for("application/xml"), "html");
    assert_eq!(highlighter_for("text/plain"), "text");
    assert_eq!(highlighter_for("text/markdown"), "markdown");
    assert_eq!(highlighter_for("application/yaml"), "yaml");
    assert_eq!(highlighter_for("application/octet-stream"), "text");
    assert_eq!(highlighter_for(""), "json");
}

#[test]
fn only_image_media_types_are_previewed() {
    use http::response::is_image;
    assert!(is_image("image/png"));
    assert!(is_image("IMAGE/JPEG"));
    assert!(!is_image("text/html"));
    assert!(!is_image("application/json"));
}

#[test]
fn a_binary_response_is_not_decoded_as_text() {
    let blob: Vec<u8> = (0u8..=255).cycle().take(2048).collect();
    let server = MockServer::start_with_reply("application/octet-stream", blob.clone());

    let response = send_for_response(&get_from(&server));

    assert!(response.body.body.is_empty());
    assert_eq!(response.body.raw.as_ref().unwrap().as_ref(), &blob);
    assert_eq!(response.body.response_size, blob.len());
}

#[test]
fn textual_media_types_are_decoded_and_binary_ones_are_not() {
    use http::response::is_textual;
    assert!(is_textual("application/json"));
    assert!(is_textual("text/html; charset=utf-8"));
    assert!(is_textual("application/vnd.api+json"));
    assert!(is_textual("application/xml"));
    assert!(is_textual("application/x-www-form-urlencoded"));
    assert!(is_textual(""));
    assert!(!is_textual("application/octet-stream"));
    assert!(!is_textual("application/pdf"));
    assert!(!is_textual("image/png"));
    assert!(!is_textual("application/zip"));
}

#[test]
fn a_mislabelled_image_is_still_recognised_as_one() {
    let png = std::fs::read(sample_png()).unwrap();
    let server = MockServer::start_with_reply("application/octet-stream", png.clone());

    let response = send_for_response(&get_from(&server));

    assert_eq!(response.body.content_type, "image/png");
    assert_eq!(
        response.body.raw.as_ref().map(|raw| raw.as_ref().clone()),
        Some(png)
    );
}

#[test]
fn binary_bytes_are_kept_so_they_can_be_saved() {
    let pdf = b"%PDF-1.7\nnot really a pdf".to_vec();
    let server = MockServer::start_with_reply("application/octet-stream", pdf.clone());

    let response = send_for_response(&get_from(&server));

    assert_eq!(response.body.content_type, "application/pdf");
    assert_eq!(response.body.raw.as_ref().unwrap().as_ref(), &pdf);
    assert!(response.body.body.is_empty());
}

#[test]
fn signatures_are_read_from_the_leading_bytes() {
    use http::response::sniff;
    assert_eq!(sniff(b"\x89PNG\r\n\x1a\n rest"), Some("image/png"));
    assert_eq!(sniff(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
    assert_eq!(sniff(b"GIF89a..."), Some("image/gif"));
    assert_eq!(sniff(b"%PDF-1.4"), Some("application/pdf"));
    assert_eq!(sniff(b"PK\x03\x04"), Some("application/zip"));
    assert_eq!(sniff(b"\x1f\x8b\x08"), Some("application/gzip"));
    assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
    assert_eq!(sniff(b"{\"ok\":true}"), None);
    assert_eq!(sniff(b""), None);
}

#[test]
fn a_bitmap_is_only_claimed_when_its_length_agrees() {
    use http::response::sniff;
    let mut bmp = b"BM".to_vec();
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&[0u8; 20]);
    let total = bmp.len() as u32;
    bmp[2..6].copy_from_slice(&total.to_le_bytes());
    assert_eq!(sniff(&bmp), Some("image/bmp"));
    assert_eq!(sniff(b"BMW cars are fast and this is plainly text"), None);
}

#[test]
fn the_hex_dump_shows_offsets_bytes_and_ascii() {
    use http::response::hex_dump;
    let dump = hex_dump(b"Arc\x00\xff", 64);
    assert!(dump.starts_with("00000000  41 72 63 00 ff"), "{dump}");
    assert!(dump.contains("|Arc..|"), "{dump}");

    let long = hex_dump(&vec![0u8; 40], 16);
    assert!(long.contains("… 24 more bytes"), "{long}");
}

#[test]
fn an_svg_response_is_still_treated_as_an_image() {
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect/></svg>".to_vec();
    let server = MockServer::start_with_reply("image/svg+xml", svg.clone());

    let response = send_for_response(&get_from(&server));

    assert!(
        response.body.raw.is_some(),
        "svg lost its bytes, so it renders as markup instead of an image"
    );
}

#[test]
fn a_multipart_request_with_a_file_survives_save_and_reload() {
    let dir = std::env::temp_dir().join("arc_roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("upload_request");
    let upload = sample_png();

    let saved = RequestFileContent {
        name: String::new(),
        url: "http://127.0.0.1:8777/echo".into(),
        method: "POST".into(),
        params: vec![],
        headers: vec![],
        auth: auth::Credentials::None,
        body: Body {
            body_type: "Multipart".into(),
            body: String::new(),
            form: vec![
                field("caption", "a seeded upload", false),
                field("photo", upload.to_str().unwrap(), true),
                FormField {
                    key: "ignored".into(),
                    value: "off".into(),
                    active: false,
                    file: false,
                },
            ],
        },
        settings: Default::default(),
        variables: vec![],
    };

    fs::request::write(&path, &saved).unwrap();
    let reloaded: RequestFileContent =
        serde_json::from_value(fs::request::read(&path).unwrap()).unwrap();

    assert_eq!(reloaded.body.body_type, "Multipart");
    assert_eq!(reloaded.body.form.len(), 3);
    assert_eq!(reloaded.body.form, saved.body.form);

    let photo = &reloaded.body.form[1];
    assert!(photo.file, "the file flag must survive the round trip");
    assert_eq!(photo.value, upload.to_str().unwrap());
    assert!(!reloaded.body.form[2].active);

    let sent = HttpRequest::from_file_content(&reloaded);
    assert_eq!(sent.form.len(), 2, "inactive rows must not be sent");
    assert!(sent.form.iter().any(|f| f.file && f.key == "photo"));
}

#[test]
fn a_damaged_request_file_is_an_error_not_a_blank_request() {
    let path = std::env::temp_dir().join(format!("arc-damaged-{}.json", std::process::id()));
    std::fs::write(&path, "{ \"url\": \"https://exa").unwrap();
    let result = fs::request::read(&path);
    std::fs::remove_file(&path).unwrap();
    assert!(result.is_err());
}

#[test]
fn basic_auth_with_only_a_username_is_sent() {
    let server = MockServer::start();
    let mut content = request_for(
        &server.url,
        Body {
            body_type: "Text".into(),
            body: String::new(),
            form: vec![],
        },
    );
    content.auth = auth::Credentials::Basic {
        username: "sk_test_key".into(),
        password: String::new(),
    };

    send(&HttpRequest::from_file_content(&content)).unwrap();

    assert_eq!(server.next_request().header("authorization"), "Basic c2tfdGVzdF9rZXk6");
}

#[test]
fn a_header_typed_by_hand_wins_over_the_auth_tab() {
    let server = MockServer::start();
    let mut content = request_for(
        &server.url,
        Body {
            body_type: "Text".into(),
            body: String::new(),
            form: vec![],
        },
    );
    content.auth = auth::Credentials::Bearer {
        token: "from-auth-tab".into(),
    };
    content.headers = vec![KeyValue {
        key: "Authorization".into(),
        value: "Bearer typed".into(),
        active: true,
    }];

    send(&HttpRequest::from_file_content(&content)).unwrap();

    assert_eq!(server.next_request().header("authorization"), "Bearer typed");
}

#[test]
fn a_graphql_body_is_sent_as_json() {
    let server = MockServer::start();
    let content = request_for(
        &server.url,
        Body {
            body_type: "GraphQL".into(),
            body: r#"{"query": "{ me { id } }", "variables": {}}"#.into(),
            form: Vec::new(),
        },
    );

    send(&HttpRequest::from_file_content(&content)).unwrap();

    let got = server.next_request();
    assert_eq!(got.header("content-type"), "application/json");
    assert_eq!(got.text(), r#"{"query": "{ me { id } }", "variables": {}}"#);
}
