#[path = "."]
mod fs {
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
}

use fs::variable::Variable;

#[test]
fn secret_values_stay_on_this_computer_and_follow_moves() {
    let home = std::env::temp_dir().join(format!("arc-secrets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    unsafe { std::env::set_var("ARC_HOME", &home) };
    let request = home.join("Shop").join("Login.json");
    let rows = vec![
        Variable::new("token", "s3cret").tagged("Prod").hidden(),
        Variable::new("user", "ada"),
    ];

    let written = fs::secrets::keep(&request, &rows);
    assert_eq!(written[0].value, "");
    assert!(written[0].secret);
    assert_eq!(written[1].value, "ada");
    let stored = std::fs::read_to_string(home.join("local").join("secrets.json")).unwrap();
    assert!(stored.contains("s3cret"));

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

    let _ = std::fs::remove_dir_all(&home);
}
