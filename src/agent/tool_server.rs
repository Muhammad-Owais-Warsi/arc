use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use http_body_util::{BodyExt, Limited};
use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper::header::{AUTHORIZATION, CONTENT_TYPE};
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

const MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;
const KEEP_ALIVE: Duration = Duration::from_secs(5);
const PROTOCOL_VERSION: &str = "2025-06-18";

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutcome {
    pub text: String,
    pub failed: bool,
}

impl ToolOutcome {
    pub fn done(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            failed: false,
        }
    }

    pub fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            failed: true,
        }
    }
}

#[derive(Debug)]
pub struct ToolInvocation {
    pub name: String,
    pub arguments: Value,
    pub reply: oneshot::Sender<ToolOutcome>,
}

pub struct ToolServer {
    pub url: String,
    pub token: String,
    accepting: AbortHandle,
}

impl Drop for ToolServer {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

struct Shared {
    token: String,
    tools: Value,
    instructions: &'static str,
    calls: mpsc::UnboundedSender<ToolInvocation>,
}

impl ToolServer {
    pub fn start(
        runtime: &Handle,
        tools: Value,
        instructions: &'static str,
    ) -> Result<(Self, mpsc::UnboundedReceiver<ToolInvocation>), String> {
        let socket = std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .and_then(|socket| socket.set_nonblocking(true).map(|()| socket))
            .map_err(|err| err.to_string())?;
        let address = socket.local_addr().map_err(|err| err.to_string())?;
        let _guard = runtime.enter();
        let listener = TcpListener::from_std(socket).map_err(|err| err.to_string())?;
        let token = random_token()?;
        let (calls, invocations) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            token: token.clone(),
            tools,
            instructions,
            calls,
        });
        let accepting = runtime.spawn(accept(listener, shared)).abort_handle();
        let server = Self {
            url: format!("http://{address}/mcp"),
            token,
            accepting,
        };
        Ok((server, invocations))
    }
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|err| err.to_string())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn accept(listener: TcpListener, shared: Arc<Shared>) {
    let mut connections = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let shared = shared.clone();
                connections.spawn(async move {
                    let handler = service_fn(move |request| handle(request, shared.clone()));
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), handler)
                        .await;
                });
            }
            Some(_) = connections.join_next() => {}
        }
    }
}

struct Stream(mpsc::Receiver<Bytes>);

impl Body for Stream {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.get_mut()
            .0
            .poll_recv(cx)
            .map(|chunk| chunk.map(|chunk| Ok(Frame::data(chunk))))
    }
}

fn reply(status: StatusCode, content_type: &'static str, body: Stream) -> Response<Stream> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, hyper::header::HeaderValue::from_static(content_type));
    response
}

fn json_reply(status: StatusCode, message: Option<Value>) -> Response<Stream> {
    let (sender, receiver) = mpsc::channel(1);
    if let Some(message) = message {
        let _ = sender.try_send(Bytes::from(message.to_string()));
    }
    reply(status, "application/json", Stream(receiver))
}

fn answer(id: Value, result: Value) -> Response<Stream> {
    let message = json!({"jsonrpc": "2.0", "id": id, "result": result});
    json_reply(StatusCode::OK, Some(message))
}

fn is_authorized(request: &Request<Incoming>, token: &str) -> bool {
    request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|given| given == token)
}

async fn handle(
    request: Request<Incoming>,
    shared: Arc<Shared>,
) -> Result<Response<Stream>, Infallible> {
    if !is_authorized(&request, &shared.token) {
        return Ok(json_reply(StatusCode::UNAUTHORIZED, None));
    }
    if request.method() != Method::POST {
        return Ok(json_reply(StatusCode::METHOD_NOT_ALLOWED, None));
    }
    let Ok(body) = Limited::new(request.into_body(), MAX_REQUEST_BYTES)
        .collect()
        .await
    else {
        return Ok(json_reply(StatusCode::PAYLOAD_TOO_LARGE, None));
    };
    let Ok(message) = serde_json::from_slice::<Value>(&body.to_bytes()) else {
        return Ok(json_reply(StatusCode::BAD_REQUEST, None));
    };
    Ok(respond(message, &shared))
}

fn respond(message: Value, shared: &Shared) -> Response<Stream> {
    let Some(id) = message.get("id").cloned() else {
        return json_reply(StatusCode::ACCEPTED, None);
    };
    let params = message.get("params").cloned().unwrap_or_default();
    match message.get("method").and_then(Value::as_str) {
        Some("initialize") => {
            let version = params
                .get("protocolVersion")
                .cloned()
                .unwrap_or_else(|| PROTOCOL_VERSION.into());
            answer(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "arc", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": shared.instructions,
                }),
            )
        }
        Some("ping") => answer(id, json!({})),
        Some("tools/list") => answer(id, json!({"tools": shared.tools})),
        Some("tools/call") => call(id, params, shared),
        _ => json_reply(
            StatusCode::OK,
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": "Method not found"},
            })),
        ),
    }
}

fn call(id: Value, params: Value, shared: &Shared) -> Response<Stream> {
    let (finished, outcome) = oneshot::channel();
    let invocation = ToolInvocation {
        name: params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        arguments: params.get("arguments").cloned().unwrap_or_else(|| json!({})),
        reply: finished,
    };
    let _ = shared.calls.send(invocation);
    let progress = params
        .get("_meta")
        .and_then(|meta| meta.get("progressToken"))
        .cloned();
    let (events, receiver) = mpsc::channel(4);
    tokio::spawn(stream_outcome(id, progress, outcome, events));
    reply(StatusCode::OK, "text/event-stream", Stream(receiver))
}

async fn stream_outcome(
    id: Value,
    progress: Option<Value>,
    mut outcome: oneshot::Receiver<ToolOutcome>,
    events: mpsc::Sender<Bytes>,
) {
    let mut beats = 0u64;
    loop {
        tokio::select! {
            result = &mut outcome => {
                let result = result.unwrap_or_else(|_| ToolOutcome::failed("Arc stopped this tool"));
                let message = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{"type": "text", "text": result.text}],
                        "isError": result.failed,
                    },
                });
                let _ = events.send(event(&message)).await;
                return;
            }
            _ = events.closed() => return,
            _ = tokio::time::sleep(KEEP_ALIVE) => {
                beats += 1;
                let beat = match &progress {
                    Some(token) => event(&json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/progress",
                        "params": {"progressToken": token, "progress": beats},
                    })),
                    None => Bytes::from_static(b": waiting\n\n"),
                };
                if events.send(beat).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn event(message: &Value) -> Bytes {
    Bytes::from(format!("event: message\ndata: {message}\n\n"))
}
