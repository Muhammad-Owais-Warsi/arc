use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;
use tokio::sync::watch;

use super::feed::{Feed, Update, platform};
use super::focus;
use super::handover::{Handover, Progress};
use super::signature;
use super::swap;
use super::version::Version;
use crate::fs;
use crate::http::HttpClient;
use crate::http::download::{download, matches_checksum};
use crate::settings::AppSettings;
use crate::toast::{ToastAction, ToastRoot, ToastVariant};

const PUBLIC_FEED: &str =
    "https://github.com/Muhammad-Owais-Warsi/arc/releases/latest/download/updates.json";
const PACKAGE_SUFFIX: &str = if cfg!(target_os = "macos") {
    ".dmg"
} else {
    std::env::consts::EXE_SUFFIX
};
const FEED_BUILT_IN: Option<&str> = option_env!("ARC_FEED");
const TEST_FEED: &str = "ARC_UPDATE_FEED";
const PUBLIC_KEY: &str = include_str!("../../assets/update/arc-updates.pub");
const KEY_BUILT_IN: Option<&str> = option_env!("ARC_UPDATE_KEY");
const TEST_KEY: &str = "ARC_UPDATE_KEY";
const NOT_GENUINE: &str = "Arc couldn't confirm this update is genuine, so it won't install it";
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
const CONNECT_LIMIT: Duration = Duration::from_secs(20);
const SILENCE_LIMIT: Duration = Duration::from_secs(60);
const SHOW_PROGRESS_EVERY: Duration = Duration::from_millis(150);
const SHOW_UP_TO_DATE_FOR: Duration = Duration::from_secs(4);
const LOOK_FOR_NEW_WINDOW_EVERY: Duration = Duration::from_millis(100);
const DID_NOT_START: &str = "The new version of Arc didn't open, so Arc kept the version you had";
const BUILT_FROM_SOURCE: &str = "Updates are off because this copy of Arc was built from source";

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Resting,
    Checking,
    UpToDate,
    Available(Update),
    Downloading(Update, f32),
    Ready(Update),
    Installing(Update),
    Restarting(Update),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reason {
    Routine,
    Asked,
    ReadingNotes,
}

pub struct Updater {
    current: Version,
    feed: Option<Feed>,
    stage: Stage,
    reason: Reason,
    is_dismissed: bool,
    back_to_rest: Option<Task<()>>,
}

struct Shared(Entity<Updater>);

impl Global for Shared {}

impl Updater {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        let updater = cx.new(|_| Self {
            current: Version::current(),
            feed: None,
            stage: Stage::Resting,
            reason: Reason::Routine,
            is_dismissed: false,
            back_to_rest: None,
        });
        cx.set_global(Shared(updater.clone()));
        updater
    }

    pub fn start(cx: &mut App) {
        let updater = Self::global(cx);
        let current = updater.read(cx).current;
        if clear_finished_update(current) {
            let text = format!("Updated to Arc {current}");
            ToastRoot::show_choice(
                cx,
                ToastVariant::Success,
                text.into(),
                ToastAction::ShowWhatsNew,
            );
        }
        if feed_link().is_none() {
            return;
        }
        cx.spawn(async move |cx| {
            cx.background_executor().timer(FIRST_CHECK_AFTER).await;
            loop {
                updater.update(cx, |updater, cx| {
                    if AppSettings::global(cx).auto_update {
                        updater.check(Reason::Routine, cx);
                    }
                });
                cx.background_executor().timer(CHECK_EVERY).await;
            }
        })
        .detach();
    }

    pub fn current(&self) -> Version {
        self.current
    }

    pub fn feed(&self) -> Option<&Feed> {
        self.feed.as_ref()
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn is_quiet(&self) -> bool {
        let failed_to_read = matches!(self.stage, Stage::Failed(_)) && self.feed.is_none();
        let is_unasked = self.stage == Stage::Checking || failed_to_read;
        self.is_dismissed || (is_unasked && self.reason != Reason::Asked)
    }

    pub fn check_now(&mut self, cx: &mut Context<Self>) {
        self.is_dismissed = false;
        cx.notify();
        self.check(Reason::Asked, cx);
    }

    pub fn read_notes(&mut self, cx: &mut Context<Self>) {
        if self.feed.is_none() {
            self.check(Reason::ReadingNotes, cx);
        }
    }

    fn check(&mut self, reason: Reason, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Downloading(..)
            | Stage::Ready(_)
            | Stage::Installing(_)
            | Stage::Restarting(_) => return,
            Stage::Checking => {
                if self.reason != Reason::Asked {
                    self.reason = reason;
                    cx.notify();
                }
                return;
            }
            Stage::Resting | Stage::UpToDate | Stage::Available(_) | Stage::Failed(_) => {}
        }
        self.reason = reason;
        let Some(link) = feed_link() else {
            return self.explain_no_updates(cx);
        };
        self.stage = Stage::Checking;
        cx.notify();
        let fetched = HttpClient::runtime().spawn(fetch_feed(link));
        cx.spawn(async move |this, cx| {
            let fetched = fetched.await.unwrap_or_else(|err| Err(err.to_string()));
            let _ = this.update(cx, |this, cx| this.receive(fetched, cx));
        })
        .detach();
    }

    fn explain_no_updates(&self, cx: &mut Context<Self>) {
        if self.reason == Reason::Asked {
            ToastRoot::show(cx, ToastVariant::Info, BUILT_FROM_SOURCE.into());
        }
    }

    fn receive(&mut self, fetched: Result<Feed, String>, cx: &mut Context<Self>) {
        cx.notify();
        let feed = match fetched {
            Ok(feed) => feed,
            Err(_) if self.reason == Reason::Routine => {
                self.stage = Stage::Resting;
                return;
            }
            Err(reason) => {
                self.stage = Stage::Failed(reason);
                return;
            }
        };
        let update = feed.update_for(&platform(), self.current);
        self.feed = Some(feed);
        let wants_download = self.reason == Reason::Asked || AppSettings::global(cx).auto_update;
        match update {
            Some(update) if wants_download => self.fetch(update, cx),
            Some(update) => self.stage = Stage::Available(update),
            None if self.reason == Reason::Asked => self.show_up_to_date(cx),
            None => self.stage = Stage::Resting,
        }
    }

    fn show_up_to_date(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::UpToDate;
        self.back_to_rest = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOW_UP_TO_DATE_FOR).await;
            let _ = this.update(cx, |this, cx| {
                if this.stage == Stage::UpToDate {
                    this.stage = Stage::Resting;
                    cx.notify();
                }
            });
        }));
    }

    pub fn fetch_available(&mut self, cx: &mut Context<Self>) {
        if let Stage::Available(update) = self.stage.clone() {
            self.fetch(update, cx);
        }
    }

    fn fetch(&mut self, update: Update, cx: &mut Context<Self>) {
        self.stage = Stage::Downloading(update.clone(), 0.);
        self.is_dismissed = false;
        cx.notify();
        let (report, percents) = watch::channel(0.);
        let fetched = HttpClient::runtime().spawn(fetch_update(update.clone(), report));
        cx.spawn(async move |this, cx| {
            Self::follow(&this, percents, cx).await;
            let fetched = fetched.await.unwrap_or_else(|err| Err(err.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.stage = match fetched {
                    Ok(()) => Stage::Ready(update),
                    Err(reason) => Stage::Failed(reason),
                };
                cx.notify();
            });
        })
        .detach();
    }

    async fn follow(
        this: &WeakEntity<Self>,
        mut percents: watch::Receiver<f32>,
        cx: &mut AsyncApp,
    ) {
        while percents.changed().await.is_ok() {
            let latest = *percents.borrow_and_update();
            let _ = this.update(cx, |this, cx| {
                if let Stage::Downloading(_, percent) = &mut this.stage {
                    *percent = latest;
                    cx.notify();
                }
            });
            cx.background_executor().timer(SHOW_PROGRESS_EVERY).await;
        }
    }

    pub fn install_and_restart(&mut self, cx: &mut Context<Self>) {
        let Stage::Ready(update) = self.stage.clone() else {
            return;
        };
        self.stage = Stage::Installing(update.clone());
        cx.notify();
        let installed = cx.background_spawn({
            let update = update.clone();
            async move { install(&update) }
        });
        cx.spawn(async move |this, cx| {
            let started = installed.await.and_then(|program| {
                focus::let_next_version_come_forward();
                Handover::start(&program).map_err(|err| {
                    let _ = swap::undo(&program);
                    format!("Couldn't open the new version: {err}")
                })
            });
            let mut handover = match started {
                Ok(handover) => handover,
                Err(reason) => return this.update(cx, |this, cx| this.fail(reason, cx)).ok(),
            };
            this.update(cx, |this, cx| {
                this.stage = Stage::Restarting(update);
                cx.notify();
            })
            .ok()?;
            loop {
                cx.background_executor().timer(LOOK_FOR_NEW_WINDOW_EVERY).await;
                match handover.progress() {
                    Progress::Starting => continue,
                    Progress::Ready => {
                        cx.update(|cx| cx.quit());
                        return Some(());
                    }
                    Progress::Exited => {
                        if let Ok(program) = std::env::current_exe() {
                            let _ = swap::undo(&program);
                        }
                        return this.update(cx, |this, cx| this.fail(DID_NOT_START.into(), cx)).ok();
                    }
                }
            }
        })
        .detach();
    }

    fn fail(&mut self, reason: String, cx: &mut Context<Self>) {
        self.stage = Stage::Failed(reason);
        self.is_dismissed = false;
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.is_dismissed = true;
        cx.notify();
    }
}

fn clear_finished_update(current: Version) -> bool {
    let _ = std::fs::remove_file(update_file(current));
    let Ok(program) = std::env::current_exe() else {
        return false;
    };
    let was_replaced = swap::was_replaced(&program);
    let _ = swap::clear_previous(&program);
    let _ = swap::clear_staged(&program);
    was_replaced
}

fn install(update: &Update) -> Result<PathBuf, String> {
    let program = std::env::current_exe().map_err(|err| err.to_string())?;
    let checksum = &update.package.sha256;
    if !matches_checksum(&swap::staged(&program), checksum) {
        let fresh = update_file(update.version);
        if !matches_checksum(&fresh, checksum) {
            return Err("The downloaded update is damaged".into());
        }
        swap::stage(&program, &fresh)
            .map_err(|err| format!("Couldn't prepare the new version: {err}"))?;
    }
    swap::replace(&program).map_err(|err| format!("Couldn't replace the old version: {err}"))?;
    Ok(program)
}

fn prepare(file: &std::path::Path) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|err| err.to_string())?;
    let staged = swap::stage(&program, file)
        .map_err(|err| format!("Couldn't prepare the new version: {err}"))?;
    super::handover::check_run(&staged);
    Ok(())
}

pub fn feed_link() -> Option<String> {
    if cfg!(debug_assertions) {
        return std::env::var(TEST_FEED).ok();
    }
    Some(FEED_BUILT_IN.unwrap_or(PUBLIC_FEED).into())
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(!cfg!(debug_assertions) && FEED_BUILT_IN.is_none())
        .connect_timeout(CONNECT_LIMIT)
        .read_timeout(SILENCE_LIMIT)
        .build()
        .map_err(|err| err.to_string())
}

async fn fetch_feed(link: String) -> Result<Feed, String> {
    let client = client()?;
    let text = fetch_text(&client, &link)
        .await
        .map_err(|_| "Couldn't reach the update server. Check your connection.")?;
    let signature = fetch_text(&client, &format!("{link}.sig"))
        .await
        .map_err(|_| NOT_GENUINE)?;
    if !signature::is_signed_by(&update_key(), text.as_bytes(), &signature) {
        return Err(NOT_GENUINE.into());
    }
    Feed::parse(&text).map_err(|err| format!("Couldn't read the list of updates: {err}"))
}

async fn fetch_text(client: &reqwest::Client, link: &str) -> Result<String, String> {
    let bytes = client
        .get(link)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|err| err.to_string())?
        .bytes()
        .await
        .map_err(|err| err.to_string())?;
    String::from_utf8(bytes.to_vec()).map_err(|err| err.to_string())
}

fn update_key() -> String {
    let test_key = cfg!(debug_assertions)
        .then(|| std::env::var(TEST_KEY).ok())
        .flatten();
    test_key.unwrap_or_else(|| KEY_BUILT_IN.unwrap_or(PUBLIC_KEY).into())
}

fn updates_folder() -> PathBuf {
    fs::local_dir().join("updates")
}

fn update_file(version: Version) -> PathBuf {
    updates_folder().join(format!("arc-{version}{PACKAGE_SUFFIX}"))
}

async fn fetch_update(update: Update, report: watch::Sender<f32>) -> Result<(), String> {
    let file = update_file(update.version);
    let package = update.package;
    let is_downloaded = tokio::task::spawn_blocking({
        let (file, checksum) = (file.clone(), package.sha256.clone());
        move || matches_checksum(&file, &checksum)
    });
    if is_downloaded.await.unwrap_or(false) {
        return prepare_in_background(file).await;
    }
    let _ = tokio::fs::remove_dir_all(updates_folder()).await;
    tokio::fs::create_dir_all(updates_folder())
        .await
        .map_err(|err| err.to_string())?;
    let partial = file.with_extension("partial");
    let show = |received: u64, total: Option<u64>| {
        if let Some(total) = total.filter(|total| *total > 0) {
            report.send_replace((received as f64 / total as f64 * 100.) as f32);
        }
    };
    let downloaded =
        download(&client()?, &package.url, &partial, Some(&package.sha256), show).await;
    if downloaded.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
        return downloaded;
    }
    tokio::fs::rename(&partial, &file)
        .await
        .map_err(|err| err.to_string())?;
    prepare_in_background(file).await
}

async fn prepare_in_background(file: PathBuf) -> Result<(), String> {
    tokio::task::spawn_blocking(move || prepare(&file))
        .await
        .map_err(|err| err.to_string())?
}
