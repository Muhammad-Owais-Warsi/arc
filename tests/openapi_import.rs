#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Credentials, Placement};
}

#[path = "."]
mod env {
    #[path = "../src/env/environment.rs"]
    pub mod environment;
    pub use environment::Environment;
}

#[path = "."]
#[allow(dead_code)]
mod fs {
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/scope.rs"]
    pub mod scope;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/format.rs"]
    pub mod format;
    #[path = "../src/fs/env.rs"]
    pub mod env;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/request.rs"]
    pub mod request;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
}

#[path = "."]
#[allow(dead_code)]
mod import {
    #[path = "../src/import/openapi.rs"]
    pub mod openapi;
    #[path = "../src/import/postman.rs"]
    pub mod postman;
}

use auth::{Credentials, Placement};
use fs::request::RequestFileContent;
use import::openapi::{is_openapi, parse};
use import::postman::{Collection, Node, left_out};
use serde_json::{Value, json};

fn pets() -> Value {
    json!({
        "openapi": "3.0.3",
        "info": { "title": "Pet Store" },
        "servers": [{ "url": "https://{region}.pets.test/v1/", "variables": { "region": { "default": "eu" } } }],
        "security": [{ "token": [] }],
        "components": {
            "securitySchemes": {
                "token": { "type": "http", "scheme": "bearer" },
                "key": { "type": "apiKey", "in": "header", "name": "X-Api-Key" },
                "jar": { "type": "apiKey", "in": "cookie", "name": "sid" }
            },
            "parameters": {
                "limit": { "name": "limit", "in": "query", "schema": { "type": "integer", "default": 20 } }
            },
            "schemas": {
                "Pet": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "example": "Rex" },
                        "born": { "type": "string", "format": "date" },
                        "tags": { "type": "array", "items": { "type": "string" } },
                        "owner": { "$ref": "#/components/schemas/Owner" }
                    }
                },
                "Owner": { "type": "object", "properties": { "email": { "type": "string", "format": "email" } } }
            }
        },
        "paths": {
            "/pets": {
                "get": {
                    "tags": ["Pets"],
                    "summary": "List pets",
                    "parameters": [
                        { "$ref": "#/components/parameters/limit" },
                        { "name": "X-Trace", "in": "header", "required": true, "example": "abc" },
                        { "name": "Accept", "in": "header", "example": "text/plain" }
                    ]
                },
                "post": {
                    "tags": ["Pets"],
                    "operationId": "addPet",
                    "security": [{ "key": [] }],
                    "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Pet" } } } }
                }
            },
            "/pets/{petId}": {
                "parameters": [{ "name": "petId", "in": "path", "required": true, "schema": { "type": "string" } }],
                "delete": { "tags": ["Pets"], "security": [] },
                "put": {
                    "tags": ["Pets"],
                    "requestBody": {
                        "content": {
                            "multipart/form-data": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "photo": { "type": "string", "format": "binary" },
                                        "caption": { "type": "string", "example": "At the beach" }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "/health": { "get": { "security": [{ "jar": [] }] } }
        }
    })
}

fn requests(nodes: &[Node]) -> Vec<&RequestFileContent> {
    nodes
        .iter()
        .flat_map(|node| match node {
            Node::Request(request) => vec![request],
            Node::Folder { children, .. } => requests(children),
        })
        .collect()
}

fn find<'a>(collection: &'a Collection, method: &str, url_end: &str) -> &'a RequestFileContent {
    requests(&collection.children)
        .into_iter()
        .find(|request| request.method == method && request.url.ends_with(url_end))
        .unwrap_or_else(|| panic!("{method} {url_end}"))
}

#[test]
fn openapi_and_swagger_files_are_recognised() {
    assert!(is_openapi(&pets()));
    assert!(is_openapi(&json!({"swagger": "2.0"})));
    assert!(!is_openapi(&json!({"info": {}, "item": []})));
}

#[test]
fn tags_become_folders_and_the_server_becomes_a_variable() {
    let api = parse(&pets()).unwrap();
    assert_eq!(api.name, "Pet Store");
    assert!(matches!(&api.children[0], Node::Folder { name, children, .. } if name == "Pets" && children.len() == 4));
    assert!(matches!(&api.children[1], Node::Request(request) if request.name == "GET /health"));
    let base = api.variables.iter().find(|v| v.key == "baseUrl").unwrap();
    assert_eq!(base.value, "https://eu.pets.test/v1");
}

#[test]
fn parameters_land_in_the_url_query_and_headers() {
    let api = parse(&pets()).unwrap();
    let list = find(&api, "GET", "/pets");
    assert_eq!(list.name, "List pets");
    assert_eq!(list.url, "{{baseUrl}}/pets");
    assert_eq!((list.params[0].key.as_str(), list.params[0].value.as_str()), ("limit", "20"));
    assert!(!list.params[0].active);
    assert_eq!(list.headers.len(), 1);
    assert!(list.headers[0].active && list.headers[0].value == "abc");
    assert_eq!(find(&api, "DELETE", "/pets/{{petId}}").url, "{{baseUrl}}/pets/{{petId}}");
}

#[test]
fn json_bodies_are_filled_from_the_schema() {
    let api = parse(&pets()).unwrap();
    let add = find(&api, "POST", "/pets");
    assert_eq!(add.name, "addPet");
    assert_eq!(add.body.body_type, "JSON");
    let body: Value = serde_json::from_str(&add.body.body).unwrap();
    assert_eq!(body, json!({"name": "Rex", "born": "2025-01-01", "tags": ["string"], "owner": {"email": "user@example.com"}}));
    assert!(add.headers.iter().any(|h| h.key == "Content-Type" && h.value == "application/json"));
}

#[test]
fn multipart_bodies_keep_file_fields() {
    let api = parse(&pets()).unwrap();
    let photo = find(&api, "PUT", "/pets/{{petId}}");
    assert_eq!(photo.body.body_type, "Multipart");
    assert!(photo.body.form[0].file && photo.body.form[0].key == "photo");
    assert_eq!(photo.body.form[1].value, "At the beach");
}

#[test]
fn security_maps_to_auth_with_variables_for_secrets() {
    let api = parse(&pets()).unwrap();
    assert!(matches!(&api.auth, Credentials::Bearer { token } if token == "{{bearerToken}}"));
    assert!(matches!(find(&api, "GET", "/pets").auth, Credentials::Inherit));
    assert!(matches!(
        &find(&api, "POST", "/pets").auth,
        Credentials::ApiKey { key, value, placement: Placement::Header } if key == "X-Api-Key" && value == "{{apiKey}}"
    ));
    assert!(matches!(find(&api, "DELETE", "/pets/{{petId}}").auth, Credentials::None));
    assert!(api.variables.iter().any(|v| v.key == "bearerToken" && v.value.is_empty()));
    assert_eq!(left_out(&api.notes), vec!["API key in a cookie auth (1 request)"]);
}

#[test]
fn swagger_two_reads_host_body_and_form_parameters() {
    let spec = json!({
        "swagger": "2.0",
        "info": { "title": "Old" },
        "host": "old.test",
        "basePath": "/api",
        "schemes": ["http"],
        "securityDefinitions": { "basic": { "type": "basic" } },
        "security": [{ "basic": [] }],
        "paths": {
            "/users": {
                "post": { "parameters": [{ "name": "user", "in": "body", "schema": { "type": "object", "properties": { "id": { "type": "integer" } } } }] }
            },
            "/upload": {
                "post": { "consumes": ["multipart/form-data"], "parameters": [{ "name": "file", "in": "formData", "type": "file" }] }
            }
        }
    });
    let api = parse(&spec).unwrap();
    assert_eq!(api.variables[0].value, "http://old.test/api");
    assert!(matches!(&api.auth, Credentials::Basic { username, .. } if username == "{{username}}"));
    let users = find(&api, "POST", "/users");
    assert_eq!(serde_json::from_str::<Value>(&users.body.body).unwrap(), json!({"id": 0}));
    let upload = find(&api, "POST", "/upload");
    assert_eq!(upload.body.body_type, "Multipart");
    assert!(upload.body.form[0].file);
}

#[test]
fn a_spec_without_paths_is_refused() {
    assert!(parse(&json!({"openapi": "3.1.0", "info": {"title": "Empty"}})).is_err());
    assert!(parse(&json!({"swagger": "1.2", "paths": {}})).is_err());
}

#[test]
fn a_yaml_spec_reads_like_its_json_twin() {
    let yaml = r#"
openapi: 3.0.0
info:
  title: Notes
servers:
  - url: http://localhost:8080
paths:
  /notes/{id}:
    get:
      tags: [Notes]
      summary: Read a note
      parameters:
        - name: id
          in: path
          required: true
          example: 42
"#;
    let spec: Value = serde_yaml_ng::from_str(yaml).unwrap();
    assert!(is_openapi(&spec));
    let api = parse(&spec).unwrap();
    assert_eq!(api.variables[0].value, "http://localhost:8080");
    assert_eq!(find(&api, "GET", "/notes/42").name, "Read a note");
}
