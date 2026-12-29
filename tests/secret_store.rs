#[path = "."]
mod fs {
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
}

use fs::variable::Variable;

#[test]
fn secret_values_are_encrypted_on_this_computer_and_follow_moves() {
    let home = std::env::temp_dir().join(format!("arc-secrets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    unsafe { std::env::set_var("ARC_HOME", &home) };
    let request = home.join("Shop").join("Login.json");
    let rows = vec![
        Variable::new("token", "s3cret").tagged("Prod").hidden(),
        Variable::new("user", "ada"),
    ];

    let local = home.join("local");
    std::fs::create_dir_all(&local).unwrap();
    let place = fs::secrets::place_of(&request);
    let older = serde_json::json!({ format!("{place}\u{1f}Prod\u{1f}token"): "old" }).to_string();
    std::fs::write(local.join("secrets.json"), older).unwrap();
    let mut from_older = vec![Variable::new("token", "").tagged("Prod").hidden()];
    fs::secrets::fill(&request, &mut from_older);
    assert_eq!(from_older[0].value, "old");

    let written = fs::secrets::keep(&request, &rows);
    assert_eq!(written[0].value, "");
    assert!(written[0].secret);
    assert_eq!(written[1].value, "ada");
    assert!(!local.join("secrets.json").exists());
    let stored = std::fs::read(local.join("secrets.bin")).unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains("s3cret"));
    let key = std::fs::read(local.join("secrets.key")).unwrap();
    assert_ne!(key.len(), 32);

    let mut read = written.clone();
    fs::secrets::fill(&request, &mut read);
    assert_eq!(read, rows);

    let moved = home.join("Store").join("Login.json");
    fs::secrets::moved(&home.join("Shop"), &home.join("Store"));
    let mut after_move = written.clone();
    fs::secrets::fill(&moved, &mut after_move);
    assert_eq!(after_move[0].value, "s3cret");

    fs::secrets::keep(&moved, &[Variable::new("user", "ada")]);
    let mut gone = written.clone();
    fs::secrets::fill(&moved, &mut gone);
    assert_eq!(gone[0].value, "");

    std::fs::write(local.join("secrets.bin"), b"not sealed").unwrap();
    let mut unreadable = written.clone();
    fs::secrets::fill(&moved, &mut unreadable);
    assert_eq!(unreadable[0].value, "");
    assert!(!local.join("secrets.unreadable.bin").exists());
    fs::secrets::keep(&moved, &rows);
    assert_eq!(std::fs::read(local.join("secrets.unreadable.bin")).unwrap(), b"not sealed");
    let mut again = written.clone();
    fs::secrets::fill(&moved, &mut again);
    assert_eq!(again[0].value, "s3cret");

    let _ = std::fs::remove_dir_all(&home);
}
