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

use fs::variable::Variable;

#[test]
fn workspace_secrets_stay_out_of_the_workspace_and_names_that_look_secret_start_secret() {
    let home = std::env::temp_dir().join(format!("arc-workspace-secrets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let root = home.join("Shop");
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    unsafe { std::env::set_var("ARC_HOME", &home) };
    let pointer = serde_json::json!({ "active_workspace": { "path": root.to_string_lossy() } });
    std::fs::write(home.join("config").join("workspace.json"), pointer.to_string()).unwrap();
    fs::env::init_workspace(&root.to_string_lossy()).unwrap();
    let file = root.join(".arc").join("environments.json");

    fs::env::set_workspace_variables(&[
        Variable::new("host", "shop.test"),
        Variable::new("api_key", "k-123").tagged("production"),
        Variable::new("user", "ada").tagged("production").hidden(),
    ])
    .unwrap();

    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("shop.test"));
    assert!(!written.contains("k-123"));
    assert!(!written.contains("ada"));
    let read = fs::env::workspace_variables();
    let api_key = read.iter().find(|variable| variable.key == "api_key").unwrap();
    assert!(api_key.secret);
    assert_eq!(api_key.value, "k-123");
    assert_eq!(fs::env::rows("production").len(), 2);

    let mut plain = read.clone();
    plain.iter_mut().find(|variable| variable.key == "api_key").unwrap().secret = false;
    fs::env::set_workspace_variables(&plain).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("k-123"));
    assert!(!fs::env::rows("production").iter().any(|variable| variable.key == "api_key" && variable.secret));

    fs::env::set_workspace_variables(&read).unwrap();
    fs::env::clone("production", "staging").unwrap();
    let staging = fs::env::rows("staging");
    let user = staging.iter().find(|variable| variable.key == "user").unwrap();
    assert!(user.secret);
    assert_eq!(user.value, "ada");

    fs::env::rename("staging", "qa").unwrap();
    assert_eq!(fs::env::rows("qa").iter().find(|variable| variable.key == "user").unwrap().value, "ada");
    fs::env::delete("qa").unwrap();
    assert!(fs::env::rows("qa").is_empty());
    assert!(!fs::env::names().contains(&"qa".to_string()));

    let _ = std::fs::remove_dir_all(&home);
}
