use std::time::{Duration, Instant};

use gpui_kit::*;

use super::bridge::{Reply, confirm, on_panel};
use super::panel_model::AgentPanel;
use super::registry::{Listing, Source};
use super::store::{AgentStore, Catalogue, Setup, is_added};

const CHECK_PAUSE: Duration = Duration::from_millis(250);
const PATIENCE: Duration = Duration::from_secs(120);

pub(super) async fn list_agents(
    panel: &WeakEntity<AgentPanel>,
    cx: &mut AsyncWindowContext,
) -> Reply {
    read_registry(panel, cx).await?;
    on_store(panel, cx, |store, cx| {
        let lines: Vec<String> = store
            .listings()
            .iter()
            .map(|listing| listing.summary(&standing(listing, store, cx)))
            .collect();
        Ok(lines.join("\n"))
    })
}

pub(super) async fn install_agent(
    panel: &WeakEntity<AgentPanel>,
    id: &str,
    cx: &mut AsyncWindowContext,
) -> Reply {
    read_registry(panel, cx).await?;
    let (asked, origin) = on_store(panel, cx, |store, cx| {
        let listing = installable(id, store, cx)?;
        let origin = if store.is_local(id) {
            "Uses the copy already on your computer".to_string()
        } else {
            listing.origin()
        };
        Ok((listing, origin))
    })?;
    let title = format!("Install {} {}?", asked.name, asked.version);
    confirm(panel, title, origin, cx).await?;
    on_store(panel, cx, |store, cx| {
        if installable(id, store, cx)? != asked {
            return Err("The registry changed while it waited, so nothing was installed".into());
        }
        store.install(id, cx);
        Ok(())
    })?;
    wait_until_installed(panel, &asked, cx).await
}

async fn wait_until_installed(
    panel: &WeakEntity<AgentPanel>,
    listing: &Listing,
    cx: &mut AsyncWindowContext,
) -> Reply {
    let name = &listing.name;
    let started = Instant::now();
    while started.elapsed() < PATIENCE {
        match on_store(panel, cx, |store, cx| Ok(store.setup(&listing.id, cx)))? {
            Setup::Installing(_) => pause(panel, cx).await?,
            Setup::Ready => {
                return Ok(format!(
                    "{name} is installed. The user starts it from the + menu of the agent panel, \
                     and it may ask them to sign in. This chat stays with the current agent."
                ));
            }
            Setup::Failed(reason) => return Err(format!("{name} was not installed: {reason}")),
            Setup::Missing | Setup::Unchosen => return Err(format!("{name} was not installed")),
        }
    }
    Ok(format!(
        "{name} is still downloading. Arc finishes it in the background; list_agents shows when it is installed."
    ))
}

async fn read_registry(
    panel: &WeakEntity<AgentPanel>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    on_store(panel, cx, |store, cx| {
        store.refresh_if_stale(cx);
        Ok(())
    })?;
    loop {
        let failure = on_store(panel, cx, |store, _| {
            Ok(match store.catalogue() {
                Catalogue::Loading => None,
                Catalogue::Failed(reason) if store.listings().is_empty() => {
                    Some(Err(format!("Arc couldn't read the agent registry: {reason}")))
                }
                _ => Some(Ok(())),
            })
        })?;
        match failure {
            Some(outcome) => return outcome,
            None => pause(panel, cx).await?,
        }
    }
}

async fn pause(
    panel: &WeakEntity<AgentPanel>,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    cx.background_executor().timer(CHECK_PAUSE).await;
    on_panel(panel, cx, |panel, _, _| panel.check_working())
}

fn on_store<R>(
    panel: &WeakEntity<AgentPanel>,
    cx: &mut AsyncWindowContext,
    act: impl FnOnce(&mut AgentStore, &mut Context<AgentStore>) -> Result<R, String>,
) -> Result<R, String> {
    on_panel(panel, cx, |_, _, cx| AgentStore::global(cx).update(cx, act))
}

fn installable(id: &str, store: &AgentStore, cx: &App) -> Result<Listing, String> {
    let listing = store
        .listings()
        .iter()
        .find(|listing| listing.id == id)
        .ok_or_else(|| format!("The registry has no agent {id}. Use an id from list_agents"))?;
    if let Source::Unavailable(reason) = listing.source {
        return Err(format!("{} can't be installed: {reason}", listing.name));
    }
    let is_settled = matches!(store.setup(id, cx), Setup::Ready | Setup::Installing(_));
    if is_added(id, cx) && is_settled {
        return Err(format!("{} is already {}", listing.name, standing(listing, store, cx)));
    }
    Ok(listing.clone())
}

fn standing(listing: &Listing, store: &AgentStore, cx: &App) -> String {
    if let Source::Unavailable(reason) = listing.source {
        return reason.to_string();
    }
    if !is_added(&listing.id, cx) {
        return "not installed".into();
    }
    match store.setup(&listing.id, cx) {
        Setup::Ready => "installed".into(),
        Setup::Installing(_) => "being installed".into(),
        Setup::Failed(_) => "failed to install".into(),
        Setup::Missing | Setup::Unchosen => "not installed".into(),
    }
}
