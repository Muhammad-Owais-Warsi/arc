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
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/env.rs"]
    pub mod env;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/request.rs"]
    pub mod request;
}

#[path = "."]
mod http {
    #[path = "../src/http/request.rs"]
    pub mod request;
    #[path = "../src/http/response.rs"]
    pub mod response;
    pub use request::HttpRequest;
}

#[path = "."]
mod code_gen {
    pub mod model {
        pub struct CodeScreen;
    }
    #[path = "../src/code_gen/generators.rs"]
    pub mod generators;
}

use code_gen::model::CodeScreen;
use fs::request::{Body, FormField, RequestFileContent};
use http::HttpRequest;

fn field(key: &str, value: &str, file: bool) -> FormField {
    FormField {
        key: key.into(),
        value: value.into(),
        active: true,
        file,
    }
}

fn generated(body: Body) -> (String, String, String, String, String) {
    let content = RequestFileContent {
        name: "gen".into(),
        url: "https://api.example.com/upload".into(),
        method: "POST".into(),
        params: vec![],
        headers: vec![],
        auth: auth::Credentials::None,
        body,
    };
    let out = CodeScreen::generate_all(&HttpRequest::from_file_content(&content));
    (
        out[0].clone(),
        out[1].clone(),
        out[2].clone(),
        out[3].clone(),
        out[4].clone(),
    )
}

fn urlencoded() -> Body {
    Body {
        body_type: "Form".into(),
        body: String::new(),
        form: vec![field("name", "ada", false), field("role", "eng", false)],
    }
}

fn multipart() -> Body {
    Body {
        body_type: "Multipart".into(),
        body: String::new(),
        form: vec![
            field("caption", "a pixel", false),
            field("avatar", "C:/pics/pixel.png", true),
        ],
    }
}

#[test]
fn every_language_sends_the_urlencoded_fields() {
    let (curl, fetch, axios, python, rust) = generated(urlencoded());

    assert!(curl.contains("--data-urlencode 'name=ada'"), "{curl}");
    assert!(fetch.contains("new URLSearchParams({"), "{fetch}");
    assert!(fetch.contains("\"name\": \"ada\""), "{fetch}");
    assert!(axios.contains("data: new URLSearchParams({"), "{axios}");
    assert!(python.contains("data = {"), "{python}");
    assert!(python.contains("\"role\": \"eng\""), "{python}");
    assert!(python.contains(", data=data"), "{python}");
    assert!(rust.contains(".form(&["), "{rust}");
    assert!(rust.contains("(\"name\", \"ada\")"), "{rust}");
}

#[test]
fn every_language_sends_the_multipart_parts() {
    let (curl, fetch, axios, python, rust) = generated(multipart());

    assert!(curl.contains("-F 'avatar=@C:/pics/pixel.png'"), "{curl}");
    assert!(curl.contains("-F 'caption=a pixel'"), "{curl}");

    assert!(fetch.contains("const form = new FormData();"), "{fetch}");
    assert!(fetch.contains("form.append(\"caption\", \"a pixel\");"), "{fetch}");
    assert!(fetch.contains("fileInput.files[0], \"pixel.png\""), "{fetch}");
    assert!(fetch.contains("body: form,"), "{fetch}");

    assert!(axios.contains("const form = new FormData();"), "{axios}");
    assert!(axios.contains("data: form"), "{axios}");

    assert!(python.contains("files = {"), "{python}");
    assert!(python.contains("open(r\"C:/pics/pixel.png\", \"rb\")"), "{python}");
    assert!(python.contains(", files=files"), "{python}");
    assert!(python.contains(", data=data"), "{python}");

    assert!(rust.contains("multipart::Form::new()"), "{rust}");
    assert!(rust.contains(".file(\"avatar\", r\"C:/pics/pixel.png\")?"), "{rust}");
    assert!(rust.contains(".multipart(form)"), "{rust}");
}

#[test]
fn a_raw_body_is_still_emitted_as_before() {
    let (curl, fetch, axios, python, rust) = generated(Body {
        body_type: "JSON".into(),
        body: "{\"a\":1}".into(),
        form: vec![],
    });

    assert!(curl.contains("--data-raw '{\"a\":1}'"), "{curl}");
    assert!(fetch.contains("body: \""), "{fetch}");
    assert!(axios.contains("data: {\"a\":1}"), "{axios}");
    assert!(python.contains("payload = {\"a\":1}"), "{python}");
    assert!(rust.contains(".body("), "{rust}");
}

#[test]
fn no_language_leaks_a_stale_raw_body_into_a_form_request() {
    let (curl, fetch, axios, python, rust) = generated(Body {
        body_type: "Form".into(),
        body: "{\"left\":\"over\"}".into(),
        form: vec![field("field", "value", false)],
    });

    for (name, code) in [
        ("curl", &curl),
        ("fetch", &fetch),
        ("axios", &axios),
        ("python", &python),
        ("rust", &rust),
    ] {
        assert!(!code.contains("left"), "{name} leaked the stale body:\n{code}");
    }
}

fn with_auth(auth: auth::Credentials) -> Vec<String> {
    let content = RequestFileContent {
        name: "gen".into(),
        url: "https://api.example.com/me".into(),
        method: "GET".into(),
        auth,
        ..Default::default()
    };
    CodeScreen::generate_all(&HttpRequest::from_file_content(&content))
}

#[test]
fn every_language_sends_a_bearer_token_once() {
    let out = with_auth(auth::Credentials::Bearer { token: "tok".into() });
    for code in &out[..4] {
        assert_eq!(code.matches("Bearer tok").count(), 1, "{code}");
    }
    assert!(out[4].contains(".bearer_auth(\"tok\")"));
}

#[test]
fn every_language_sends_basic_auth_once() {
    let out = with_auth(auth::Credentials::Basic {
        username: "user".into(),
        password: "pass".into(),
    });
    assert!(out[0].contains("-u \"user:pass\""));
    assert_eq!(out[1].matches("btoa(\"user:pass\")").count(), 1);
    assert!(out[2].contains("username: \"user\""));
    assert!(!out[2].contains("btoa"), "axios should not also send a header");
    assert!(out[3].contains("auth=(\"user\", \"pass\")"));
    assert!(out[4].contains(".basic_auth(\"user\", Some(\"pass\"))"));
}

#[test]
fn empty_auth_adds_nothing_to_the_code() {
    let out = with_auth(auth::Credentials::Bearer { token: String::new() });
    assert!(out.iter().all(|code| !code.contains("Bearer") && !code.contains("bearer_auth")));
}

#[test]
fn every_language_sends_an_api_key_header() {
    let out = with_auth(auth::Credentials::ApiKey {
        key: "X-API-Key".into(),
        value: "k1".into(),
        placement: auth::Placement::Header,
    });
    assert!(out.iter().all(|code| code.contains("X-API-Key") && code.contains("k1")));
    assert!(out.iter().all(|code| !code.contains("Authorization")));
}

#[test]
fn every_language_puts_a_query_api_key_in_the_url() {
    let out = with_auth(auth::Credentials::ApiKey {
        key: "api_key".into(),
        value: "k1".into(),
        placement: auth::Placement::Query,
    });
    assert!(out.iter().all(|code| code.contains("https://api.example.com/me?api_key=k1")));
}
