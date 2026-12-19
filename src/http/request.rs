use std::sync::Arc;

use crate::auth::Credentials;
use super::cookies::CookieJar;
use crate::fs::request::{FormField, KeyValue, RequestFileContent, RequestSettings};

#[derive(Clone)]
pub struct HttpRequest {
    pub url: String,
    pub method: String,
    pub query_params: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub body_type: String,
    pub form: Vec<FormField>,
    pub auth: Credentials,
    pub settings: RequestSettings,
    pub cookies: Option<Arc<CookieJar>>,
}

impl HttpRequest {
    pub fn new(method: &str, url: &str) -> Self {
        Self {
            url: url.to_string(),
            method: method.to_string(),
            query_params: vec![],
            headers: vec![],
            body: String::new(),
            body_type: String::new(),
            form: vec![],
            auth: Credentials::None,
            settings: RequestSettings::default(),
            cookies: None,
        }
    }

    pub fn with_api_key_applied(&self) -> Self {
        let mut request = self.clone();
        if let Credentials::ApiKey { .. } = &self.auth {
            request.headers.extend(self.auth.header());
            request.query_params.extend(self.auth.query());
            request.auth = Credentials::None;
        }
        request
    }

    pub fn from_file_content(content: &RequestFileContent) -> Self {
        Self {
            url: content.url.clone(),
            method: content.method.clone(),
            query_params: active(&content.params),
            headers: active(&content.headers),
            body: content.body.body.clone(),
            body_type: content.body.body_type.clone(),
            form: content.body.form.iter().filter(|f| f.active).cloned().collect(),
            auth: content.auth.clone(),
            settings: content.settings,
            cookies: None,
        }
    }
}

fn active(rows: &[KeyValue]) -> Vec<(String, String)> {
    rows.iter()
        .filter(|row| row.active)
        .map(|row| (row.key.clone(), row.value.clone()))
        .collect()
}
