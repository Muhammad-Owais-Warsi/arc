use serde_json::Value;

const COMMENT: &str = "//";
const NAMED_PROVIDERS: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub lines: Vec<String>,
    pub is_signed_in: bool,
}

impl Account {
    pub fn from_status(status: &Value) -> Option<Self> {
        match status.get("state").and_then(Value::as_str)? {
            "authenticated" => Some(Self::signed_in(active_account(status))),
            "unauthenticated" => Some(Self {
                lines: vec!["Not signed in".into()],
                is_signed_in: false,
            }),
            _ => None,
        }
    }

    pub fn from_providers(providers: &[String]) -> Self {
        let line = match providers.len() {
            0 => "No model provider connected".to_string(),
            1..=NAMED_PROVIDERS => format!("Connected to {}", providers.join(", ")),
            count => format!("{count} model providers connected"),
        };
        Self {
            lines: vec![line],
            is_signed_in: !providers.is_empty(),
        }
    }

    pub fn from_settings(text: &str, pointer: &str) -> Option<Self> {
        let plain: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with(COMMENT))
            .collect();
        let settings: Value = serde_json::from_str(&plain).ok()?;
        let name = settings.pointer(pointer)?.as_str()?;
        Some(Self {
            lines: vec![format!("Signed in as {name}")],
            is_signed_in: true,
        })
    }

    fn signed_in(account: Option<&Value>) -> Self {
        let field = |key: &str| {
            account
                .and_then(|account| account.get(key))
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
        };
        let lines = match (field("email").or(field("name")), field("label")) {
            (Some(person), label) => std::iter::once(format!("Signed in as {person}"))
                .chain(label.map(str::to_string))
                .collect(),
            (None, Some(label)) => vec![format!("Signed in with {label}")],
            (None, None) => vec!["Signed in".into()],
        };
        Self {
            lines,
            is_signed_in: true,
        }
    }
}

fn active_account(status: &Value) -> Option<&Value> {
    let accounts = status.get("accounts")?.as_array()?;
    accounts
        .iter()
        .find(|account| account.get("active").and_then(Value::as_bool) == Some(true))
        .or_else(|| accounts.first())
}
