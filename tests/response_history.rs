#[path = "."]
mod fs {
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
    #[path = "../src/fs/folders.rs"]
    pub mod folders;
    #[path = "../src/fs/history.rs"]
    pub mod history;
    #[path = "../src/fs/shelf.rs"]
    pub mod shelf;
    #[path = "../src/fs/secrets.rs"]
    pub mod secrets;
    #[path = "../src/fs/variable.rs"]
    pub mod variable;
    #[path = "../src/fs/vault.rs"]
    pub mod vault;
}

use fs::history::{self, Saved, Summary};
use fs::shelf;

fn answer(status: u16, sent_at: i64, body: &str) -> Saved {
    Saved {
        summary: Summary {
            sent_at,
            environment: "Prod".into(),
            status_code: status,
            status_text: "OK".into(),
            duration_us: 42_000,
            size: body.len(),
            ..Summary::default()
        },
        content_type: "application/json".into(),
        headers: vec![("content-type".into(), "application/json".into())],
        body: body.into(),
        ..Saved::default()
    }
}

#[test]
fn responses_are_kept_encrypted_newest_first_and_follow_moves() {
    let home = std::env::temp_dir().join(format!("arc-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    unsafe { std::env::set_var("ARC_HOME", &home) };
    let request = home.join("Shop").join("Users").join("Get user.json");

    assert!(history::list(&request).is_empty());
    history::add(&request, answer(200, 1_000, r#"{"name":"ada"}"#), 3);
    history::add(&request, answer(404, 1_000, r#"{"error":"gone"}"#), 3);
    let kept = history::add(&request, answer(500, 3_000, "boom"), 3);
    assert_eq!(kept.iter().map(|entry| entry.status_code).collect::<Vec<_>>(), [500, 404, 200]);
    assert_eq!(kept[1].id, 1_001);

    let newest = history::latest(&request).unwrap();
    assert_eq!(newest.body, "boom");
    assert_eq!(history::load(&request, kept[2].id).unwrap().body, r#"{"name":"ada"}"#);
    let stored: Vec<u8> = walk(&home.join("local").join("history"));
    assert!(!String::from_utf8_lossy(&stored).contains("ada"));

    let kept = history::add(&request, answer(201, 4_000, "made"), 3);
    assert_eq!(kept.len(), 3);
    assert!(history::load(&request, 1_000).is_none());

    let big = "x".repeat(history::LARGEST_KEPT_BODY + 10);
    history::add(&request, answer(200, 5_000, &big), 3);
    let cut = history::latest(&request).unwrap();
    assert!(cut.summary.cut);
    assert_eq!(cut.body.len(), history::LARGEST_KEPT_BODY);

    shelf::moved(&home.join("Shop").join("Users"), &home.join("Shop").join("People"));
    let moved = home.join("Shop").join("People").join("Get user.json");
    assert!(history::list(&request).is_empty());
    assert_eq!(history::list(&moved).len(), 3);

    assert!(history::add(&moved, answer(200, 6_000, "off"), 0).len() == 3);
    history::clear(&moved);
    assert!(history::list(&moved).is_empty());

    let _ = std::fs::remove_dir_all(&home);
}

fn walk(dir: &std::path::Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            bytes.extend(walk(&path));
        } else {
            bytes.extend(std::fs::read(path).unwrap_or_default());
        }
    }
    bytes
}
