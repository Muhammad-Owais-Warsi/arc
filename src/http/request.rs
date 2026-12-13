use super::response::AuthPayload;
use crate::auth::AuthType;
use crate::fs::request::{FormField, RequestFileContent};

#[derive(Clone)]
pub struct HttpRequest {
    pub url: String,
    pub method: String,
    pub query_params: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub body_type: String,
    pub form: Vec<FormField>,
    pub auth: AuthPayload,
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
            auth: AuthPayload::None,
        }
    }

    pub fn from_file_content(content: &RequestFileContent) -> Self {
        let auth = match &content.auth.auth_type {
            AuthType::Basic => {
                if !content.auth.username.is_empty() && !content.auth.password.is_empty() {
                    AuthPayload::Basic {
                        username: content.auth.username.clone(),
                        password: content.auth.password.clone(),
                    }
                } else {
                    AuthPayload::None
                }
            }
            AuthType::Bearer => {
                if !content.auth.token.is_empty() {
                    AuthPayload::Bearer {
                        token: content.auth.token.clone(),
                    }
                } else {
                    AuthPayload::None
                }
            }
            AuthType::None => AuthPayload::None,
        };

        // Convert KeyValue to (String, String) and filter active only
        let query_params: Vec<(String, String)> = content
            .params
            .iter()
            .filter(|kv| kv.active)
            .map(|kv| (kv.key.clone(), kv.value.clone()))
            .collect();

        let headers: Vec<(String, String)> = content
            .headers
            .iter()
            .filter(|kv| kv.active)
            .map(|kv| (kv.key.clone(), kv.value.clone()))
            .collect();

        Self {
            url: content.url.clone(),
            method: content.method.clone(),
            query_params,
            headers,
            body: content.body.body.clone(),
            body_type: content.body.body_type.clone(),
            form: content.body.form.iter().filter(|f| f.active).cloned().collect(),
            auth,
        }
    }
    pub fn method(mut self, method: &str) -> Self {
        self.method = method.to_string();
        self
    }
    pub fn url(mut self, url: &str) -> Self {
        self.url = url.to_string();
        self
    }
    pub fn header(mut self, key: &str, value: &str) -> Self {
        self.headers.push((key.to_string(), value.to_string()));
        self
    }
    pub fn headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.headers = headers;
        self
    }
    pub fn query(mut self, key: &str, value: &str) -> Self {
        self.query_params.push((key.to_string(), value.to_string()));
        self
    }
    pub fn queries(mut self, params: Vec<(String, String)>) -> Self {
        self.query_params = params;
        self
    }
    pub fn body(mut self, body: &str) -> Self {
        self.body = body.to_string();
        self
    }
    pub fn body_type(mut self, body_type: &str) -> Self {
        self.body_type = body_type.to_string();
        self
    }
    pub fn form(mut self, form: Vec<FormField>) -> Self {
        self.form = form.into_iter().filter(|f| f.active).collect();
        self
    }
    pub fn auth(mut self, auth: AuthPayload) -> Self {
        self.auth = auth;
        self
    }
}
