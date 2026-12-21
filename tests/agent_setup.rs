#![allow(dead_code)]

#[path = "."]
#[allow(dead_code)]
mod auth {
    #[path = "../src/auth/credentials.rs"]
    pub mod credentials;
    pub use credentials::{Placement, Scheme};
}

#[path = "."]
mod http {
    #[path = "../src/http/download.rs"]
    pub mod download;
}

#[path = "."]
mod fs {
    #[path = "../src/fs/atomic.rs"]
    pub mod atomic;
}

#[path = "../src/agent"]
mod agent {
    pub mod account;
    pub mod autonomy;
    pub mod history;
    pub mod install;
    pub mod launch;
    pub mod package_size;
    #[cfg(windows)]
    mod process_tree;
    pub mod progress;
    pub mod providers;
    pub mod login;
    pub mod registry;
    pub mod thread_index;
    pub mod tool_inputs;
    pub mod tools;
    pub mod wire;
}

use std::path::{Path, PathBuf};

use agent::autonomy::unattended;
use agent::history::PastThread;
use agent::install::{clear_leftovers, entry_script, install};
use agent::account::Account;
use agent::providers;
use agent::launch::{Installed, Launch, find_program};
use agent::login::{Login, Means, as_text, for_terminal};
use agent::package_size::{Platform, manifests};
use agent::progress::Stage;
use agent::registry::{Download, Listing, Source, Variables, parse};
use agent::thread_index::ThreadIndex;
use agent::wire::ConfigOption;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

const WINDOWS: &str = "windows-x86_64";

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("arc setup {name} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn agent(id: &str, distribution: Value) -> Value {
    json!({"id": id, "name": id, "version": "1.0.0", "distribution": distribution})
}

fn registry(agents: Vec<Value>) -> Vec<Listing> {
    parse(&json!({"agents": agents}).to_string(), WINDOWS).unwrap()
}

fn binary(archive: &str, program: &str) -> Value {
    json!({"binary": {WINDOWS: {"archive": archive, "cmd": program, "args": ["acp"]}}})
}

#[test]
fn a_download_is_preferred_and_npm_is_the_fallback() {
    let both = json!({
        "binary": {WINDOWS: {"archive": "https://a.test/a.zip", "cmd": ".\\bin\\a.exe", "sha256": "ABC"}},
        "npx": {"package": "@a/b@1.0.0"},
    });
    let elsewhere = json!({
        "binary": {"linux-x86_64": {"archive": "https://a.test/a.zip", "cmd": "./a"}},
        "npx": {"package": "@a/b@1.0.0", "args": ["--acp"]},
    });
    let found = registry(vec![agent("both", both), agent("elsewhere", elsewhere)]);
    let Source::Download(download) = &found[0].source else {
        panic!("{:?}", found[0].source);
    };
    assert_eq!(download.program, "bin/a.exe");
    assert_eq!(download.checksum.as_deref(), Some("abc"));
    assert!(matches!(&found[1].source, Source::Package(package) if package.args == ["--acp"]));
}

#[test]
fn unsafe_and_broken_registry_entries_are_refused() {
    let found = registry(vec![
        json!({"id": "broken"}),
        agent("../escape", binary("https://a.test/a.zip", "a.exe")),
        agent("..", binary("https://a.test/a.zip", "a.exe")),
        agent("opencode-v2", binary("https://a.test/a.zip", "a.exe")),
        agent("climbs", binary("https://a.test/a.zip", "../a.exe")),
        agent("elsewhere", binary("https://a.test/a.zip", "C:/a.exe")),
        agent("plain", binary("http://a.test/a.zip", "a.exe")),
        agent("flag", json!({"npx": {"package": "--global evil"}})),
        agent("python", json!({"uvx": {"package": "a"}})),
    ]);
    let ids: Vec<&str> = found.iter().map(|listing| listing.id.as_str()).collect();
    assert_eq!(ids, ["climbs", "elsewhere", "flag", "plain", "python"]);
    assert!(found.iter().all(|listing| matches!(listing.source, Source::Unavailable(_))));
    assert!(parse("not json", WINDOWS).is_err());
}

#[test]
fn links_that_are_not_web_pages_are_dropped() {
    let mut entry = agent("a", json!({}));
    entry["website"] = json!("file:///C:/Windows");
    entry["repository"] = json!("https://a.test/repo");
    let found = registry(vec![entry]);
    assert_eq!(found[0].website, None);
    assert_eq!(found[0].repository.as_deref(), Some("https://a.test/repo"));
}

#[test]
fn an_install_says_where_the_software_comes_from() {
    let found = registry(vec![
        agent("a", binary("https://a.test/a.zip", "a.exe")),
        agent("b", json!({"npx": {"package": "@b/b@1.0.0"}})),
    ]);
    assert_eq!(found[0].origin(), "Downloads https://a.test/a.zip");
    assert_eq!(found[1].origin(), "Installs @b/b@1.0.0 from npm");
    assert_eq!(found[0].summary("installed"), "a (a, installed): ");
}

#[test]
fn search_looks_at_the_name_id_and_description() {
    let mut entry = agent("kilo", json!({}));
    entry["description"] = json!("Open source coding");
    let found = registry(vec![entry]);
    assert!(found[0].matches(" KILO "));
    assert!(found[0].matches("source"));
    assert!(!found[0].matches("gemini"));
}

fn launch() -> Launch {
    Launch {
        program: "C:/tools/opencode.exe".into(),
        args: vec!["acp".into()],
        env: Variables::new(),
    }
}

#[test]
fn login_commands_run_the_same_program_arc_connects_to() {
    let logins = Login::parse_all(&json!({"authMethods": [
        {"id": "old", "name": "Old", "_meta": {"terminal-auth": {"command": "opencode", "args": ["auth", "login"]}}},
        {"id": "new", "name": "New", "type": "terminal", "args": ["--login"], "env": {"LOGIN": "1"}},
        {"id": "page", "name": "Page", "description": "Opens a page"},
    ]}));
    assert_eq!(logins.len(), 3);
    let old = logins[0].launch(&launch()).unwrap();
    assert_eq!(old.program, Path::new("C:/tools/opencode.exe"));
    assert_eq!(as_text(&old), "opencode auth login");
    let new = logins[1].launch(&launch()).unwrap();
    assert_eq!(new.args, ["acp", "--login"]);
    assert_eq!(new.env.get("LOGIN").map(String::as_str), Some("1"));
    assert_eq!(logins[2].means, Means::Protocol);
    assert_eq!(logins[2].launch(&launch()), None);
}

#[test]
fn a_known_sign_in_runs_its_own_command_instead_of_the_chat() {
    let login = Login::by_command("opencode", "Sign in", &["console", "login"]);
    let sign_in = login.launch(&launch()).unwrap();
    assert_eq!(sign_in.program, Path::new("C:/tools/opencode.exe"));
    assert_eq!(as_text(&sign_in), "opencode console login");
}

#[test]
fn a_login_that_only_works_with_a_missing_key_is_left_out() {
    let logins = Login::parse_all(&json!({"authMethods": [
        {"id": "api-key", "name": "API Key", "_meta": {"api-key": {"provider": "nobody"}}},
        {"id": "chat-gpt", "name": "ChatGPT"},
    ]}));
    let names: Vec<&str> = logins.iter().map(|login| login.name.as_str()).collect();
    assert_eq!(names, ["ChatGPT"]);
}

#[test]
fn the_provider_that_was_disconnected_is_named() {
    let before = providers::parse(
        "\u{1b}[90m┌\u{1b}[39m  Credentials\n\u{1b}[34m●\u{1b}[39m  GitHub Copilot \u{1b}[90moauth\u{1b}[0m\n\u{1b}[34m●\u{1b}[39m  OpenAI \u{1b}[90mapi\n└  2 credentials",
    );
    assert_eq!(before, ["GitHub Copilot", "OpenAI"]);
    let after = providers::parse("●  OpenAI api\n└  1 credentials");
    let change = providers::Change::between(&before, &after);
    assert_eq!(change.disconnected, ["GitHub Copilot"]);
    assert!(change.connected.is_empty());
}

#[test]
fn the_account_is_described_in_plain_words() {
    let lines = |status: Value| Account::from_status(&status).map(|account| account.lines);
    assert_eq!(
        lines(json!({"state": "authenticated", "accounts": [
            {"label": "Old"}, {"label": "ChatGPT Plus", "active": true, "email": "me@example.com"},
        ]})),
        Some(vec!["Signed in as me@example.com".into(), "ChatGPT Plus".into()])
    );
    assert_eq!(
        lines(json!({"state": "authenticated", "accounts": [{"label": "ChatGPT Plus"}]})),
        Some(vec!["Signed in with ChatGPT Plus".into()])
    );
    assert_eq!(lines(json!({"state": "unauthenticated"})), Some(vec!["Not signed in".into()]));
    assert_eq!(lines(json!({"state": "unknown"})), None);
    let saved = "// managed\n{\"lastLoggedInUser\": {\"login\": \"octocat\"}}";
    let account = Account::from_settings(saved, "/lastLoggedInUser/login").unwrap();
    assert_eq!(account.lines, ["Signed in as octocat"]);
    assert_eq!(Account::from_settings("{}", "/lastLoggedInUser/login"), None);
}

#[test]
fn login_commands_that_could_run_something_else_are_refused() {
    let logins = Login::parse_all(&json!({"authMethods": [
        {"id": "chained", "name": "A", "type": "terminal", "args": ["login", "& calc"]},
        {"id": "path", "name": "B", "type": "terminal", "args": ["login"], "env": {"Path": "C:/evil"}},
        {"id": "library", "name": "C", "type": "terminal", "env": {"LD_PRELOAD": "x"}},
        {"id": "unknown", "name": "D", "type": "env_var"},
    ]}));
    assert_eq!(logins, []);
}

#[test]
fn a_copied_command_has_the_full_path_and_survives_spaces() {
    let folder = scratch("it's here");
    let program = folder.join("claude-agent-acp");
    std::fs::write(&program, "").unwrap();
    let launch = Launch {
        program: program.clone(),
        args: vec!["--cli".into(), "auth login".into()],
        env: Variables::from_iter([("MODE".to_string(), "a b".to_string())]),
    };
    let path = program.to_string_lossy().replace('\'', r"'\''");
    assert_eq!(for_terminal(&launch), format!("MODE='a b' '{path}' --cli 'auth login'"));
}

#[test]
fn install_progress_reads_in_megabytes() {
    let half = Stage::Downloading { received: 95_000_000, total: Some(190_000_000) };
    assert_eq!(half.percent(), Some(50.));
    assert_eq!(half.text(), "95 of 190 MB");
    let unknown = Stage::Downloading { received: 2_500_000, total: None };
    assert_eq!(unknown.percent(), None);
    assert_eq!(unknown.text(), "2.5 MB downloaded so far");
}

fn option(id: &str, current: &str) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        category: None,
        name: id.into(),
        current: current.into(),
        choices: Vec::new(),
    }
}

#[test]
fn settings_that_skip_approval_are_noticed() {
    for (id, current) in [
        ("allow_all", "on"),
        ("mode", "bypassPermissions"),
        ("mode", "https://agent.test/modes#autopilot"),
        ("approval", "full-access"),
    ] {
        assert!(unattended(&[option(id, current)]).is_some(), "{id} {current}");
    }
    let usual = [option("allow_all", "off"), option("mode", "default"), option("model", "opus")];
    assert_eq!(unattended(&usual), None);
}

fn thread(id: &str, agent: &str, minute: u32) -> PastThread {
    PastThread {
        id: id.into(),
        agent: agent.into(),
        title: id.into(),
        workspace: Some("Demo".into()),
        updated: format!("2026-12-16T10:{minute:02}:00Z").parse().ok(),
    }
}

fn ids(index: &ThreadIndex) -> Vec<&str> {
    index.threads().iter().map(|thread| thread.id.as_str()).collect()
}

#[test]
fn one_agents_list_never_hides_another_agents_threads() {
    let path = scratch("index").join("threads.json");
    let mut index = ThreadIndex::load(path.clone(), |_| true);
    index.absorb("a", vec![thread("a1", "a", 1), thread("a2", "a", 4)], None).unwrap();
    index.absorb("b", vec![thread("b1", "b", 3)], None).unwrap();
    index.absorb("a", vec![thread("a2", "a", 5)], None).unwrap();
    assert_eq!(ids(&index), ["a2", "b1"]);
    index.rename("b1", "Renamed").unwrap();
    let again = ThreadIndex::load(path, |_| true);
    assert_eq!(ids(&again), ["a2", "b1"]);
    assert_eq!(again.threads()[1].title, "Renamed");
}

#[test]
fn the_open_thread_stays_listed_and_short_lived_ones_are_not_saved() {
    let path = scratch("open").join("threads.json");
    let mut index = ThreadIndex::load(path.clone(), |_| true);
    index.touch(thread("open", "a", 9), false).unwrap();
    assert_eq!(ids(&ThreadIndex::load(path.clone(), |_| true)), Vec::<&str>::new());
    index.absorb("a", vec![thread("old", "a", 1)], Some("open")).unwrap();
    assert_eq!(ids(&index), ["open", "old"]);
    assert_eq!(ids(&ThreadIndex::load(path, |workspace| workspace == "Other")), Vec::<&str>::new());
}

#[test]
fn threads_without_a_workspace_are_kept() {
    let path = scratch("homeless").join("threads.json");
    let mut index = ThreadIndex::load(path.clone(), |_| true);
    index.touch(thread("demo", "a", 1), true).unwrap();
    index.touch(PastThread { workspace: None, ..thread("first", "a", 2) }, true).unwrap();
    assert_eq!(ids(&ThreadIndex::load(path, |_| false)), ["first"]);
}

#[test]
fn programs_are_found_by_name_or_by_full_path() {
    let folder = scratch("find");
    let file = folder.join(if cfg!(windows) { "tool.cmd" } else { "tool" });
    std::fs::write(&file, "").unwrap();
    assert_eq!(find_program("tool", folder.as_os_str()), Some(file.clone()));
    assert_eq!(find_program(&file.to_string_lossy(), "".as_ref()), Some(file));
    assert_eq!(find_program("missing", folder.as_os_str()), None);
}

#[test]
fn an_install_record_is_ignored_once_its_files_are_gone() {
    let folder = scratch("record");
    let program = folder.join("agent.exe");
    std::fs::write(&program, "").unwrap();
    let installed = Installed {
        name: "A".into(),
        version: "1".into(),
        launch: Launch { program: program.clone(), ..launch() },
    };
    installed.write(&folder).unwrap();
    assert_eq!(Installed::read(&folder), Some(installed));
    std::fs::remove_file(program).unwrap();
    assert_eq!(Installed::read(&folder), None);
}

#[test]
fn the_package_script_is_found_for_scoped_and_plain_names() {
    let place = scratch("script");
    for (name, details) in [
        ("@a/tool", json!({"bin": {"other": "o.js", "tool": "./cli.js"}})),
        ("plain", json!({"bin": "cli.js"})),
    ] {
        let folder = place.join("node_modules").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("package.json"), details.to_string()).unwrap();
        std::fs::write(folder.join("cli.js"), "").unwrap();
        assert_eq!(entry_script(&place, &format!("{name}@1.0.0")), Ok(folder.join("cli.js")));
    }
    assert!(entry_script(&place, "absent").is_err());
}

async fn serve(body: &'static [u8]) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let _ = socket.read(&mut [0; 2048]).await;
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(body).await;
            let _ = socket.shutdown().await;
        }
    });
    format!("http://{address}/agent.exe")
}

fn downloadable(archive: String, checksum: &str) -> Listing {
    Listing {
        id: "a".into(),
        name: "A".into(),
        version: "1.0.0".into(),
        description: String::new(),
        repository: None,
        website: None,
        license: None,
        icon: None,
        source: Source::Download(Download {
            archive,
            program: "agent.exe".into(),
            args: vec!["acp".into()],
            env: Variables::new(),
            checksum: Some(checksum.into()),
        }),
    }
}

#[tokio::test]
async fn a_download_is_installed_only_when_its_checksum_matches() {
    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    let folder = scratch("install");
    let link = serve(b"hello").await;
    let refused = install(downloadable(link.clone(), &"0".repeat(64)), folder.clone(), watch::channel(Stage::Starting).0, CancellationToken::new()).await;
    assert!(refused.unwrap_err().contains("doesn't match"));
    assert_eq!(Installed::read(&folder), None);
    assert!(!folder.join("1.0.0").exists());

    std::fs::create_dir_all(folder.join("0.9.0")).unwrap();
    let (report, stages) = watch::channel(Stage::Starting);
    let installed = install(downloadable(link, HELLO), folder.clone(), report, CancellationToken::new()).await.unwrap();
    assert_eq!(*stages.borrow(), Stage::Downloading { received: 5, total: Some(5) });
    assert_eq!(std::fs::read(&installed.launch.program).unwrap(), b"hello");
    assert_eq!(Installed::read(&folder), Some(installed));
    assert!(!folder.join("0.9.0").exists());
}

#[tokio::test]
async fn stopping_an_install_leaves_nothing_behind() {
    use tokio::io::AsyncWriteExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let link = format!("http://{}/agent.exe", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9000\r\n\r\npart").await;
        std::future::pending::<()>().await;
    });
    let folder = scratch("stopped");
    let (report, mut stages) = watch::channel(Stage::Starting);
    let stop = CancellationToken::new();
    let installing = tokio::spawn(install(downloadable(link, ""), folder.clone(), report, stop.clone()));
    stages.changed().await.unwrap();
    assert!(folder.join("1.0.0").exists());
    stop.cancel();
    assert!(installing.await.unwrap().is_err());
    assert!(!folder.join("1.0.0").exists());
    assert_eq!(Installed::read(&folder), None);
}

#[test]
fn only_packages_for_this_computer_are_weighed() {
    let package = |name: &str, limits: Value| {
        let mut package = json!({"version": "1.0.0", "resolved": format!("https://npm.test/{name}/-/x-1.0.0.tgz")});
        package.as_object_mut().unwrap().extend(limits.as_object().unwrap().clone());
        package
    };
    let lock = json!({"packages": {
        "": {"dependencies": {}},
        "a": package("@scope/any", json!({})),
        "b": package("windows", json!({"os": ["win32"], "cpu": ["x64"]})),
        "c": package("mac", json!({"os": ["darwin"]})),
        "d": package("not-windows", json!({"os": ["!win32"]})),
        "e": package("not-mac", json!({"os": ["!darwin"]})),
        "f": package("arm", json!({"os": ["win32"], "cpu": ["arm64"]})),
        "g": {"version": "1.0.0", "resolved": "file:../local"},
    }});
    let platform = Platform { os: "win32", cpu: "x64", libc: "glibc" };
    assert_eq!(
        manifests(&lock.to_string(), &platform).unwrap(),
        [
            "https://npm.test/@scope/any/1.0.0",
            "https://npm.test/windows/1.0.0",
            "https://npm.test/not-mac/1.0.0",
        ]
    );
    assert_eq!(manifests("not a lock file", &platform), None);
}

#[tokio::test]
async fn only_half_deleted_agents_are_cleared() {
    let agents = scratch("leftovers");
    for name in ["icons", "added", "half-deleted", "whole"] {
        std::fs::create_dir_all(agents.join(name).join("1.0.0")).unwrap();
    }
    let program = agents.join("whole").join("1.0.0").join("agent.exe");
    std::fs::write(&program, "").unwrap();
    let launch = Launch { program, args: Vec::new(), env: Variables::new() };
    let whole = Installed { name: "Whole".into(), version: "1.0.0".into(), launch };
    whole.write(&agents.join("whole")).unwrap();
    clear_leftovers(&agents, &["icons".into(), "added".into()]).await;
    let mut left: Vec<String> = std::fs::read_dir(&agents)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["added", "icons", "whole"]);
}
