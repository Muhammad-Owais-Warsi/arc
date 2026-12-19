use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const AUTHORIZATION: &str = "Authorization";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Scheme {
    #[default]
    None,
    Bearer,
    Basic,
}

impl Scheme {
    pub const ALL: [Scheme; 3] = [Scheme::None, Scheme::Bearer, Scheme::Basic];

    pub fn label(self) -> &'static str {
        match self {
            Scheme::None => "No Auth",
            Scheme::Bearer => "Bearer",
            Scheme::Basic => "Basic Auth",
        }
    }

    pub fn with(self, username: String, password: String, token: String) -> Credentials {
        match self {
            Scheme::None => Credentials::None,
            Scheme::Bearer => Credentials::Bearer { token },
            Scheme::Basic => Credentials::Basic { username, password },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", from = "Fields")]
pub enum Credentials {
    #[default]
    None,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
}

impl Credentials {
    pub fn scheme(&self) -> Scheme {
        match self {
            Credentials::None => Scheme::None,
            Credentials::Bearer { .. } => Scheme::Bearer,
            Credentials::Basic { .. } => Scheme::Basic,
        }
    }

    pub fn username(&self) -> &str {
        match self {
            Credentials::Basic { username, .. } => username,
            _ => "",
        }
    }

    pub fn password(&self) -> &str {
        match self {
            Credentials::Basic { password, .. } => password,
            _ => "",
        }
    }

    pub fn token(&self) -> &str {
        match self {
            Credentials::Bearer { token } => token,
            _ => "",
        }
    }

    pub fn secret(&self) -> &str {
        match self {
            Credentials::Bearer { token } => token,
            _ => self.password(),
        }
    }

    pub fn texts(&self) -> Vec<&str> {
        match self {
            Credentials::None => vec![],
            Credentials::Bearer { token } => vec![token],
            Credentials::Basic { username, password } => vec![username, password],
        }
    }

    pub fn is_set(&self) -> bool {
        self.texts().iter().any(|text| !text.is_empty())
    }

    pub fn resolved(&self, resolve: impl Fn(&str) -> String) -> Credentials {
        match self {
            Credentials::None => Credentials::None,
            Credentials::Bearer { token } => Credentials::Bearer {
                token: resolve(token),
            },
            Credentials::Basic { username, password } => Credentials::Basic {
                username: resolve(username),
                password: resolve(password),
            },
        }
    }

    pub fn header(&self) -> Option<(&'static str, String)> {
        if !self.is_set() {
            return None;
        }
        let value = match self {
            Credentials::None => return None,
            Credentials::Bearer { token } => format!("Bearer {token}"),
            Credentials::Basic { username, password } => {
                format!("Basic {}", STANDARD.encode(format!("{username}:{password}")))
            }
        };
        Some((AUTHORIZATION, value))
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Fields {
    #[serde(rename = "type")]
    kind: Option<String>,
    auth_type: Option<String>,
    username: String,
    password: String,
    token: String,
}

impl From<Fields> for Credentials {
    fn from(fields: Fields) -> Self {
        let kind = fields.kind.or(fields.auth_type).unwrap_or_default();
        let scheme = match kind.to_ascii_lowercase().as_str() {
            "bearer" => Scheme::Bearer,
            "basic" => Scheme::Basic,
            _ => Scheme::None,
        };
        scheme.with(fields.username, fields.password, fields.token)
    }
}
