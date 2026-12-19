use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const AUTHORIZATION: &str = "Authorization";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Scheme {
    #[default]
    None,
    Inherit,
    Bearer,
    Basic,
    ApiKey,
}

impl Scheme {
    pub const ALL: [Scheme; 5] = [
        Scheme::Inherit,
        Scheme::None,
        Scheme::Bearer,
        Scheme::Basic,
        Scheme::ApiKey,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Scheme::Inherit => "Inherit from Folder",
            Scheme::None => "No Auth",
            Scheme::Bearer => "Bearer",
            Scheme::Basic => "Basic Auth",
            Scheme::ApiKey => "API Key",
        }
    }

    pub fn with(self, parts: Parts) -> Credentials {
        match self {
            Scheme::None => Credentials::None,
            Scheme::Inherit => Credentials::Inherit,
            Scheme::Bearer => Credentials::Bearer { token: parts.token },
            Scheme::Basic => Credentials::Basic {
                username: parts.username,
                password: parts.password,
            },
            Scheme::ApiKey => Credentials::ApiKey {
                key: parts.key,
                value: parts.value,
                placement: parts.placement,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    #[default]
    Header,
    Query,
}

impl Placement {
    pub const ALL: [Placement; 2] = [Placement::Header, Placement::Query];

    pub fn label(self) -> &'static str {
        match self {
            Placement::Header => "Header",
            Placement::Query => "Query Params",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub username: String,
    pub password: String,
    pub token: String,
    pub key: String,
    pub value: String,
    pub placement: Placement,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", from = "Fields")]
pub enum Credentials {
    #[default]
    None,
    Inherit,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        placement: Placement,
    },
}

impl Credentials {
    pub fn scheme(&self) -> Scheme {
        match self {
            Credentials::None => Scheme::None,
            Credentials::Inherit => Scheme::Inherit,
            Credentials::Bearer { .. } => Scheme::Bearer,
            Credentials::Basic { .. } => Scheme::Basic,
            Credentials::ApiKey { .. } => Scheme::ApiKey,
        }
    }

    pub fn parts(&self) -> Parts {
        match self.clone() {
            Credentials::None | Credentials::Inherit => Parts::default(),
            Credentials::Bearer { token } => Parts {
                token,
                ..Parts::default()
            },
            Credentials::Basic { username, password } => Parts {
                username,
                password,
                ..Parts::default()
            },
            Credentials::ApiKey {
                key,
                value,
                placement,
            } => Parts {
                key,
                value,
                placement,
                ..Parts::default()
            },
        }
    }

    pub fn secret(&self) -> &str {
        match self {
            Credentials::None | Credentials::Inherit => "",
            Credentials::Bearer { token } => token,
            Credentials::Basic { password, .. } => password,
            Credentials::ApiKey { value, .. } => value,
        }
    }

    pub fn texts(&self) -> Vec<&str> {
        match self {
            Credentials::None | Credentials::Inherit => vec![],
            Credentials::Bearer { token } => vec![token],
            Credentials::Basic { username, password } => vec![username, password],
            Credentials::ApiKey { key, value, .. } => vec![key, value],
        }
    }

    pub fn is_set(&self) -> bool {
        self.texts().iter().any(|text| !text.is_empty())
    }

    pub fn resolved(&self, resolve: impl Fn(&str) -> String) -> Credentials {
        let mut parts = self.parts();
        for text in [
            &mut parts.username,
            &mut parts.password,
            &mut parts.token,
            &mut parts.key,
            &mut parts.value,
        ] {
            *text = resolve(text);
        }
        self.scheme().with(parts)
    }

    pub fn header(&self) -> Option<(String, String)> {
        if !self.is_set() {
            return None;
        }
        match self {
            Credentials::None | Credentials::Inherit => None,
            Credentials::Bearer { token } => Some((AUTHORIZATION.into(), format!("Bearer {token}"))),
            Credentials::Basic { username, password } => {
                let encoded = STANDARD.encode(format!("{username}:{password}"));
                Some((AUTHORIZATION.into(), format!("Basic {encoded}")))
            }
            Credentials::ApiKey { .. } => self.api_key(Placement::Header),
        }
    }

    pub fn query(&self) -> Option<(String, String)> {
        self.api_key(Placement::Query)
    }

    fn api_key(&self, wanted: Placement) -> Option<(String, String)> {
        match self {
            Credentials::ApiKey {
                key,
                value,
                placement,
            } if *placement == wanted && !key.trim().is_empty() => {
                Some((key.trim().to_string(), value.clone()))
            }
            _ => None,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Fields {
    #[serde(rename = "type")]
    kind: Option<String>,
    auth_type: Option<String>,
    #[serde(flatten)]
    parts: Parts,
}

impl From<Fields> for Credentials {
    fn from(fields: Fields) -> Self {
        let kind = fields.kind.or(fields.auth_type).unwrap_or_default();
        let scheme = match kind.to_ascii_lowercase().replace(['_', ' '], "").as_str() {
            "inherit" => Scheme::Inherit,
            "bearer" => Scheme::Bearer,
            "basic" => Scheme::Basic,
            "apikey" => Scheme::ApiKey,
            _ => Scheme::None,
        };
        scheme.with(fields.parts)
    }
}
