#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Credentials, Placement};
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
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/format.rs"]
    pub mod format;
    #[path = "../src/fs/request.rs"]
    pub mod request;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
}

#[path = "."]
mod import {
    #[path = "../src/import/bruno/mod.rs"]
    pub mod bruno;
    #[path = "../src/import/postman.rs"]
    pub mod postman;
}

use std::path::{Path, PathBuf};

use auth::{Credentials, Placement};
use fs::request::{KeyValue, RequestFileContent};
use import::bruno::lang::{Bru, Content, Pair};
use import::postman::{Collection, Imported, Node, left_out};

fn temp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("arc-bruno-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn put(root: &Path, file: &str, text: &str) -> PathBuf {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

fn collection(path: &Path) -> Collection {
    match import::bruno::read(path).expect("a Bruno source").expect("readable") {
        Imported::Collection(collection) => collection,
        Imported::Environment(_) => panic!("expected a collection"),
    }
}

fn request<'a>(nodes: &'a [Node], name: &str) -> &'a RequestFileContent {
    nodes
        .iter()
        .find_map(|node| match node {
            Node::Request(request) if request.name == name => Some(request),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request named {name}"))
}

fn folder<'a>(nodes: &'a [Node], name: &str) -> (&'a Credentials, &'a [Node]) {
    nodes
        .iter()
        .find_map(|node| match node {
            Node::Folder { name: found, auth, children, .. } if found == name => Some((auth, children.as_slice())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no folder named {name}"))
}

fn var(key: &str, value: &str, active: bool) -> fs::variable::Variable {
    fs::variable::Variable {
        active,
        ..fs::variable::Variable::new(key, value)
    }
}

fn secret(key: &str) -> fs::variable::Variable {
    fs::variable::Variable::new(key, "").hidden()
}

fn folder_variables<'a>(nodes: &'a [Node], name: &str) -> &'a [fs::variable::Variable] {
    nodes
        .iter()
        .find_map(|node| match node {
            Node::Folder { name: found, variables, .. } if found == name => Some(variables.as_slice()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no folder named {name}"))
}

fn pair(key: &str, value: &str, active: bool) -> KeyValue {
    KeyValue {
        key: key.into(),
        value: value.into(),
        active,
    }
}

const LIST_USERS: &str = r#"meta {
  name: List users
  type: http
  seq: 1
}

get {
  url: {{baseUrl}}/users/:team?page=2
  body: none
  auth: inherit
}

params:query {
  page: 2
  ~limit: 10
}

params:path {
  team: core
}

headers {
  @description('''
    what the server
    should send back
  ''')
  Accept: application/json
  ~X-Debug: 1
  "X-Odd: key": yes
}

script:pre-request {
  bru.setVar("t", 1);
}

assert {
  res.status: eq 200
}

example {
  name: ok
}
"#;

const CREATE_USER: &str = r#"meta {
  name: Create user
  type: http
  seq: 2
}

post {
  url: {{baseUrl}}/users
  body: json
  auth: bearer
}

headers {
  Accept: text/plain
}

auth:bearer {
  token: {{token}}
}

body:json {
  {
    "name": "Ada",
    "tags": ["a", "b"]
  }
}

vars:pre-request {
  local: 1
}
"#;

const UPLOAD: &str = r#"meta {
  name: Upload
  type: http
}

post {
  url: {{baseUrl}}/upload
  body: multipartForm
  auth: apikey
}

auth:apikey {
  key: X-Key
  value: k1
  placement: queryparams
}

body:multipart-form {
  name: Ada
  photo: @file(/tmp/ada.png) @contentType(image/png)
  ~note: '''
    line one
    line two
  '''
}
"#;

const SEARCH: &str = r#"meta {
  name: Search
  type: graphql
}

post {
  url: {{baseUrl}}/graphql
  body: graphql
  auth: oauth2
}

auth:oauth2 {
  grant_type: client_credentials
}

body:graphql {
  { products { id } }
}

body:graphql:vars {
  {"first": 5}
}

settings {
  followRedirects: false
  maxRedirects: 3
  timeout: 2500
}
"#;

fn bru_collection(root: &Path) {
    put(root, "bruno.json", r#"{ "version": "1", "name": "Shop", "type": "collection" }"#);
    put(
        root,
        "collection.bru",
        "headers {\n  X-Client: arc\n  Accept: */*\n}\n\nauth {\n  mode: bearer\n}\n\nauth:bearer {\n  token: {{token}}\n}\n\nvars:pre-request {\n  baseUrl: https://shop.test\n  @number\n  retries: 3\n}\n",
    );
    put(root, "users/folder.bru", "meta {\n  name: People\n  seq: 1\n}\n\nauth {\n  mode: basic\n}\n\nauth:basic {\n  username: ada\n  password: secret\n}\n\nvars:pre-request {\n  scoped: 1\n}\n");
    put(root, "users/List users.bru", LIST_USERS);
    put(root, "users/Create user.bru", CREATE_USER);
    put(root, "Upload.bru", UPLOAD);
    put(root, "Search.bru", SEARCH);
    put(root, "Stream.bru", "meta {\n  name: Stream\n  type: grpc\n}\n\ngrpc {\n  url: localhost:50051\n}\n");
    put(root, "environments/Local.bru", "vars {\n  baseUrl: http://localhost:3000\n  ~old: x\n}\nvars:secret [\n  token,\n  apiKey\n]\n");
    put(root, "node_modules/skip/ignored.bru", LIST_USERS);
}

#[test]
fn bru_blocks_are_read() {
    let bru = Bru::parse(LIST_USERS);
    assert_eq!(bru.value("meta", "name"), Some("List users"));
    assert_eq!(
        bru.pairs("headers"),
        &[
            Pair { key: "Accept".into(), value: "application/json".into(), active: true },
            Pair { key: "X-Debug".into(), value: "1".into(), active: false },
            Pair { key: "X-Odd: key".into(), value: "yes".into(), active: true },
        ]
    );
    assert_eq!(bru.text("script:pre-request"), Some("bru.setVar(\"t\", 1);"));
    let json = Bru::parse(CREATE_USER);
    assert_eq!(json.text("body:json"), Some("{\n  \"name\": \"Ada\",\n  \"tags\": [\"a\", \"b\"]\n}"));
    let upload = Bru::parse(UPLOAD);
    assert_eq!(upload.pairs("body:multipart-form")[2].value, "line one\nline two");
    let env = Bru::parse("vars:secret [\n  token,\n  apiKey\n]\n");
    assert_eq!(env.block("vars:secret").unwrap().content, Content::List(vec!["token".into(), "apiKey".into()]));
}

#[test]
fn bru_collection_becomes_folders_requests_and_environments() {
    let root = temp("bru");
    bru_collection(&root);
    let shop = collection(&root);
    assert_eq!(shop.name, "Shop");
    assert_eq!(shop.auth, Credentials::Bearer { token: "{{token}}".into() });
    assert_eq!(shop.variables, vec![var("baseUrl", "https://shop.test", true), var("retries", "3", true)]);
    assert_eq!(shop.environments.len(), 1);
    assert_eq!(shop.environments[0].name, "Local");
    assert_eq!(
        shop.environments[0].variables,
        vec![
            var("baseUrl", "http://localhost:3000", true),
            var("old", "x", false),
            secret("token"),
            secret("apiKey"),
        ]
    );
    assert_eq!(folder_variables(&shop.children, "People"), [var("scoped", "1", true)]);
    let (auth, people) = folder(&shop.children, "People");
    assert_eq!(request(people, "Create user").variables, vec![var("local", "1", true)]);
    assert_eq!(auth, &Credentials::Basic { username: "ada".into(), password: "secret".into() });
    assert_eq!(people.len(), 2);
    assert!(!shop.children.iter().any(|node| matches!(node, Node::Folder { name, .. } if name == "environments" || name == "node_modules")));
}

#[test]
fn bru_requests_keep_their_address_headers_and_auth() {
    let root = temp("bru-request");
    bru_collection(&root);
    let shop = collection(&root);
    let (_, people) = folder(&shop.children, "People");
    let list = request(people, "List users");
    assert_eq!(list.method, "GET");
    assert_eq!(list.url, "{{baseUrl}}/users/core");
    assert_eq!(list.params, vec![pair("page", "2", true), pair("limit", "10", false)]);
    assert_eq!(list.auth, Credentials::Inherit);
    assert_eq!(
        list.headers,
        vec![
            pair("X-Client", "arc", true),
            pair("Accept", "application/json", true),
            pair("X-Debug", "1", false),
            pair("X-Odd: key", "yes", true),
        ]
    );
    let create = request(people, "Create user");
    assert_eq!(create.method, "POST");
    assert_eq!(create.auth, Credentials::Bearer { token: "{{token}}".into() });
    assert_eq!(create.body.body_type, "JSON");
    assert!(create.body.body.contains("\"tags\": [\"a\", \"b\"]"));
    assert_eq!(create.headers[0], pair("X-Client", "arc", true));
    assert_eq!(create.headers[1], pair("Accept", "text/plain", true));
}

#[test]
fn bru_bodies_and_settings_carry_over() {
    let root = temp("bru-bodies");
    bru_collection(&root);
    let shop = collection(&root);
    let upload = request(&shop.children, "Upload");
    assert_eq!(
        upload.auth,
        Credentials::ApiKey { key: "X-Key".into(), value: "k1".into(), placement: Placement::Query }
    );
    assert_eq!(upload.body.body_type, "Multipart");
    assert_eq!(upload.body.form[0].value, "Ada");
    assert!(upload.body.form[1].file);
    assert_eq!(upload.body.form[1].value, "/tmp/ada.png");
    assert!(!upload.body.form[2].active);
    let search = request(&shop.children, "Search");
    assert_eq!(search.body.body_type, "GraphQL");
    let payload: serde_json::Value = serde_json::from_str(&search.body.body).unwrap();
    assert_eq!(payload["query"], "{ products { id } }");
    assert_eq!(payload["variables"]["first"], 5);
    assert_eq!(search.auth, Credentials::None);
    assert!(!search.settings.follow_redirects);
    assert_eq!(search.settings.max_redirects, 3);
    assert_eq!(search.settings.timeout_ms, 2500);
}

#[test]
fn bru_left_out_items_are_reported() {
    let root = temp("bru-notes");
    bru_collection(&root);
    let shop = collection(&root);
    assert_eq!(
        left_out(&shop.notes),
        vec![
            "1 script".to_string(),
            "1 saved example response".to_string(),
            "OAuth 2.0 auth (1 request)".to_string(),
            "1 set of assertions".to_string(),
            "2 secret values".to_string(),
            "1 gRPC request".to_string(),
        ]
    );
}

#[test]
fn any_file_inside_a_collection_finds_its_root() {
    let root = temp("bru-inner");
    bru_collection(&root);
    assert_eq!(collection(&root.join("bruno.json")).name, "Shop");
    assert_eq!(collection(&root.join("users").join("List users.bru")).name, "Shop");
    let stray = temp("bru-stray");
    let lone = put(&stray, "lone.bru", LIST_USERS);
    assert!(import::bruno::read(&lone).unwrap().err().unwrap().contains("bruno.json"));
    let other = put(&stray, "other.json", r#"{ "info": {}, "item": [] }"#);
    assert!(import::bruno::read(&other).is_none());
    assert!(import::bruno::read(&stray).is_none());
}

#[test]
fn yaml_collection_is_read() {
    let root = temp("yaml");
    put(
        &root,
        "opencollection.yml",
        "opencollection: 1.0.0\ninfo:\n  name: Shop\nrequest:\n  headers:\n    - name: X-Client\n      value: arc\n  auth:\n    type: bearer\n    token: '{{token}}'\n  variables:\n    - name: baseUrl\n      value: https://shop.test\n    - name: retries\n      value:\n        type: number\n        data: \"3\"\n",
    );
    put(&root, "users/folder.yml", "info:\n  name: People\n  type: folder\nrequest:\n  auth: inherit\n");
    put(
        &root,
        "users/list.yml",
        "info:\n  name: List users\n  type: http\nhttp:\n  method: GET\n  url: '{{baseUrl}}/users/:team?page=2'\n  params:\n    - name: page\n      value: \"2\"\n      type: query\n    - name: limit\n      value: \"10\"\n      type: query\n      disabled: true\n    - name: team\n      value: core\n      type: path\n  headers:\n    - name: Accept\n      value: application/json\n  auth: inherit\nruntime:\n  scripts:\n    - type: tests\n      code: test('ok', () => {})\n",
    );
    put(
        &root,
        "form.yml",
        "info:\n  name: Form\n  type: http\nhttp:\n  method: post\n  url: '{{baseUrl}}/form'\n  body:\n    type: form-urlencoded\n    data:\n      - name: user\n        value: ada\n      - name: pass\n        value: pw\n        disabled: true\nsettings:\n  followRedirects: false\n",
    );
    put(&root, "graph.yml", "info:\n  name: Graph\n  type: graphql\ngraphql:\n  url: '{{baseUrl}}/graphql'\n  body:\n    query: '{ me { id } }'\n    variables: '{\"a\": 1}'\n");
    put(&root, "broken.yml", "info: [unclosed\n");
    put(&root, "environments/Prod.yml", "name: Production\nvariables:\n  - name: baseUrl\n    value: https://shop.com\n  - name: token\n    value: ''\n    secret: true\n");
    let shop = collection(&root);
    assert_eq!(shop.name, "Shop");
    assert_eq!(shop.auth, Credentials::Bearer { token: "{{token}}".into() });
    assert_eq!(shop.variables, vec![var("baseUrl", "https://shop.test", true), var("retries", "3", true)]);
    assert_eq!(shop.environments[0].name, "Production");
    assert_eq!(shop.environments[0].variables[1], secret("token"));
    let (auth, people) = folder(&shop.children, "People");
    assert_eq!(auth, &Credentials::Inherit);
    let list = request(people, "List users");
    assert_eq!(list.url, "{{baseUrl}}/users/core");
    assert_eq!(list.params, vec![pair("page", "2", true), pair("limit", "10", false)]);
    assert_eq!(list.headers, vec![pair("X-Client", "arc", true), pair("Accept", "application/json", true)]);
    let form = request(&shop.children, "Form");
    assert_eq!(form.method, "POST");
    assert_eq!(form.auth, Credentials::None);
    assert_eq!(form.body.body_type, "Form");
    assert!(!form.body.form[1].active);
    assert!(!form.settings.follow_redirects);
    let graph = request(&shop.children, "Graph");
    assert_eq!(graph.method, "POST");
    assert_eq!(graph.body.body_type, "GraphQL");
    assert_eq!(
        left_out(&shop.notes),
        vec!["1 script".to_string(), "1 secret value".to_string(), "1 file Arc couldn't read".to_string()]
    );
    assert_eq!(collection(&root.join("users").join("list.yml")).name, "Shop");
}

#[test]
fn bundled_yaml_export_is_read() {
    let root = temp("bundled");
    let file = put(
        &root,
        "shop.yml",
        "opencollection: 1.0.0\ninfo:\n  name: Shop\nbundled: true\nconfig:\n  environments:\n    - name: Local\n      variables:\n        - name: baseUrl\n          value: http://localhost\nrequest:\n  headers:\n    - name: X-Client\n      value: arc\nitems:\n  - info:\n      name: People\n      type: folder\n    request:\n      auth:\n        type: basic\n        username: ada\n        password: pw\n    items:\n      - info:\n          name: List users\n          type: http\n        http:\n          method: GET\n          url: '{{baseUrl}}/users'\n          auth: inherit\n  - info:\n      name: Ping\n      type: http\n    http:\n      method: GET\n      url: '{{baseUrl}}/ping'\n",
    );
    let shop = collection(&file);
    assert_eq!(shop.name, "Shop");
    assert_eq!(shop.environments[0].name, "Local");
    let (auth, people) = folder(&shop.children, "People");
    assert_eq!(auth, &Credentials::Basic { username: "ada".into(), password: "pw".into() });
    assert_eq!(request(people, "List users").headers, vec![pair("X-Client", "arc", true)]);
    assert_eq!(request(&shop.children, "Ping").url, "{{baseUrl}}/ping");
}

#[test]
fn json_export_is_read() {
    let root = temp("export");
    let file = put(
        &root,
        "shop.json",
        r#"{
  "name": "Shop",
  "version": "1",
  "root": { "request": { "auth": { "mode": "bearer", "bearer": { "token": "{{token}}" } }, "headers": [ { "name": "X-Client", "value": "arc", "enabled": true } ], "vars": { "req": [ { "name": "baseUrl", "value": "https://shop.test", "enabled": true } ] } } },
  "items": [
    {
      "type": "folder",
      "name": "People",
      "root": { "request": { "auth": { "mode": "basic", "basic": { "username": "ada", "password": "pw" } } } },
      "items": [
        {
          "type": "http-request",
          "name": "Create user",
          "request": {
            "url": "{{baseUrl}}/users/:id",
            "method": "post",
            "params": [ { "name": "id", "value": "7", "type": "path", "enabled": true } ],
            "headers": [ { "name": "Accept", "value": "application/json", "enabled": false } ],
            "auth": { "mode": "inherit" },
            "body": { "mode": "json", "json": "{\"name\": \"Ada\"}" },
            "script": { "req": "bru.setVar('a', 1)" },
            "tests": ""
          }
        }
      ]
    },
    { "type": "graphql", "name": "Graph", "request": { "url": "{{baseUrl}}/gql", "method": "POST", "body": { "mode": "graphql", "graphql": { "query": "{ me }", "variables": "" } }, "auth": { "mode": "none" } } },
    { "type": "grpc-request", "name": "Stream", "request": { "url": "localhost:50051" } }
  ],
  "environments": [ { "name": "Local", "variables": [ { "name": "token", "value": "abc", "enabled": true, "secret": true } ] } ]
}"#,
    );
    let shop = collection(&file);
    assert_eq!(shop.name, "Shop");
    assert_eq!(shop.auth, Credentials::Bearer { token: "{{token}}".into() });
    assert_eq!(shop.variables, vec![var("baseUrl", "https://shop.test", true)]);
    assert_eq!(shop.environments[0].variables, vec![secret("token")]);
    let (auth, people) = folder(&shop.children, "People");
    assert_eq!(auth, &Credentials::Basic { username: "ada".into(), password: "pw".into() });
    let create = request(people, "Create user");
    assert_eq!(create.url, "{{baseUrl}}/users/7");
    assert_eq!(create.method, "POST");
    assert_eq!(
        create.headers,
        vec![
            pair("X-Client", "arc", true),
            pair("Accept", "application/json", false),
            pair("Content-Type", "application/json", true),
        ]
    );
    assert_eq!(create.body.body, "{\"name\": \"Ada\"}");
    assert_eq!(request(&shop.children, "Graph").body.body_type, "GraphQL");
    assert_eq!(
        left_out(&shop.notes),
        vec!["1 script".to_string(), "1 secret value".to_string(), "1 gRPC request".to_string()]
    );
}

#[test]
fn environment_export_is_read() {
    let root = temp("environment");
    let file = put(
        &root,
        "local.json",
        r#"{ "name": "local", "variables": [ { "name": "host", "value": "http://localhost", "enabled": true, "secret": false } ], "info": { "type": "bruno-environment" } }"#,
    );
    match import::bruno::read(&file).unwrap().unwrap() {
        Imported::Environment(environment) => {
            assert_eq!(environment.name, "local");
            assert_eq!(environment.variables, vec![var("host", "http://localhost", true)]);
        }
        Imported::Collection(_) => panic!("expected an environment"),
    }
}

#[test]
fn raw_bodies_get_the_content_type_bruno_sends() {
    let root = temp("content-type");
    put(&root, "bruno.json", r#"{ "version": "1", "name": "Types", "type": "collection" }"#);
    put(&root, "collection.bru", "headers {\n  X-Team: core\n}\n");
    let raw = |name: &str, mode: &str, headers: &str| {
        format!("meta {{\n  name: {name}\n}}\n\npost {{\n  url: https://api.test\n  body: {mode}\n  auth: none\n}}\n{headers}\nbody:{mode} {{\n  hello\n}}\n")
    };
    put(&root, "json.bru", &raw("Json", "json", ""));
    put(&root, "text.bru", &raw("Text", "text", ""));
    put(&root, "xml.bru", &raw("Xml", "xml", ""));
    put(&root, "sparql.bru", &raw("Sparql", "sparql", ""));
    put(&root, "own.bru", &raw("Own", "json", "\nheaders {\n  content-type: application/vnd.api+json\n}\n"));
    put(&root, "off.bru", &raw("Off", "xml", "\nheaders {\n  ~Content-Type: text/xml\n}\n"));
    put(&root, "none.bru", "meta {\n  name: None\n}\n\nget {\n  url: https://api.test\n  body: none\n  auth: none\n}\n");
    let types = collection(&root);
    let content_type = |name: &str| {
        request(&types.children, name)
            .headers
            .iter()
            .filter(|header| header.active && header.key.eq_ignore_ascii_case("content-type"))
            .map(|header| header.value.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(content_type("Json"), vec!["application/json"]);
    assert_eq!(content_type("Text"), vec!["text/plain"]);
    assert_eq!(content_type("Xml"), vec!["application/xml"]);
    assert_eq!(content_type("Sparql"), vec!["application/sparql-query"]);
    assert_eq!(content_type("Own"), vec!["application/vnd.api+json"]);
    assert_eq!(content_type("Off"), vec!["application/xml"]);
    assert!(content_type("None").is_empty());
    assert_eq!(request(&types.children, "Json").headers[0], pair("X-Team", "core", true));
}

#[test]
fn collection_content_type_wins_over_the_default() {
    let root = temp("collection-content-type");
    put(&root, "bruno.json", r#"{ "version": "1", "name": "Api", "type": "collection" }"#);
    put(&root, "collection.bru", "headers {\n  Content-Type: application/json; charset=utf-8\n}\n");
    put(&root, "send.bru", "meta {\n  name: Send\n}\n\npost {\n  url: https://api.test\n  body: json\n  auth: none\n}\n\nbody:json {\n  {}\n}\n");
    let api = collection(&root);
    assert_eq!(
        request(&api.children, "Send").headers,
        vec![pair("Content-Type", "application/json; charset=utf-8", true)]
    );
}

#[test]
fn a_disabled_request_header_does_not_hide_the_collection_one() {
    let root = temp("disabled-header");
    put(&root, "bruno.json", r#"{ "version": "1", "name": "Api", "type": "collection" }"#);
    put(&root, "collection.bru", "headers {\n  X-Tenant: shop\n}\n");
    put(&root, "get.bru", "meta {\n  name: Get\n}\n\nget {\n  url: https://api.test\n  body: none\n  auth: none\n}\n\nheaders {\n  ~X-Tenant: other\n}\n");
    let api = collection(&root);
    assert_eq!(
        request(&api.children, "Get").headers,
        vec![pair("X-Tenant", "shop", true), pair("X-Tenant", "other", false)]
    );
}

#[test]
fn yaml_bodies_written_as_mappings_keep_their_content() {
    let root = temp("yaml-mapping");
    put(&root, "opencollection.yml", "opencollection: 1.0.0\ninfo:\n  name: Api\n");
    put(
        &root,
        "create.yml",
        "info:\n  name: Create\n  type: http\nhttp:\n  method: post\n  url: https://api.test\n  body:\n    type: json\n    data:\n      name: Ada\n",
    );
    put(
        &root,
        "graph.yml",
        "info:\n  name: Graph\n  type: graphql\ngraphql:\n  url: https://api.test/gql\n  body:\n    query: \"query ($id: ID) { user(id: $id) { name } }\"\n    variables:\n      id: 7\n",
    );
    let api = collection(&root);
    let create = request(&api.children, "Create");
    let parsed: serde_json::Value = serde_json::from_str(&create.body.body).unwrap();
    assert_eq!(parsed, serde_json::json!({ "name": "Ada" }));
    let graph: serde_json::Value = serde_json::from_str(&request(&api.children, "Graph").body.body).unwrap();
    assert_eq!(graph["variables"], serde_json::json!({ "id": 7 }));
}

#[test]
fn multipart_file_paths_point_into_the_collection() {
    let root = temp("file-paths");
    put(&root, "bruno.json", r#"{ "version": "1", "name": "Files", "type": "collection" }"#);
    put(
        &root,
        "upload.bru",
        "meta {\n  name: Upload\n}\n\npost {\n  url: https://api.test\n  body: multipartForm\n  auth: none\n}\n\nbody:multipart-form {\n  photo: @file(files/cat.png)\n  ready: @file({{photo}})\n  note: hi\n}\n",
    );
    let files = collection(&root);
    let form = &request(&files.children, "Upload").body.form;
    assert_eq!(PathBuf::from(&form[0].value), root.join("files/cat.png"));
    assert_eq!(form[1].value, "{{photo}}");
    assert_eq!(form[2].value, "hi");
}
