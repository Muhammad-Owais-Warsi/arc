#![allow(dead_code)]

#[path = "."]
mod update {
    #[path = "../src/update/feed.rs"]
    pub mod feed;
    #[path = "../src/update/handover.rs"]
    pub mod handover;
    #[path = "../src/update/signature.rs"]
    pub mod signature;
    #[path = "../src/update/disk_image.rs"]
    pub mod disk_image;
    #[path = "../src/update/swap.rs"]
    pub mod swap;
    #[path = "../src/update/version.rs"]
    pub mod version;
}

#[path = "../src/http/download.rs"]
mod download;

use std::fs;
use std::path::PathBuf;

use update::feed::Feed;
use update::handover;
use update::swap;
use update::version::Version;

const FEED: &str = r#"{
    "releases": [
        {
            "version": "0.2.0",
            "date": "2026-12-01",
            "fixed": ["A fix"],
            "downloads": { "windows-x86_64": { "url": "https://x.dev/2", "sha256": "two" } }
        },
        {
            "version": "0.10.0",
            "date": "2026-12-20",
            "new": ["A feature"],
            "fixed": ["Another fix"],
            "downloads": { "macos-aarch64": { "url": "https://x.dev/10", "sha256": "ten" } }
        },
        { "version": "0.1.0", "date": "2026-11-01", "surprise": true }
    ]
}"#;

fn version(text: &str) -> Version {
    text.parse().unwrap()
}

fn feed() -> Feed {
    Feed::parse(FEED).unwrap()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("arc-update-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn versions_compare_by_number() {
    assert!(version("0.10.0") > version("0.9.9"));
    assert!(version("1.0.0") > version("0.99.99"));
    assert_eq!(version("v0.2.0"), version("0.2.0"));
    assert_eq!(version("0.2.0").to_string(), "0.2.0");
}

#[test]
fn unreadable_versions_are_refused() {
    for text in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta"] {
        assert!(text.parse::<Version>().is_err(), "{text}");
    }
}

#[test]
fn releases_are_listed_newest_first() {
    let shown: Vec<String> = feed()
        .releases()
        .iter()
        .map(|release| release.version.to_string())
        .collect();
    assert_eq!(shown, ["0.10.0", "0.2.0", "0.1.0"]);
}

#[test]
fn the_update_is_the_newest_one_for_this_computer() {
    let mac = feed().update_for("macos-aarch64", version("0.1.0")).unwrap();
    assert_eq!(mac.version, version("0.10.0"));
    let windows = feed().update_for("windows-x86_64", version("0.1.0")).unwrap();
    assert_eq!(windows.version, version("0.2.0"));
    assert_eq!(windows.package.sha256, "two");
}

#[test]
fn nothing_older_or_equal_is_offered() {
    assert_eq!(feed().update_for("windows-x86_64", version("0.2.0")), None);
    assert_eq!(feed().update_for("macos-aarch64", version("1.0.0")), None);
    assert_eq!(feed().update_for("linux-x86_64", version("0.1.0")), None);
}

#[test]
fn empty_groups_of_notes_are_skipped() {
    let feed = feed();
    let headings: Vec<&str> = feed.releases()[1].notes().map(|(heading, _)| heading).collect();
    assert_eq!(headings, ["Fixed"]);
    assert_eq!(feed.releases()[2].notes().count(), 0);
}

#[test]
fn swapping_keeps_the_old_program_until_it_is_cleared() {
    let folder = folder("swap");
    let (program, fresh) = (folder.join("arc.exe"), folder.join("fresh.exe"));
    fs::write(&program, "old").unwrap();
    fs::write(&fresh, "new").unwrap();
    swap::stage(&program, &fresh).unwrap();
    assert_eq!(fs::read_to_string(&program).unwrap(), "old");
    swap::replace(&program).unwrap();
    assert_eq!(fs::read_to_string(&program).unwrap(), "new");
    assert!(!swap::staged(&program).exists());
    assert_eq!(fs::read_to_string(folder.join("arc.exe.old")).unwrap(), "old");
    swap::clear_previous(&program).unwrap();
    swap::clear_previous(&program).unwrap();
    assert!(!folder.join("arc.exe.old").exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_failed_swap_leaves_the_program_alone() {
    let folder = folder("failed-swap");
    let program = folder.join("arc.exe");
    fs::write(&program, "old").unwrap();
    assert!(swap::replace(&program).is_err());
    assert_eq!(fs::read_to_string(&program).unwrap(), "old");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_version_that_will_not_open_is_swapped_back() {
    let folder = folder("undo-swap");
    let (program, fresh) = (folder.join("arc.exe"), folder.join("fresh.exe"));
    fs::write(&program, "old").unwrap();
    fs::write(&fresh, "new").unwrap();
    swap::stage(&program, &fresh).unwrap();
    swap::replace(&program).unwrap();
    swap::undo(&program).unwrap();
    assert_eq!(fs::read_to_string(&program).unwrap(), "old");
    assert!(!swap::was_replaced(&program));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn nothing_is_undone_without_an_old_version() {
    let folder = folder("no-undo");
    let program = folder.join("arc.exe");
    fs::write(&program, "current").unwrap();
    assert!(swap::undo(&program).is_err());
    assert_eq!(fs::read_to_string(&program).unwrap(), "current");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_staged_version_can_be_cleared() {
    let folder = folder("clear-staged");
    let (program, fresh) = (folder.join("arc.exe"), folder.join("fresh.exe"));
    fs::write(&program, "old").unwrap();
    fs::write(&fresh, "new").unwrap();
    swap::stage(&program, &fresh).unwrap();
    swap::clear_staged(&program).unwrap();
    swap::clear_staged(&program).unwrap();
    assert!(!swap::staged(&program).exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_new_version_finds_where_to_say_it_is_ready() {
    let args = |list: &[&str]| list.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
    assert_eq!(
        handover::ready_file(args(&["arc", "--arc-ready-file", "ready-1"])),
        Some(PathBuf::from("ready-1"))
    );
    assert_eq!(handover::ready_file(args(&["arc"])), None);
    assert_eq!(handover::ready_file(args(&["arc", "--arc-ready-file"])), None);
    assert_eq!(handover::ready_file(args(&["--arc-ready-file", "x"])), None);
}

#[test]
fn checksums_tell_a_damaged_file_apart() {
    let folder = folder("checksum");
    let file = folder.join("arc.exe");
    fs::write(&file, "abc").unwrap();
    let right = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(download::matches_checksum(&file, right));
    assert!(download::matches_checksum(&file, &right.to_uppercase()));
    assert!(!download::matches_checksum(&file, "ba78"));
    assert!(!download::matches_checksum(&folder.join("missing"), right));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_newest_release_notes_are_for_this_version() {
    let releases = include_str!("../releases.json");
    let feed = Feed::parse(&format!(r#"{{"releases":{releases}}}"#)).unwrap();
    let newest = &feed.releases()[0];
    assert_eq!(newest.version, env!("CARGO_PKG_VERSION").parse().unwrap());
    assert!(newest.notes().next().is_some());
}

#[test]
fn release_notes_credit_contributors() {
    let feed = Feed::parse(
        r#"{"releases":[{"version":"0.2.0","date":"2027-01-05","fixed":["A fix (#7, thanks @alice)"],"thanks":["alice"]}]}"#,
    )
    .unwrap();
    assert_eq!(feed.releases()[0].thanks, ["alice"]);
}

#[test]
fn release_notes_without_credits_still_read() {
    let feed = Feed::parse(r#"{"releases":[{"version":"0.2.0","date":"2027-01-05","new":["A thing"]}]}"#).unwrap();
    assert!(feed.releases()[0].thanks.is_empty());
}

#[test]
fn unreleased_notes_read_like_a_release() {
    let unreleased = include_str!("../unreleased.json");
    let fields = unreleased.trim().trim_start_matches('{');
    let release = format!(r#"{{"releases":[{{"version":"9.9.9","date":"2027-01-05",{fields}]}}"#);
    assert!(Feed::parse(&release).is_ok());
}

mod signed_updates {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    use super::update::signature::is_signed_by;

    const LIST: &[u8] = br#"{"releases":[{"version":"0.2.0"}]}"#;

    fn key_pair() -> Ed25519KeyPair {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap()
    }

    fn public_key(pair: &Ed25519KeyPair) -> String {
        STANDARD.encode(pair.public_key().as_ref())
    }

    fn signature(pair: &Ed25519KeyPair, text: &[u8]) -> String {
        STANDARD.encode(pair.sign(text).as_ref())
    }

    #[test]
    fn a_list_signed_by_the_key_is_accepted() {
        let pair = key_pair();
        let signed = format!("{}\n", signature(&pair, LIST));
        assert!(is_signed_by(&public_key(&pair), LIST, &signed));
    }

    #[test]
    fn a_changed_list_is_refused() {
        let pair = key_pair();
        let changed = br#"{"releases":[{"version":"9.9.9"}]}"#;
        assert!(!is_signed_by(&public_key(&pair), changed, &signature(&pair, LIST)));
    }

    #[test]
    fn a_list_signed_by_another_key_is_refused() {
        let (ours, theirs) = (key_pair(), key_pair());
        assert!(!is_signed_by(&public_key(&ours), LIST, &signature(&theirs, LIST)));
    }

    #[test]
    fn a_missing_or_garbled_signature_is_refused() {
        let key = public_key(&key_pair());
        assert!(!is_signed_by(&key, LIST, ""));
        assert!(!is_signed_by(&key, LIST, "not a signature"));
        assert!(!is_signed_by("not a key", LIST, "AAAA"));
    }

    #[test]
    fn arc_ships_a_valid_public_key() {
        let key = include_str!("../assets/update/arc-updates.pub");
        let bytes = STANDARD.decode(key.trim()).expect("the public key is base64");
        assert_eq!(bytes.len(), 32);
    }
}

#[test]
fn a_mac_program_is_installed_as_its_whole_app() {
    let program = PathBuf::from("/Applications/Arc API Client.app/Contents/MacOS/arc");
    assert_eq!(swap::bundle_of(&program), Some(PathBuf::from("/Applications/Arc API Client.app")));
    assert_eq!(swap::installed(&PathBuf::from("/usr/bin/arc")), PathBuf::from("/usr/bin/arc"));
    assert_eq!(swap::bundle_of(&PathBuf::from("/Apps/Arc/Contents/MacOS/arc")), None);
    assert_eq!(
        swap::staged_program(&program),
        PathBuf::from("/Applications/Arc API Client.app.new/Contents/MacOS/arc")
    );
}

fn fake_app(app: &std::path::Path, program: &str, version: &str) {
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::write(app.join("Contents/MacOS/arc"), program).unwrap();
    fs::write(app.join("Contents/Info.plist"), version).unwrap();
}

#[test]
fn the_whole_app_is_swapped_and_can_be_swapped_back() {
    let folder = folder("app-swap");
    let app = folder.join("Arc API Client.app");
    let program = app.join("Contents/MacOS/arc");
    fake_app(&app, "old", "0.1.0");
    fake_app(&swap::staged(&program), "new", "0.2.0");
    swap::replace(&program).unwrap();
    assert_eq!(fs::read_to_string(&program).unwrap(), "new");
    assert_eq!(fs::read_to_string(app.join("Contents/Info.plist")).unwrap(), "0.2.0");
    assert!(!swap::staged(&program).exists());
    swap::undo(&program).unwrap();
    assert_eq!(fs::read_to_string(&program).unwrap(), "old");
    assert_eq!(fs::read_to_string(app.join("Contents/Info.plist")).unwrap(), "0.1.0");
    assert!(!swap::was_replaced(&program));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_app_without_a_program_inside_is_not_swapped_in() {
    let folder = folder("empty-app");
    let app = folder.join("Arc API Client.app");
    let program = app.join("Contents/MacOS/arc");
    fake_app(&app, "old", "0.1.0");
    fs::create_dir_all(swap::staged(&program).join("Contents")).unwrap();
    assert!(swap::replace(&program).is_err());
    assert_eq!(fs::read_to_string(&program).unwrap(), "old");
    swap::clear_staged(&program).unwrap();
    assert!(!swap::staged(&program).exists());
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn the_app_is_replaced_from_a_real_disk_image() {
    let Ok(image) = std::env::var("ARC_TEST_DISK_IMAGE") else {
        return;
    };
    let version = std::env::var("ARC_TEST_VERSION").unwrap();
    let folder = folder("disk-image");
    let app = folder.join("Arc API Client.app");
    let program = app.join("Contents/MacOS/arc");
    fake_app(&app, "old", "0.0.0");
    let staged = swap::stage(&program, std::path::Path::new(&image)).unwrap();
    assert!(handover::check_run(&staged));
    swap::replace(&program).unwrap();
    let plist = fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
    assert!(plist.contains(&format!("<string>{version}</string>")));
    let verified = std::process::Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&app)
        .status()
        .unwrap();
    assert!(verified.success());
    fs::remove_dir_all(folder).unwrap();
}
