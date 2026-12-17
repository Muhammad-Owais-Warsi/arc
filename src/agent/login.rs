use serde_json::Value;

use super::launch::{Launch, find_program, search_path};
use super::registry::Variables;

const PROTECTED: &[&str] = &[
    "PATH",
    "PATHEXT",
    "COMSPEC",
    "NODE_OPTIONS",
    "PYTHONPATH",
    "BASH_ENV",
    "SSL_CERT_FILE",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
];
const PROTECTED_PREFIXES: &[&str] = &["LD_", "DYLD_"];

#[derive(Debug, Clone, PartialEq)]
pub enum Means {
    Protocol,
    Terminal {
        program: Option<String>,
        args: Vec<String>,
        env: Variables,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub means: Means,
}

impl Login {
    pub fn parse_all(greeting: &Value) -> Vec<Self> {
        greeting
            .get("authMethods")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Self::parse)
            .collect()
    }

    pub fn by_command(program: &str, name: &str, args: &[&str]) -> Self {
        Self {
            id: args.join("-"),
            name: name.to_string(),
            description: None,
            means: Means::Terminal {
                program: Some(program.to_string()),
                args: args.iter().map(|arg| arg.to_string()).collect(),
                env: Variables::new(),
            },
        }
    }

    fn parse(method: &Value) -> Option<Self> {
        let field = |key: &str| method.get(key).and_then(Value::as_str);
        let id = field("id")?.to_string();
        if needs_missing_key(method) {
            return None;
        }
        let legacy = method.pointer("/_meta/terminal-auth");
        let means = match (field("type"), legacy) {
            (Some("terminal"), _) => terminal(method, None)?,
            (None | Some("agent"), Some(legacy)) => {
                terminal(legacy, Some(legacy.get("command")?.as_str()?.to_string()))?
            }
            (None | Some("agent"), None) => Means::Protocol,
            _ => return None,
        };
        Some(Self {
            name: field("name").unwrap_or(&id).to_string(),
            description: field("description").map(str::to_string),
            id,
            means,
        })
    }

    pub fn launch(&self, agent: &Launch) -> Option<Launch> {
        let Means::Terminal { program, args, env } = &self.means else {
            return None;
        };
        let mut launch = agent.clone();
        launch.env.extend(env.clone());
        match program {
            Some(program) => {
                if !agent.names(program) {
                    launch.program = program.into();
                }
                launch.args = args.clone();
            }
            None => launch.args.extend(args.iter().cloned()),
        }
        Some(launch)
    }
}

fn needs_missing_key(method: &Value) -> bool {
    method
        .pointer("/_meta/api-key")
        .is_some_and(|details| !has_key(details.get("provider").and_then(Value::as_str)))
}

fn has_key(provider: Option<&str>) -> bool {
    provider.is_some_and(|provider| {
        let variable = format!("{}_API_KEY", provider.to_ascii_uppercase());
        std::env::var(variable).is_ok_and(|key| !key.is_empty())
    })
}

fn terminal(holder: &Value, program: Option<String>) -> Option<Means> {
    let args: Vec<String> = match holder.get("args") {
        Some(args) => serde_json::from_value(args.clone()).ok()?,
        None => Vec::new(),
    };
    let env: Variables = match holder.get("env") {
        Some(env) => serde_json::from_value(env.clone()).ok()?,
        None => Variables::new(),
    };
    let is_safe = args.iter().all(|arg| is_plain(arg)) && !env.keys().any(|name| is_protected(name));
    is_safe.then_some(Means::Terminal { program, args, env })
}

fn is_plain(arg: &str) -> bool {
    !arg.is_empty()
        && arg
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-_=./:@,".contains(letter))
}

fn is_protected(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    PROTECTED.contains(&name.as_str())
        || PROTECTED_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

pub fn for_terminal(launch: &Launch) -> String {
    let name = launch.program.to_string_lossy();
    let program = find_program(&name, &search_path()).unwrap_or_else(|| launch.program.clone());
    let variables = launch
        .env
        .iter()
        .map(|(name, value)| format!("{name}={}", quoted(value)));
    variables
        .chain(std::iter::once(quoted(&program.to_string_lossy())))
        .chain(launch.args.iter().map(|arg| quoted(arg)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quoted(word: &str) -> String {
    if is_plain(word) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

pub fn as_text(launch: &Launch) -> String {
    let program = launch
        .program
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    std::iter::once(program.as_ref())
        .chain(launch.args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}
