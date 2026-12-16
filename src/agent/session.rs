use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use super::account::Account;
use super::connection::{Connection, Fault, Incoming};
use super::history::{PastThread, newest_first, parse_threads};
use super::launch::Launch;
use super::login::Login;
use super::process::AgentProcess;
use super::tool_server::{ToolInvocation, ToolServer};
use super::tools;
use super::wire::{ConfigOption, parse_config};

const PROTOCOL_VERSION: u64 = 1;
const ANSWER_LIMIT: Duration = Duration::from_secs(60);
const LOGIN_LIMIT: Duration = Duration::from_secs(5 * 60);
const HISTORY_PAGES: usize = 20;

#[derive(Clone)]
pub struct Host {
    pub connection: Connection,
    runtime: Handle,
    agent: Identity,
    folder: String,
    tool_servers: Value,
    pub keeps_threads: bool,
}

#[derive(Clone)]
pub struct Identity {
    pub id: String,
    pub name: String,
}

pub struct Running {
    pub host: Host,
    pub logins: Vec<Login>,
    pub can_log_out: bool,
    pub reports_account: bool,
    _process: AgentProcess,
    _server: ToolServer,
}

pub struct Started {
    pub running: Running,
    pub incoming: mpsc::UnboundedReceiver<Incoming>,
    pub invocations: mpsc::UnboundedReceiver<ToolInvocation>,
}

pub struct Opened {
    pub session: String,
    pub config: Vec<ConfigOption>,
}

impl Running {
    pub async fn start(
        runtime: &Handle,
        agent: Identity,
        launch: &Launch,
        folder: &Path,
    ) -> Result<Started, Fault> {
        std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
        let (server, invocations) =
            ToolServer::start(runtime, tools::definitions(), tools::INSTRUCTIONS)?;
        let (process, stdout, stdin) = AgentProcess::spawn(runtime, launch, folder)?;
        let (connection, incoming) = Connection::open(runtime, stdout, stdin);
        let mut host = Host {
            connection,
            runtime: runtime.clone(),
            agent,
            folder: folder.to_string_lossy().into_owned(),
            tool_servers: json!([{
                "type": "http",
                "name": "arc",
                "url": server.url,
                "headers": [{
                    "name": "Authorization",
                    "value": format!("Bearer {}", server.token),
                }],
            }]),
            keeps_threads: false,
        };
        let abilities = host
            .greet()
            .await
            .map_err(|fault| fault.with_log(&process.recent_log()))?;
        if !offers(&abilities, "/agentCapabilities/mcpCapabilities/http") {
            return Err(format!("{} can't connect to Arc's tools yet", host.agent.name).into());
        }
        host.keeps_threads = can_reopen(&abilities);
        Ok(Started {
            running: Self {
                host,
                logins: Login::parse_all(&abilities),
                can_log_out: is_declared(&abilities, "/agentCapabilities/auth/logout"),
                reports_account: is_declared(&abilities, "/agentCapabilities/auth/status"),
                _process: process,
                _server: server,
            },
            incoming,
            invocations,
        })
    }
}

impl Host {
    pub async fn create(self, defaults: BTreeMap<String, String>) -> Result<Opened, Fault> {
        let created = self
            .ask(
                "session/new",
                json!({"cwd": self.folder, "mcpServers": self.tool_servers}),
            )
            .await?;
        let session = created
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or("The agent did not start a session")?
            .to_string();
        let mut config = parse_config(&created);
        for (option, value) in defaults {
            let is_offered = config.iter().any(|known| {
                known.id == option
                    && known.current != value
                    && known.choices.iter().any(|choice| choice.value == value)
            });
            if is_offered {
                let params = json!({"sessionId": session, "configId": option, "value": value});
                if let Ok(chosen) = self.ask("session/set_config_option", params).await {
                    config = parse_config(&chosen);
                }
            }
        }
        Ok(Opened { session, config })
    }

    pub async fn load(self, session: String) -> Result<Opened, Fault> {
        let loaded = self
            .ask(
                "session/load",
                json!({
                    "sessionId": session,
                    "cwd": self.folder,
                    "mcpServers": self.tool_servers,
                }),
            )
            .await?;
        Ok(Opened {
            session,
            config: parse_config(&loaded),
        })
    }

    pub async fn past_threads(self, agent_folder: PathBuf) -> Result<Vec<PastThread>, Fault> {
        let mut threads = Vec::new();
        let mut query = json!({});
        for _ in 0..HISTORY_PAGES {
            let page = self.ask("session/list", query.clone()).await?;
            threads.extend(parse_threads(&page, &agent_folder, &self.agent.id));
            match page.get("nextCursor").filter(|cursor| cursor.is_string()) {
                Some(cursor) => query["cursor"] = cursor.clone(),
                None => break,
            }
        }
        newest_first(&mut threads);
        Ok(threads)
    }

    pub fn cancel(&self, session: &str) {
        self.connection
            .notify("session/cancel", json!({"sessionId": session}));
    }

    pub async fn log_in(self, method: String) -> Result<(), Fault> {
        self.ask_within(LOGIN_LIMIT, "authenticate", json!({"methodId": method}))
            .await
            .map(|_| ())
    }

    pub async fn log_out(self) -> Result<(), Fault> {
        self.ask("logout", json!({})).await.map(|_| ())
    }

    pub async fn account(self) -> Option<Account> {
        let status = self.ask("auth/status", json!({})).await.ok()?;
        Account::from_status(&status)
    }

    async fn greet(&self) -> Result<Value, Fault> {
        self.ask(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "clientCapabilities": {
                    "fs": {"readTextFile": false, "writeTextFile": false},
                    "terminal": false,
                    "auth": {"terminal": true},
                    "_meta": {"terminal-auth": true},
                },
                "clientInfo": {"name": "arc", "title": "Arc", "version": env!("CARGO_PKG_VERSION")},
            }),
        )
        .await
    }

    async fn ask(&self, method: &'static str, params: Value) -> Result<Value, Fault> {
        self.ask_within(ANSWER_LIMIT, method, params).await
    }

    async fn ask_within(
        &self,
        limit: Duration,
        method: &'static str,
        params: Value,
    ) -> Result<Value, Fault> {
        let connection = self.connection.clone();
        self.runtime
            .spawn(async move {
                tokio::time::timeout(limit, connection.request(method, params)).await
            })
            .await
            .map_err(|err| err.to_string())?
            .unwrap_or_else(|_| Err(format!("{} did not answer in time", self.agent.name).into()))
    }
}

fn can_reopen(abilities: &Value) -> bool {
    offers(abilities, "/agentCapabilities/loadSession")
        && offers(abilities, "/agentCapabilities/sessionCapabilities/list")
}

fn offers(abilities: &Value, path: &str) -> bool {
    abilities
        .pointer(path)
        .is_some_and(|ability| !ability.is_null() && ability != false)
}

fn is_declared(abilities: &Value, path: &str) -> bool {
    abilities.pointer(path).is_some_and(Value::is_object)
}

pub async fn prompt(
    connection: Connection,
    session: String,
    mut blocks: Vec<Value>,
    introduce: bool,
) -> Result<(), Fault> {
    if introduce {
        blocks.insert(0, json!({"type": "text", "text": tools::INSTRUCTIONS}));
    }
    let result = connection
        .request(
            "session/prompt",
            json!({"sessionId": session, "prompt": blocks}),
        )
        .await?;
    match result.get("stopReason").and_then(Value::as_str) {
        Some("max_tokens") => Err("The reply reached the model's length limit".into()),
        Some("max_turn_requests") => Err("The agent reached its step limit".into()),
        Some("refusal") => Err("The model declined to continue".into()),
        _ => Ok(()),
    }
}

pub async fn choose(
    connection: Connection,
    session: String,
    option: String,
    value: String,
) -> Result<Vec<ConfigOption>, Fault> {
    connection
        .request(
            "session/set_config_option",
            json!({"sessionId": session, "configId": option, "value": value}),
        )
        .await
        .map(|result| parse_config(&result))
}
