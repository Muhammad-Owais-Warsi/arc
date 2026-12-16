use gpui_kit::*;

use super::account::Account;
use super::launch::Launch;
use super::panel_model::{AgentPanel, Link};
use super::process::AgentProcess;
use super::providers;
use super::store;
use crate::http::HttpClient;

impl AgentPanel {
    pub fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub(super) fn refresh_account(&mut self, cx: &mut Context<Self>) {
        let Link::Ready(running) = &self.link else {
            return;
        };
        let host = running.reports_account.then(|| running.host.clone());
        let listing = store::listing_providers(&self.agent.id, cx);
        let saved = store::saved_account(&self.agent.id, cx);
        self.tasks.push(cx.spawn(async move |this, cx| {
            let account = match (host, listing, saved) {
                (Some(host), ..) => host.account().await,
                (None, Some(listing), _) => providers_of(Some(listing))
                    .await
                    .map(|providers| Account::from_providers(&providers)),
                (None, None, Some(saved)) => cx.background_spawn(async move { saved.read() }).await,
                (None, None, None) => None,
            };
            let _ = this.update(cx, |this, cx| {
                this.account = account;
                cx.notify();
            });
        }));
    }
}

pub(super) async fn providers_of(listing: Option<Launch>) -> Option<Vec<String>> {
    let runtime = HttpClient::runtime().handle();
    let text = AgentProcess::read(runtime, listing?).await?;
    Some(providers::parse(&text))
}
