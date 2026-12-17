use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::Icon;
use gpui_kit::*;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::catalog::{Agent, Habits, LOCAL_AGENTS, NO_AGENT, SavedAccount};
use super::install;
use super::login::Login;
use super::launch::{Installed, Launch, find_program, search_path};
use super::progress::{Installing, Stage};
use super::registry::{self, Listing, REGISTRY_URL};
use crate::fs;
use crate::http::HttpClient;
use crate::settings::{AgentServer, AppSettings};
use crate::ui::IconName;

const FRESH_FOR: Duration = Duration::from_secs(60 * 60);
const SHOW_PROGRESS_EVERY: Duration = Duration::from_millis(150);
const FETCH_LIMIT: Duration = Duration::from_secs(30);
const ICON_LIMIT: usize = 64 * 1024;
const REGISTRY_FILE: &str = "registry.json";
const ICONS_FOLDER: &str = "icons";

#[derive(Debug, Clone, PartialEq)]
pub enum Catalogue {
    Unread,
    Loading,
    Ready,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Setup {
    Unchosen,
    Ready,
    Missing,
    Installing(Installing),
    Failed(String),
}

pub struct AgentStore {
    listings: Vec<Listing>,
    icons: HashMap<String, Icon>,
    catalogue: Catalogue,
    refreshed: Option<Instant>,
    installing: HashMap<String, Underway>,
    failures: HashMap<String, String>,
    local: HashSet<String>,
}

struct Underway {
    shown: Installing,
    stop: CancellationToken,
}

struct Shared(Entity<AgentStore>);

impl Global for Shared {}

#[derive(Default)]
struct Shelf {
    listings: Vec<Listing>,
    icons: Vec<(String, Vec<u8>)>,
}

impl AgentStore {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        let store = cx.new(|cx| Self {
            listings: Vec::new(),
            icons: HashMap::new(),
            catalogue: Catalogue::Unread,
            refreshed: None,
            installing: HashMap::new(),
            failures: HashMap::new(),
            local: {
                Self::read_shelf(cx);
                find_local()
            },
        });
        cx.set_global(Shared(store.clone()));
        clear_leftovers(cx);
        store
    }

    fn read_shelf(cx: &mut Context<Self>) {
        let shelf = cx.background_spawn(async move { read_shelf() });
        cx.spawn(async move |this, cx| {
            let shelf = shelf.await;
            let _ = this.update(cx, |this, cx| {
                if this.catalogue != Catalogue::Ready && !shelf.listings.is_empty() {
                    this.stock(shelf, cx);
                }
            });
        })
        .detach();
    }

    fn stock(&mut self, shelf: Shelf, cx: &mut Context<Self>) {
        self.listings = shelf.listings;
        self.icons.extend(
            shelf
                .icons
                .into_iter()
                .map(|(id, picture)| (id, Icon::default().data(&picture))),
        );
        cx.notify();
    }

    pub fn listings(&self) -> &[Listing] {
        &self.listings
    }

    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    pub fn is_local(&self, id: &str) -> bool {
        self.local.contains(id)
    }

    pub fn agent(&self, id: &str, cx: &App) -> Agent {
        if id == NO_AGENT {
            return Agent::nobody();
        }
        let habits = Habits::of(id);
        let name = match AppSettings::global(cx).agent_servers.get(id) {
            Some(AgentServer::Custom { .. }) => id.to_string(),
            _ => habits
                .name
                .map(str::to_string)
                .or_else(|| self.listing(id).map(|listing| listing.name.clone()))
                .or_else(|| Installed::read(&agent_folder(id)).map(|installed| installed.name))
                .unwrap_or_else(|| id.to_string()),
        };
        Agent {
            id: id.to_string().into(),
            name: name.into(),
            icon: self.icon(id),
        }
    }

    pub fn icon(&self, id: &str) -> Icon {
        Habits::of(id)
            .icon
            .map(Icon::new)
            .or_else(|| self.icons.get(id).cloned())
            .unwrap_or_else(|| Icon::new(IconName::Sparkle))
    }

    pub fn added(&self, cx: &App) -> Vec<Agent> {
        let mut agents: Vec<Agent> = AppSettings::global(cx)
            .agent_servers
            .keys()
            .map(|id| self.agent(id, cx))
            .collect();
        agents.sort_by_key(|agent| agent.name.to_lowercase());
        agents
    }

    pub fn setup(&self, id: &str, cx: &App) -> Setup {
        if id == NO_AGENT {
            return Setup::Unchosen;
        }
        if let Some(underway) = self.installing.get(id) {
            return Setup::Installing(underway.shown.clone());
        }
        if let Some(reason) = self.failures.get(id) {
            return Setup::Failed(reason.clone());
        }
        match locate(id, cx) {
            Some(_) => Setup::Ready,
            None => Setup::Missing,
        }
    }

    pub fn recheck(&mut self, cx: &mut Context<Self>) {
        self.local = find_local();
        cx.notify();
    }

    pub fn refresh_if_stale(&mut self, cx: &mut Context<Self>) {
        let is_fresh = self
            .refreshed
            .is_some_and(|refreshed| refreshed.elapsed() < FRESH_FOR);
        if !is_fresh {
            self.refresh(cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.catalogue != Catalogue::Loading {
            let refreshing = self.fetch(cx);
            refreshing.detach();
        }
    }

    fn fetch(&mut self, cx: &mut Context<Self>) -> Task<()> {
        self.catalogue = Catalogue::Loading;
        cx.notify();
        let fetched = HttpClient::runtime().spawn(fetch_shelf());
        cx.spawn(async move |this, cx| {
            let fetched = fetched
                .await
                .unwrap_or_else(|err| Err(err.to_string()));
            let _ = this.update(cx, |this, cx| match fetched {
                Ok(shelf) => {
                    this.catalogue = Catalogue::Ready;
                    this.refreshed = Some(Instant::now());
                    this.stock(shelf, cx);
                }
                Err(reason) => {
                    this.catalogue = Catalogue::Failed(reason);
                    cx.notify();
                }
            });
        })
    }

    pub fn install(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.installing.contains_key(id) {
            return;
        }
        self.failures.remove(id);
        AppSettings::global_mut(cx)
            .agent_servers
            .entry(id.to_string())
            .or_default();
        AppSettings::save(cx);
        self.local = find_local();
        if locate(id, cx).is_none() {
            self.download(id.to_string(), cx);
        }
        cx.notify();
    }

    fn download(&mut self, id: String, cx: &mut Context<Self>) {
        let known = self.listing(&id).map(|listing| listing.version.clone());
        let refreshing = known.is_none().then(|| self.fetch(cx));
        let stop = CancellationToken::new();
        let underway = Underway {
            shown: Installing {
                version: known.unwrap_or_default(),
                stage: Stage::Starting,
            },
            stop: stop.clone(),
        };
        self.installing.insert(id.clone(), underway);
        cx.spawn(async move |this, cx| {
            if let Some(refreshing) = refreshing {
                refreshing.await;
            }
            let Ok(listing) = this.update(cx, |this, cx| {
                let listing = this.listing(&id).cloned();
                if let (Some(listing), Some(underway)) = (&listing, this.installing.get_mut(&id)) {
                    underway.shown.version = listing.version.clone();
                    cx.notify();
                }
                listing
            }) else {
                return;
            };
            let installed = match listing {
                Some(listing) => {
                    let (report, stages) = watch::channel(Stage::Starting);
                    let installed = HttpClient::runtime()
                        .spawn(install::install(listing, agent_folder(&id), report, stop.clone()));
                    Self::follow(&this, &id, stages, cx).await;
                    installed.await.unwrap_or_else(|err| Err(err.to_string()))
                }
                None => Err(
                    "Arc couldn't read the agent registry. Check your connection and try again."
                        .into(),
                ),
            };
            let _ = this.update(cx, |this, cx| {
                this.installing.remove(&id);
                if stop.is_cancelled() {
                    this.remove(&id, cx);
                } else if let Err(reason) = installed {
                    this.failures.insert(id, reason);
                }
                cx.notify();
            });
        })
        .detach();
    }

    async fn follow(
        this: &WeakEntity<Self>,
        id: &str,
        mut stages: watch::Receiver<Stage>,
        cx: &mut AsyncApp,
    ) {
        while stages.changed().await.is_ok() {
            let stage = *stages.borrow_and_update();
            let _ = this.update(cx, |this, cx| {
                if let Some(underway) = this.installing.get_mut(id)
                    && !underway.stop.is_cancelled()
                {
                    underway.shown.stage = stage;
                    cx.notify();
                }
            });
            cx.background_executor().timer(SHOW_PROGRESS_EVERY).await;
        }
    }

    pub fn cancel(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(underway) = self.installing.get_mut(id) {
            underway.stop.cancel();
            underway.shown.stage = Stage::Stopping;
            cx.notify();
        }
    }

    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.installing.contains_key(id) {
            return;
        }
        self.failures.remove(id);
        let settings = AppSettings::global_mut(cx);
        settings.agent_servers.remove(id);
        settings.agent.default.take_if(|default| default == id);
        AppSettings::save(cx);
        if registry::is_folder_name(id) {
            let folder = agent_folder(id);
            HttpClient::runtime().spawn(async move { install::clear(&folder).await });
        }
        cx.notify();
    }

    fn listing(&self, id: &str) -> Option<&Listing> {
        self.listings.iter().find(|listing| listing.id == id)
    }
}

pub fn is_added(id: &str, cx: &App) -> bool {
    AppSettings::global(cx).agent_servers.contains_key(id)
}

pub fn remembered_agent(cx: &App) -> String {
    let settings = AppSettings::global(cx);
    let added = &settings.agent_servers;
    [&settings.agent.default, &settings.agent.last_used]
        .into_iter()
        .flatten()
        .find(|id| added.contains_key(*id))
        .cloned()
        .unwrap_or_else(|| first_ready_agent(cx))
}

fn first_ready_agent(cx: &App) -> String {
    let added = &AppSettings::global(cx).agent_servers;
    added
        .keys()
        .find(|id| locate(id, cx).is_some())
        .or_else(|| added.keys().next())
        .cloned()
        .unwrap_or_else(|| NO_AGENT.into())
}

pub fn default_agent(cx: &App) -> Option<String> {
    let default = AppSettings::global(cx).agent.default.clone();
    default.filter(|id| is_added(id, cx))
}

pub fn set_default_agent(id: Option<String>, cx: &mut App) {
    AppSettings::global_mut(cx).agent.default = id;
    AppSettings::save(cx);
}

pub fn remember_agent(id: &str, cx: &mut App) {
    if AppSettings::global(cx).agent.last_used.as_deref() != Some(id) {
        AppSettings::global_mut(cx).agent.last_used = Some(id.to_string());
        AppSettings::save(cx);
    }
}

pub fn locate(id: &str, cx: &App) -> Option<Launch> {
    match AppSettings::global(cx).agent_servers.get(id)? {
        AgentServer::Custom { command, args, .. } => Some(Launch {
            program: find_program(command, &search_path())?,
            args: args.clone(),
            env: variables(Habits::of_program(command)),
        }),
        AgentServer::Registry { .. } => {
            let habits = Habits::of(id);
            let mut launch = local_copy(habits)
                .or_else(|| Installed::read(&agent_folder(id)).map(|installed| installed.launch))?;
            launch.env.extend(variables(habits));
            Some(launch)
        }
    }
}

pub fn can_delete(id: &str, cx: &App) -> bool {
    deleting_args(id, cx).is_some()
}

fn habits(id: &str, cx: &App) -> Option<&'static Habits> {
    Some(match AppSettings::global(cx).agent_servers.get(id)? {
        AgentServer::Custom { command, .. } => Habits::of_program(command),
        AgentServer::Registry { .. } => Habits::of(id),
    })
}

fn deleting_args(id: &str, cx: &App) -> Option<&'static [&'static str]> {
    habits(id, cx)?.delete_thread
}

pub fn logins(id: &str, offered: &[Login], cx: &App) -> Vec<Login> {
    let known = habits(id, cx).map(Habits::logins).unwrap_or_default();
    if known.is_empty() { offered.to_vec() } else { known }
}

pub fn logouts(id: &str, cx: &App) -> Vec<Login> {
    habits(id, cx).map(Habits::logouts).unwrap_or_default()
}

pub fn deleting_launch(id: &str, cx: &App) -> Option<Launch> {
    launch_with(deleting_args(id, cx)?, id, cx)
}

pub fn saved_account(id: &str, cx: &App) -> Option<SavedAccount> {
    habits(id, cx)?.saved_account
}

pub fn listing_providers(id: &str, cx: &App) -> Option<Launch> {
    launch_with(habits(id, cx)?.list_providers?, id, cx)
}

fn launch_with(args: &[&str], id: &str, cx: &App) -> Option<Launch> {
    let mut launch = locate(id, cx)?;
    launch.args = args.iter().map(|arg| arg.to_string()).collect();
    Some(launch)
}

fn variables(habits: &Habits) -> registry::Variables {
    habits
        .env
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn local_copy(habits: &Habits) -> Option<Launch> {
    Some(Launch {
        program: find_program(habits.local_program?, &search_path())?,
        args: habits.local_args.iter().map(|arg| arg.to_string()).collect(),
        env: registry::Variables::new(),
    })
}

fn find_local() -> HashSet<String> {
    LOCAL_AGENTS
        .iter()
        .filter(|id| local_copy(Habits::of(id)).is_some())
        .map(|id| id.to_string())
        .collect()
}

fn agents_folder() -> PathBuf {
    fs::local_dir().join("agents")
}

fn agent_folder(id: &str) -> PathBuf {
    agents_folder().join(id)
}

fn clear_leftovers(cx: &App) {
    let kept: Vec<String> = AppSettings::global(cx)
        .agent_servers
        .keys()
        .cloned()
        .chain([ICONS_FOLDER.to_string()])
        .collect();
    HttpClient::runtime().spawn(async move {
        install::clear_leftovers(&agents_folder(), &kept).await;
    });
}

fn read_shelf() -> Shelf {
    let listings = std::fs::read_to_string(agents_folder().join(REGISTRY_FILE))
        .ok()
        .and_then(|text| registry::parse(&text, &registry::platform()).ok())
        .unwrap_or_default();
    let icons = listings
        .iter()
        .filter_map(|listing| Some((listing.id.clone(), std::fs::read(icon_path(&listing.id)).ok()?)))
        .collect();
    Shelf { listings, icons }
}

fn icon_path(id: &str) -> PathBuf {
    agents_folder().join(ICONS_FOLDER).join(format!("{id}.svg"))
}

async fn fetch_shelf() -> Result<Shelf, String> {
    let client = install::client()?;
    let text = download_text(&client, REGISTRY_URL).await?;
    let listings = registry::parse(&text, &registry::platform())?;
    let _ = std::fs::create_dir_all(agents_folder().join(ICONS_FOLDER));
    let _ = fs::atomic::write(&agents_folder().join(REGISTRY_FILE), &text);
    let fetches: Vec<_> = listings
        .iter()
        .filter_map(|listing| Some((listing.id.clone(), listing.icon.clone()?)))
        .map(|(id, link)| tokio::spawn(fetch_icon(client.clone(), id, link)))
        .collect();
    let mut icons = Vec::new();
    for fetch in fetches {
        icons.extend(fetch.await.ok().flatten());
    }
    Ok(Shelf { listings, icons })
}

async fn fetch_icon(client: reqwest::Client, id: String, link: String) -> Option<(String, Vec<u8>)> {
    let path = icon_path(&id);
    if let Ok(kept) = std::fs::read(&path) {
        return Some((id, kept));
    }
    let picture = download_text(&client, &link).await.ok()?;
    if picture.len() > ICON_LIMIT || !picture.contains("<svg") {
        return None;
    }
    let _ = fs::atomic::write(&path, &picture);
    Some((id, picture.into_bytes()))
}

async fn download_text(client: &reqwest::Client, link: &str) -> Result<String, String> {
    let response = async {
        client
            .get(link)
            .timeout(FETCH_LIMIT)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await
    };
    response.await.map_err(|err| err.to_string())
}
