use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::sync::Arc;
use tokio::sync::{Notify, oneshot};

use super::cookies::CookieJar;
use super::sse::{SseEvent, SseParser};

use super::request::HttpRequest;
use super::response::{RequestStats, Response, ResponseBody, ResponseHeaders};
use crate::fs::scope::Scope;
use crate::fs::request::{HttpVersion, RequestSettings};

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
type ClientKey = (RequestSettings, Option<std::path::PathBuf>);

static CLIENTS: OnceLock<Mutex<HashMap<ClientKey, &'static HttpClient>>> = OnceLock::new();

pub enum StreamNews {
    Opened {
        status_code: u16,
        status_text: String,
    },
    Events(Vec<SseEvent>),
}

pub struct Listener {
    pub news: tokio::sync::mpsc::UnboundedSender<StreamNews>,
    pub stop: Arc<Notify>,
    pub limit: Option<std::time::Duration>,
}

pub struct PendingSend {
    abort: tokio::task::AbortHandle,
    rx: oneshot::Receiver<anyhow::Result<Response>>,
    news: tokio::sync::mpsc::UnboundedReceiver<StreamNews>,
    stop: Arc<Notify>,
}

impl PendingSend {
    pub fn cancel(&self) {
        self.abort.abort();
    }
    pub fn cancel_handle(&self) -> tokio::task::AbortHandle {
        self.abort.clone()
    }
    pub fn stopper(&self) -> Arc<Notify> {
        self.stop.clone()
    }
    pub fn split(
        self,
    ) -> (
        oneshot::Receiver<anyhow::Result<Response>>,
        tokio::sync::mpsc::UnboundedReceiver<StreamNews>,
    ) {
        (self.rx, self.news)
    }
}

#[derive(Clone)]
pub struct HttpClient {
    client: reqwest::Client,
}

impl HttpClient {
    pub fn global() -> &'static HttpClient {
        Self::for_settings(&RequestSettings::default())
    }

    pub fn for_settings(settings: &RequestSettings) -> &'static HttpClient {
        Self::cached(settings, None)
    }

    pub fn for_request(request: &HttpRequest) -> &'static HttpClient {
        Self::cached(&request.settings, request.cookies.as_ref())
    }

    fn cached(settings: &RequestSettings, jar: Option<&Arc<CookieJar>>) -> &'static HttpClient {
        let settings = settings.connection();
        let jar = jar.filter(|_| settings.send_cookies || settings.save_cookies);
        let key = (settings, jar.map(|jar| jar.file().to_path_buf()));
        let mut clients = CLIENTS.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        clients
            .entry(key)
            .or_insert_with(|| Box::leak(Box::new(Self::build(&settings, jar))))
    }

    fn build(settings: &RequestSettings, jar: Option<&Arc<CookieJar>>) -> HttpClient {
        let redirect = match settings.follow_redirects {
            true => reqwest::redirect::Policy::limited(settings.max_redirects as usize),
            false => reqwest::redirect::Policy::none(),
        };
        let builder = reqwest::Client::builder()
            .redirect(redirect)
            .referer(settings.send_referer)
            .tls_danger_accept_invalid_certs(!settings.verify_ssl);
        let builder = match jar {
            Some(jar) => builder.cookie_provider(jar.provider(settings.send_cookies, settings.save_cookies)),
            None => builder,
        };
        let builder = match settings.http_version {
            HttpVersion::Auto => builder,
            HttpVersion::Http1 => builder.http1_only(),
            HttpVersion::Http2 => builder.http2_prior_knowledge(),
        };
        HttpClient {
            client: builder.build().unwrap_or_default(),
        }
    }
    pub fn runtime() -> &'static tokio::runtime::Runtime {
        RUNTIME.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()
                .expect("failed to build tokio runtime")
        })
    }

    async fn multipart_form(
        fields: &[crate::fs::request::FormField],
        scope: &Scope,
    ) -> anyhow::Result<reqwest::multipart::Form> {
        let mut form = reqwest::multipart::Form::new();
        for field in fields {
            let key = scope.interpolate(&field.key);
            let value = scope.interpolate(&field.value);
            if field.file {
                let path = std::path::PathBuf::from(&value);
                let bytes = tokio::fs::read(&path).await.map_err(|err| {
                    anyhow::anyhow!("Cannot read {}: {err}", path.display())
                })?;
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| key.clone());
                form = form.part(
                    key,
                    reqwest::multipart::Part::bytes(bytes).file_name(file_name),
                );
            } else {
                form = form.text(key, value);
            }
        }
        Ok(form)
    }

    pub async fn build_request(&self, request: &HttpRequest) -> anyhow::Result<reqwest::Request> {
        let http_method = reqwest::Method::from_bytes(request.method.as_bytes())?;
        let request = &request.with_api_key_applied();
        let scope = request.scope.clone();
        let interpolate = |text: &str| scope.interpolate(text);
        let url = interpolate(&request.url);
        let mut req = self.client.request(http_method, &url);
        match request.body_type.as_str() {
            "Form" => {
                let fields: Vec<(String, String)> = request
                    .form
                    .iter()
                    .map(|f| (interpolate(&f.key), interpolate(&f.value)))
                    .collect();
                req = req.form(&fields);
            }
            "Multipart" => {
                req = req.multipart(Self::multipart_form(&request.form, &scope).await?);
            }
            _ => {
                if !request.body.is_empty() {
                    req = req.body(interpolate(&request.body.clone()));
                }
            }
        }
        let mut headers = HeaderMap::new();
        let auth = request.auth.resolved(&interpolate).header();
        let auth = auth.iter().map(|(key, value)| (key.as_str(), value.clone()));
        let rows = request.headers.iter().map(|(key, value)| (key.as_str(), interpolate(value)));
        for (key, value) in auth.chain(rows) {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(key.as_bytes()),
                HeaderValue::from_str(&value),
            ) {
                headers.insert(name, val);
            }
        }
        req = req.headers(headers);
        if let Some(limit) = request.settings.timeout() {
            req = req.timeout(limit);
        }
        if !request.query_params.is_empty() {
            let params: Vec<(String, String)> = request
                .query_params
                .iter()
                .map(|(k, v)| (k.clone(), interpolate(v)))
                .collect();
            req = req.query(&params);
        }
        Ok(req.build()?)
    }

    pub async fn execute_async(&self, request: &HttpRequest) -> anyhow::Result<Response> {
        self.execute_listening(request, None).await
    }

    pub async fn execute_listening(
        &self,
        request: &HttpRequest,
        listener: Option<Listener>,
    ) -> anyhow::Result<Response> {
        let req = self.build_request(request).await?;
        let request_header_size = request
            .headers
            .iter()
            .map(|(k, v)| k.len() + 2 + v.len() + 2)
            .sum::<usize>();
        let request_body_size = if request.form.is_empty() {
            request.body.len()
        } else {
            request
                .form
                .iter()
                .map(|f| f.key.len() + f.value.len() + 2)
                .sum()
        };
        let request_size = request_header_size + request_body_size;
        let start = std::time::Instant::now();
        let resp = self.client.execute(req).await?;
        let status_code = resp.status().as_u16();
        let status_text = resp
            .status()
            .canonical_reason()
            .unwrap_or("Unknown")
            .to_string();
        let resp_headers = resp.headers().clone();
        let response_headers: Vec<(String, String)> = resp_headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();
        let cookies = resp
            .cookies()
            .map(|cookie| super::response::ResponseCookie {
                name: cookie.name().to_string(),
                value: cookie.value().to_string(),
                domain: cookie.domain().map(str::to_string),
                path: cookie.path().map(str::to_string),
                expires: cookie
                    .max_age()
                    .map(|age| std::time::SystemTime::now() + age)
                    .or_else(|| cookie.expires()),
                secure: cookie.secure(),
                http_only: cookie.http_only(),
            })
            .collect::<Vec<_>>();
        let declared = resp_headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body_bytes = match listener {
            Some(listener) if super::sse::is_stream(&declared) => {
                let _ = listener.news.send(StreamNews::Opened {
                    status_code,
                    status_text: status_text.clone(),
                });
                Self::listen(resp, listener, start).await?
            }
            _ => body_of(resp).await?,
        };
        let content_type = super::response::effective_type(&declared, &body_bytes);
        let textual = super::response::is_textual(&content_type);
        let keep_raw = !textual && body_bytes.len() <= super::response::MAX_RAW_BYTES;
        let response_body_size = body_bytes.len();
        let (body, raw) = match (textual, keep_raw) {
            (true, _) => (text_of(body_bytes), None),
            (false, true) => (String::new(), Some(std::sync::Arc::new(body_bytes))),
            (false, false) => (String::new(), None),
        };
        let elapsed = start.elapsed();
        let header_bytes = resp_headers
            .iter()
            .map(|(k, v)| k.as_str().len() + 2 + v.as_bytes().len() + 2)
            .sum::<usize>();
        let status_line = format!("HTTP/1.1 {} {}\r\n", status_code, status_text);
        let response_header_size = status_line.len() + header_bytes + 2;
        let response_size = response_header_size + response_body_size;
        Ok(Response {
            status_code,
            status_text,
            headers: ResponseHeaders {
                headers: response_headers,
                response_size: response_header_size,
            },
            body: ResponseBody {
                body,
                response_size: response_body_size,
                content_type,
                raw,
            },
            cookies,
            request: RequestStats {
                header_size: request_header_size,
                body_size: request_body_size,
                size: request_size,
            },
            response_size,
            duration: elapsed,
        })
    }

    async fn listen(
        mut resp: reqwest::Response,
        listener: Listener,
        start: std::time::Instant,
    ) -> anyhow::Result<Vec<u8>> {
        let mut parser = SseParser::default();
        let mut body = Vec::new();
        let deadline = listener.limit.map(|limit| tokio::time::Instant::now() + limit);
        let ends = async move {
            match deadline {
                Some(deadline) => tokio::time::sleep_until(deadline).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(ends);
        loop {
            tokio::select! {
                chunk = resp.chunk() => match chunk? {
                    Some(chunk) => {
                        body.extend_from_slice(&chunk);
                        let events = parser.feed(&chunk, start.elapsed());
                        if !events.is_empty() {
                            let _ = listener.news.send(StreamNews::Events(events));
                        }
                    }
                    None => break,
                },
                _ = listener.stop.notified() => break,
                _ = &mut ends => break,
            }
        }
        Ok(body)
    }

    pub async fn execute(&self, request: reqwest::Request) -> reqwest::Result<reqwest::Response> {
        self.client.execute(request).await
    }

    pub fn send(&self, request: &HttpRequest, limit: Option<std::time::Duration>) -> PendingSend {
        let client = self.client.clone();
        let request = request.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let (news, heard) = tokio::sync::mpsc::unbounded_channel();
        let stop = Arc::new(Notify::new());
        let listener = Listener {
            news,
            stop: stop.clone(),
            limit,
        };
        let handle = Self::runtime().spawn(async move {
            let http = HttpClient { client };
            let result = http.execute_listening(&request, Some(listener)).await;
            let _ = tx.send(result);
        });
        PendingSend {
            abort: handle.abort_handle(),
            rx,
            news: heard,
            stop,
        }
    }
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|invalid| String::from_utf8_lossy(invalid.as_bytes()).into_owned())
}

const LARGEST_RESERVED_BODY: u64 = 256 * 1024 * 1024;

async fn body_of(mut resp: reqwest::Response) -> anyhow::Result<Vec<u8>> {
    let reserved = resp.content_length().unwrap_or(0).min(LARGEST_RESERVED_BODY);
    let mut body = Vec::with_capacity(reserved as usize);
    while let Some(chunk) = resp.chunk().await? {
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
