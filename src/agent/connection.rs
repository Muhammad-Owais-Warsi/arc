use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};

use super::account::Account;
use super::wire::{Permission, Update, parse_permission, parse_update};

const METHOD_NOT_FOUND: i64 = -32601;
const LOGIN_REQUIRED: i64 = -32000;
const LOGIN_WORDS: &[&str] = &["authenticat", "unauthorized", "not logged in", "log in", "login"];

#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    LoggedOut(String),
    Other(String),
}

impl Fault {
    pub fn reason(&self) -> &str {
        match self {
            Self::LoggedOut(reason) | Self::Other(reason) => reason,
        }
    }

    pub fn with_log(self, log: &str) -> Self {
        let add = |reason: String| match log {
            "" => reason,
            log => format!("{reason}\n{log}"),
        };
        match self {
            Self::LoggedOut(reason) => Self::LoggedOut(reason),
            Self::Other(reason) => Self::Other(add(reason)),
        }
    }

    fn reported(error: &Value) -> Self {
        let reason = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("The agent reported an error")
            .to_string();
        let needs_login = error.get("code").and_then(Value::as_i64) == Some(LOGIN_REQUIRED);
        let lower = reason.to_lowercase();
        if needs_login || LOGIN_WORDS.iter().any(|word| lower.contains(word)) {
            Self::LoggedOut(reason)
        } else {
            Self::Other(reason)
        }
    }
}

impl From<String> for Fault {
    fn from(reason: String) -> Self {
        Self::Other(reason)
    }
}

impl From<&str> for Fault {
    fn from(reason: &str) -> Self {
        Self::Other(reason.into())
    }
}

#[derive(Debug)]
pub enum Incoming {
    Update {
        session: String,
        update: Update,
    },
    Permission {
        session: String,
        id: Value,
        request: Permission,
    },
    Account(Option<Account>),
    Closed,
}

type Reply = oneshot::Sender<Result<Value, Fault>>;
type Pending = Arc<Mutex<HashMap<u64, Reply>>>;

#[derive(Clone)]
pub struct Connection {
    outgoing: mpsc::UnboundedSender<String>,
    pending: Pending,
    sequence: Arc<AtomicU64>,
}

impl Connection {
    pub fn open(
        runtime: &Handle,
        reader: impl AsyncRead + Unpin + Send + 'static,
        writer: impl AsyncWrite + Unpin + Send + 'static,
    ) -> (Self, mpsc::UnboundedReceiver<Incoming>) {
        let (outgoing, queued) = mpsc::unbounded_channel();
        let (events, incoming) = mpsc::unbounded_channel();
        let connection = Self {
            outgoing,
            pending: Pending::default(),
            sequence: Arc::default(),
        };
        runtime.spawn(write_lines(writer, queued));
        runtime.spawn(read_lines(
            reader,
            connection.outgoing.clone(),
            connection.pending.clone(),
            events,
        ));
        (connection, incoming)
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, Fault> {
        let id = self.sequence.fetch_add(1, Ordering::Relaxed);
        let (reply, answer) = oneshot::channel();
        self.lock_pending().insert(id, reply);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        if self.outgoing.send(message.to_string()).is_err() {
            self.lock_pending().remove(&id);
            return Err("The agent is not running".into());
        }
        answer
            .await
            .unwrap_or_else(|_| Err("The agent stopped before answering".into()))
    }

    pub fn notify(&self, method: &str, params: Value) {
        let message = json!({"jsonrpc": "2.0", "method": method, "params": params});
        let _ = self.outgoing.send(message.to_string());
    }

    pub fn respond(&self, id: Value, result: Value) {
        let message = json!({"jsonrpc": "2.0", "id": id, "result": result});
        let _ = self.outgoing.send(message.to_string());
    }

    fn lock_pending(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Reply>> {
        self.pending.lock().unwrap_or_else(|err| err.into_inner())
    }
}

async fn write_lines(
    mut writer: impl AsyncWrite + Unpin,
    mut queued: mpsc::UnboundedReceiver<String>,
) {
    while let Some(mut line) = queued.recv().await {
        line.push('\n');
        if writer.write_all(line.as_bytes()).await.is_err() || writer.flush().await.is_err() {
            return;
        }
    }
}

async fn read_lines(
    reader: impl AsyncRead + Unpin,
    outgoing: mpsc::UnboundedSender<String>,
    pending: Pending,
    events: mpsc::UnboundedSender<Incoming>,
) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Ok(message) = serde_json::from_str::<Value>(&line) {
            dispatch(message, &outgoing, &pending, &events);
        }
    }
    pending.lock().unwrap_or_else(|err| err.into_inner()).clear();
    let _ = events.send(Incoming::Closed);
}

fn dispatch(
    message: Value,
    outgoing: &mpsc::UnboundedSender<String>,
    pending: &Pending,
    events: &mpsc::UnboundedSender<Incoming>,
) {
    let method = message.get("method").and_then(Value::as_str);
    let id = message.get("id").cloned();
    let params = message.get("params").cloned().unwrap_or_default();
    let session = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    match (method, id) {
        (Some("session/update"), _) => {
            let update = parse_update(params.get("update").unwrap_or(&Value::Null));
            let _ = events.send(Incoming::Update { session, update });
        }
        (Some("auth/status_update"), None) => {
            let _ = events.send(Incoming::Account(Account::from_status(&params)));
        }
        (Some("session/request_permission"), Some(id)) => {
            let request = parse_permission(&params);
            let _ = events.send(Incoming::Permission {
                session,
                id,
                request,
            });
        }
        (Some(method), Some(id)) => {
            let error = json!({"code": METHOD_NOT_FOUND, "message": format!("{method} is not supported")});
            let reply = json!({"jsonrpc": "2.0", "id": id, "error": error});
            let _ = outgoing.send(reply.to_string());
        }
        (None, Some(id)) => settle(&message, &id, pending),
        _ => {}
    }
}

fn settle(message: &Value, id: &Value, pending: &Pending) {
    let Some(id) = id.as_u64() else { return };
    let waiting = pending
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .remove(&id);
    let Some(reply) = waiting else { return };
    let result = match message.get("error") {
        Some(error) => Err(Fault::reported(error)),
        None => Ok(message.get("result").cloned().unwrap_or_default()),
    };
    let _ = reply.send(result);
}
