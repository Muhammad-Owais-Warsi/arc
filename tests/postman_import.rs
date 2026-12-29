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
    #[path = "../src/fs/folder.rs"]
    pub mod folder;
}

#[path = "."]
mod import {
    #[path = "../src/import/postman.rs"]
    pub mod postman;
    #[path = "../src/import/write.rs"]
    pub mod write;
}

use std::path::PathBuf;

use auth::{Credentials, Placement};
use import::postman::{Collection, Imported, Node, left_out, parse};
use import::write::{safe_name, unique_name, write_collection};

const SHOP: &str = r#"{
  "info": { "name": "Shop API", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
  "auth": { "type": "bearer", "bearer": [ { "key": "token", "value": "{{token}}", "type": "string" } ] },
  "variable": [ { "key": "baseUrl", "value": "https://shop.test" }, { "key": "old", "value": "x", "disabled": true } ],
  "event": [ { "listen": "prerequest", "script": { "exec": ["pm.environment.set('t', 1)"] } } ],
  "item": [
    {
      "name": "Users",
      "auth": { "type": "basic", "basic": [ { "key": "username", "value": "ada" }, { "key": "password", "value": "secret" } ] },
      "item": [
        {
          "name": "List users",
          "request": {
            "method": "get",
            "header": [ { "key": "Accept", "value": "application/json" }, { "key": "X-Debug", "value": "1", "disabled": true } ],
            "url": { "raw": "{{baseUrl}}/users?page=2&limit=10", "host": ["{{baseUrl}}"], "path": ["users"],
                     "query": [ { "key": "page", "value": "2" }, { "key": "limit", "value": "10", "disabled": true } ] }
          },
          "response": [ { "name": "ok" }, { "name": "empty" } ]
        },
        {
          "name": "Create user",
          "event": [ { "listen": "test", "script": { "exec": ["pm.test('ok', () => {})"] } } ],
          "request": {
            "method": "POST",
            "auth": { "type": "noauth" },
            "body": { "mode": "raw", "raw": "{\"name\": \"Ada\"}", "options": { "raw": { "language": "json" } } },
            "url": "{{baseUrl}}/users"
          }
        }
      ]
    },
    {
      "name": "Upload avatar",
      "request": {
        "method": "POST",
        "auth": { "type": "apikey", "apikey": [ { "key": "key", "value": "X-Key" }, { "key": "value", "value": "k1" }, { "key": "in", "value": "query" } ] },
        "body": { "mode": "formdata", "formdata": [ { "key": "name", "value": "Ada", "type": "text" }, { "key": "photo", "type": "file", "src": "/tmp/ada.png" } ] },
        "url": "{{baseUrl}}/avatar"
      },
      "protocolProfileBehavior": { "followRedirects": false, "strictSSL": false }
    },
    {
      "name": "Login",
      "request": {
        "method": "POST",
        "auth": { "type": "oauth2", "oauth2": [] },
        "body": { "mode": "urlencoded", "urlencoded": [ { "key": "user", "value": "ada" }, { "key": "pass", "value": "pw", "disabled": true } ] },
        "url": "{{baseUrl}}/login"
      }
    },
    {
      "name": "Search: products/all",
      "request": {
        "method": "POST",
        "body": { "mode": "graphql", "graphql": { "query": "{ products { id } }", "variables": "{\"first\": 5}" } },
        "url": "{{baseUrl}}/graphql"
      }
    },
    { "name": "Bare", "request": "https://shop.test/ping?x=1" }
  ]
}"#;

fn shop() -> Collection {
    match parse(SHOP).unwrap() {
        Imported::Collection(collection) => collection,
        _ => panic!("expected a collection"),
    }
}

fn find<'a>(nodes: &'a [Node], name: &str) -> Option<&'a fs::request::RequestFileContent> {
    nodes.iter().find_map(|node| match node {
        Node::Request(request) if request.name == name => Some(request),
        Node::Folder { children, .. } => find(children, name),
        _ => None,
    })
}

fn request<'a>(nodes: &'a [Node], name: &str) -> &'a fs::request::RequestFileContent {
    find(nodes, name).unwrap()
}

#[test]
fn collection_keeps_its_name_auth_and_variables() {
    let shop = shop();
    assert_eq!(shop.name, "Shop API");
    assert_eq!(shop.auth, Credentials::Bearer { token: "{{token}}".into() });
    assert_eq!(shop.variables.len(), 2);
    assert!(shop.variables[0].active && !shop.variables[1].active);
}

#[test]
fn folders_keep_their_own_auth() {
    let shop = shop();
    let Node::Folder { name, auth, children, .. } = &shop.children[0] else {
        panic!("first item should be a folder");
    };
    assert_eq!(name, "Users");
    assert_eq!(
        auth,
        &Credentials::Basic { username: "ada".into(), password: "secret".into() }
    );
    assert_eq!(children.len(), 2);
}

#[test]
fn query_moves_out_of_the_address_into_params() {
    let list = request(&shop().children, "List users").clone();
    assert_eq!(list.method, "GET");
    assert_eq!(list.url, "{{baseUrl}}/users");
    assert_eq!(list.params.len(), 2);
    assert!(list.params[0].active && !list.params[1].active);
    assert_eq!(list.auth, Credentials::Inherit);
    assert!(!list.headers[1].active);
    let bare = request(&shop().children, "Bare").clone();
    assert_eq!(bare.url, "https://shop.test/ping");
    assert_eq!(bare.params[0].key, "x");
}

#[test]
fn bodies_become_arc_bodies() {
    let shop = shop();
    let create = request(&shop.children, "Create user");
    assert_eq!(create.body.body_type, "JSON");
    assert_eq!(create.body.body, "{\"name\": \"Ada\"}");
    assert_eq!(create.auth, Credentials::None);

    let upload = request(&shop.children, "Upload avatar");
    assert_eq!(upload.body.body_type, "Multipart");
    assert!(upload.body.form[1].file);
    assert_eq!(upload.body.form[1].value, "/tmp/ada.png");
    assert!(!upload.settings.follow_redirects && !upload.settings.verify_ssl);
    assert_eq!(
        upload.auth,
        Credentials::ApiKey { key: "X-Key".into(), value: "k1".into(), placement: Placement::Query }
    );

    let login = request(&shop.children, "Login");
    assert_eq!(login.body.body_type, "Form");
    assert!(!login.body.form[1].active);

    let search = request(&shop.children, "Search: products/all");
    assert_eq!(search.body.body_type, "GraphQL");
    let payload: serde_json::Value = serde_json::from_str(&search.body.body).unwrap();
    assert_eq!(payload["query"], "{ products { id } }");
    assert_eq!(payload["variables"]["first"], 5);
}

#[test]
fn what_arc_cannot_hold_is_reported() {
    let notes: Vec<String> = shop().notes.iter().map(|n| format!("{}: {}", n.at, n.what)).collect();
    assert!(notes.contains(&"Shop API: a pre-request script".to_string()));
    assert!(notes.contains(&"Shop API / Users / Create user: a test script".to_string()));
    assert!(notes.contains(&"Shop API / Users / List users: 2 saved example responses".to_string()));
    assert!(notes.contains(&"Shop API / Login: OAuth 2.0 auth, which Arc doesn't have yet".to_string()));
    assert_eq!(notes.len(), 4);
}

#[test]
fn environments_and_v2_0_auth_are_read() {
    let env = r#"{ "name": "Staging", "_postman_variable_scope": "environment",
                   "values": [ { "key": "baseUrl", "value": "https://staging.test", "enabled": true },
                               { "key": "token", "value": "t", "enabled": false } ] }"#;
    let Imported::Environment(env) = parse(env).unwrap() else { panic!() };
    assert_eq!(env.name, "Staging");
    assert!(env.variables[0].active && !env.variables[1].active);

    let old = r#"{ "info": { "name": "Old" }, "item": [ { "name": "Me", "request": {
                   "method": "GET", "url": "https://a.test/me",
                   "auth": { "type": "bearer", "bearer": { "token": "abc" } } } } ] }"#;
    let Imported::Collection(old) = parse(old).unwrap() else { panic!() };
    assert_eq!(
        request(&old.children, "Me").auth,
        Credentials::Bearer { token: "abc".into() }
    );
}

#[test]
fn other_files_are_refused_with_a_reason() {
    assert!(parse("not json").err().unwrap().contains("isn't a Postman"));
    assert!(parse(r#"{"version": 1, "collections": []}"#).err().unwrap().contains("data dump"));
    assert!(parse(r#"{"id": "1", "requests": [], "order": []}"#).err().unwrap().contains("v1"));
}

fn temp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("arc-postman-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn collection_is_written_as_folders_and_request_files() {
    let root = temp("write");
    let written = write_collection(&shop(), &root).unwrap();
    assert_eq!(written.folder, root.join("Shop API"));
    assert_eq!((written.folders, written.requests), (1, 6));
    assert!(root.join("Shop API/Users/List users.json").exists());
    assert!(root.join("Shop API/Search- products-all.json").exists());
    let folder = fs::folder::read(&root.join("Shop API/Users"));
    assert!(matches!(folder.auth, Credentials::Basic { .. }));
    let saved = fs::request::load(&root.join("Shop API/Users/List users.json"));
    assert_eq!(saved.name, "List users");
    assert_eq!(saved.url, "{{baseUrl}}/users");

    let again = write_collection(&shop(), &root).unwrap();
    assert_eq!(again.folder, root.join("Shop API (2)"));
    assert!(root.join("Shop API/Users/List users.json").exists());
    let leftovers: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with('.'))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn names_are_made_safe_and_unique() {
    assert_eq!(safe_name("a/b:c?"), "a-b-c-");
    assert_eq!(safe_name("  ..hidden.  "), "hidden");
    assert_eq!(safe_name("CON"), "CON request");
    assert_eq!(safe_name(""), "Untitled");
    let taken = ["Users", "Users (2)"];
    assert_eq!(unique_name("Users", |n| taken.contains(&n)), "Users (3)");
}

#[test]
fn left_out_items_are_grouped_by_kind() {
    assert_eq!(
        left_out(&shop().notes),
        vec![
            "2 scripts".to_string(),
            "2 saved example responses".to_string(),
            "OAuth 2.0 auth (1 request)".to_string(),
        ]
    );
}

const SCOPED: &str = r#"{
  "info": { "name": "Scoped", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
  "variable": [ { "key": "token", "value": "t0", "type": "secret" }, { "key": "host", "value": "x.test" } ],
  "item": [
    { "name": "Users", "variable": [ { "key": "userId", "value": "42" } ], "item": [ { "name": "Me", "request": "https://x.test/me" } ] }
  ]
}"#;

#[test]
fn folder_variables_and_secret_values_come_over() {
    let Imported::Collection(scoped) = parse(SCOPED).unwrap() else {
        panic!("expected a collection");
    };
    assert_eq!(
        scoped.variables,
        vec![fs::variable::Variable::new("token", "t0").hidden(), fs::variable::Variable::new("host", "x.test")]
    );
    let Node::Folder { variables, .. } = &scoped.children[0] else {
        panic!("expected a folder");
    };
    assert_eq!(variables, &vec![fs::variable::Variable::new("userId", "42")]);
    assert!(!left_out(&scoped.notes).iter().any(|line| line.contains("variables")));
}

#[test]
fn globals_become_variables_for_every_environment() {
    let globals = r#"{ "name": "My Workspace Globals", "_postman_variable_scope": "globals", "values": [ { "key": "region", "value": "eu", "enabled": true } ] }"#;
    let Imported::Environment(environment) = parse(globals).unwrap() else {
        panic!("expected variables");
    };
    assert_eq!(environment.name, fs::variable::ALL_ENVIRONMENTS);
    assert_eq!(environment.variables, vec![fs::variable::Variable::new("region", "eu")]);
}

#[test]
fn a_written_collection_keeps_its_values_tagged_by_environment() {
    let into = std::env::temp_dir().join(format!("arc-scoped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let collection = Collection {
        name: "Shop".into(),
        auth: Credentials::Inherit,
        variables: vec![fs::variable::Variable::new("apiVersion", "v2")],
        environments: vec![
            import::postman::Environment {
                name: "Local".into(),
                variables: vec![fs::variable::Variable::new("userId", "1")],
            },
            import::postman::Environment {
                name: "Prod".into(),
                variables: vec![fs::variable::Variable::new("userId", "500")],
            },
        ],
        children: vec![Node::Folder {
            name: "Users".into(),
            auth: Credentials::Inherit,
            variables: vec![fs::variable::Variable::new("userId", "42")],
            children: vec![],
        }],
        notes: vec![],
    };
    let written = write_collection(&collection, &into).unwrap();
    assert_eq!(
        fs::folder::read(&written.folder).variables,
        vec![
            fs::variable::Variable::new("apiVersion", "v2"),
            fs::variable::Variable::new("userId", "1").tagged("Local"),
            fs::variable::Variable::new("userId", "500").tagged("Prod"),
        ]
    );
    assert_eq!(
        fs::folder::read(&written.folder.join("Users")).variables,
        vec![fs::variable::Variable::new("userId", "42")]
    );
    let _ = std::fs::remove_dir_all(&into);
}

#[test]
fn request_variables_move_up_to_their_folder_unless_the_name_is_taken() {
    let into = std::env::temp_dir().join(format!("arc-moved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let request = |name: &str, variables: Vec<fs::variable::Variable>| {
        Node::Request(fs::request::RequestFileContent {
            name: name.into(),
            url: "{{host}}/users".into(),
            variables,
            ..fs::request::RequestFileContent::default()
        })
    };
    let collection = Collection {
        name: "Shop".into(),
        auth: Credentials::Inherit,
        variables: vec![],
        environments: vec![],
        children: vec![Node::Folder {
            name: "Users".into(),
            auth: Credentials::Inherit,
            variables: vec![fs::variable::Variable::new("host", "a.test")],
            children: vec![
                request(
                    "Get user",
                    vec![fs::variable::Variable::new("userId", "7"), fs::variable::Variable::new("host", "b.test")],
                ),
                request("Delete user", vec![fs::variable::Variable::new("userId", "9")]),
            ],
        }],
        notes: vec![],
    };
    let written = write_collection(&collection, &into).unwrap();
    let users = written.folder.join("Users");
    assert_eq!(
        fs::folder::read(&users).variables,
        vec![fs::variable::Variable::new("host", "a.test"), fs::variable::Variable::new("userId", "7")]
    );
    let own = |file: &str| fs::request::load(&users.join(file)).variables;
    assert_eq!(own("Get user.json"), vec![fs::variable::Variable::new("host", "b.test")]);
    assert_eq!(own("Delete user.json"), vec![fs::variable::Variable::new("userId", "9")]);
    let _ = std::fs::remove_dir_all(&into);
}
