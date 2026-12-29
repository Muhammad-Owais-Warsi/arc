#[path = "."]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{AUTHORIZATION, Credentials, Parts, Placement, Scheme};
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


use std::path::{Path, PathBuf};

use auth::Credentials;
use fs::folder::{self, FolderFile};
use fs::request::RequestFileContent;

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("arc-folders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("users").join("admins")).unwrap();
    root
}

fn bearer(token: &str) -> Credentials {
    Credentials::Bearer { token: token.into() }
}

fn set_auth(folder: &Path, auth: Credentials) {
    folder::write(folder, &FolderFile { auth, ..Default::default() }).unwrap();
}

#[test]
fn a_request_takes_auth_from_the_nearest_folder_that_sets_it() {
    let root = workspace("nearest");
    set_auth(&root, bearer("workspace"));
    set_auth(&root.join("users"), bearer("users"));
    let mut request = RequestFileContent {
        auth: Credentials::Inherit,
        ..Default::default()
    };
    folder::inherit(&mut request, &root.join("users").join("admins"), &root);
    assert_eq!(request.auth, bearer("users"));
}

#[test]
fn a_request_with_its_own_auth_keeps_it() {
    let root = workspace("own");
    set_auth(&root, bearer("workspace"));
    let mut request = RequestFileContent {
        auth: bearer("mine"),
        ..Default::default()
    };
    folder::inherit(&mut request, &root, &root);
    assert_eq!(request.auth, bearer("mine"));
}

#[test]
fn nothing_above_means_no_auth() {
    let root = workspace("nothing");
    let mut request = RequestFileContent {
        auth: Credentials::Inherit,
        ..Default::default()
    };
    folder::inherit(&mut request, &root.join("users"), &root);
    assert_eq!(request.auth, Credentials::None);
}

#[test]
fn folders_outside_the_workspace_are_never_read() {
    let root = workspace("outside");
    let inner = root.join("users");
    set_auth(&root, bearer("outside"));
    let found = folder::auth_above(&inner.join("admins"), &inner);
    assert!(found.is_none());
}

#[test]
fn a_folder_left_on_its_defaults_has_no_file() {
    let root = workspace("defaults");
    set_auth(&root, bearer("set"));
    assert!(root.join(folder::FOLDER_FILE).exists());
    folder::write(&root, &FolderFile::default()).unwrap();
    assert!(!root.join(folder::FOLDER_FILE).exists());
    assert!(folder::is_folder_file(&root.join(".folder.json")));
}

#[test]
fn inherit_is_saved_and_read_back() {
    let saved = serde_json::to_value(Credentials::Inherit).unwrap();
    assert_eq!(saved, serde_json::json!({"type": "inherit"}));
    let read: Credentials = serde_json::from_value(saved).unwrap();
    assert_eq!(read, Credentials::Inherit);
    assert_eq!(Credentials::Inherit.header(), None);
}
