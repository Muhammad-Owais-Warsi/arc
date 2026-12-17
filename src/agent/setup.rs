use std::collections::BTreeMap;

use gpui_kit::*;

use super::autonomy::{skips_approval, unattended};
use super::catalog::NO_AGENT;
use super::connection::Fault;
use super::launch::Launch;
use super::login::{Login, Means, for_terminal};
use super::providers::Change;
use super::signed_in::providers_of;
use super::panel_model::{AgentPanel, Conversation, Link, invitation};
use super::store::{self, Setup};
use super::terminal;
use super::thread::Thread;
use crate::settings::AppSettings;
use crate::toast::{ToastRoot, ToastVariant};

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Failed(String),
    LoggedOut(String),
    Waiting(Errand),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Errand {
    SignIn,
    Disconnect,
}

impl Errand {
    pub fn title(self, agent: &str) -> String {
        match self {
            Self::SignIn => format!("Signing in to {agent}…"),
            Self::Disconnect => "Disconnecting a model provider…".into(),
        }
    }

    fn success(self, agent: &str, change: Option<&Change>) -> String {
        let reloading = format!("Reloading {agent} models");
        let changed = change.map(|change| match self {
            Self::SignIn => change.connected.join(", "),
            Self::Disconnect => change.disconnected.join(", "),
        });
        match (self, changed.as_deref()) {
            (Self::SignIn, None | Some("")) => format!("Signed in. {reloading}"),
            (Self::SignIn, Some(names)) => format!("{names} connected. {reloading}"),
            (Self::Disconnect, None) => reloading,
            (Self::Disconnect, Some("")) => "No model provider was disconnected".into(),
            (Self::Disconnect, Some(names)) => format!("{names} disconnected. {reloading}"),
        }
    }

    fn failure(self, agent: &str) -> String {
        match self {
            Self::SignIn => format!("Couldn't sign in to {agent}"),
            Self::Disconnect => "No model provider was disconnected".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    pub problem: Problem,
    pub reload: Option<String>,
}

impl Trouble {
    pub fn new(fault: Fault, reload: Option<String>) -> Self {
        let problem = match fault {
            Fault::LoggedOut(reason) => Problem::LoggedOut(reason),
            Fault::Other(reason) => Problem::Failed(reason),
        };
        Self { problem, reload }
    }
}

impl AgentPanel {
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    pub fn trouble(&self) -> Option<&Trouble> {
        self.trouble.as_ref()
    }

    pub fn logins(&self) -> &[Login] {
        &self.logins
    }

    pub fn unattended_setting(&self) -> Option<&str> {
        unattended(&self.thread.config).map(|option| option.name.as_str())
    }

    pub fn use_agent(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent.id.as_ref() != id {
            self.switch_agent(id, window, cx);
        }
        store::remember_agent(id, cx);
        self.new_thread(window, cx);
    }

    pub fn new_default_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match store::default_agent(cx) {
            Some(id) => self.use_agent(&id, window, cx),
            None => self.new_thread(window, cx),
        }
    }

    pub fn set_default_agent(
        &mut self,
        id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        store::set_default_agent(id.clone(), cx);
        let is_unused = self.thread.is_empty() && !self.is_loading() && !self.is_working();
        if let Some(id) = id.filter(|id| is_unused && self.agent.id.as_ref() != id) {
            self.switch_agent(&id, window, cx);
        }
        cx.notify();
    }

    pub(super) fn switch_agent(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_workspace(cx);
        self.logins.clear();
        self.account = None;
        self.keeps_threads = false;
        self.setup = self.store.read(cx).setup(id, cx);
        self.was_added = store::is_added(id, cx);
        self.introduce_agent(id, window, cx);
    }

    fn introduce_agent(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let agent = self.store.read(cx).agent(id, cx);
        let is_renamed = agent.name != self.agent.name;
        self.agent = agent;
        if is_renamed {
            let invitation = invitation(&self.agent);
            self.composer.update(cx, |composer, cx| {
                composer.set_placeholder(invitation, window, cx);
            });
        }
    }

    pub(super) fn refresh_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.agent.id.clone();
        let is_added = store::is_added(&id, cx);
        if self.was_added && !is_added {
            let next = store::remembered_agent(cx);
            self.switch_agent(&next, window, cx);
            cx.notify();
            return;
        }
        if id == NO_AGENT {
            self.adopt_first_agent(window, cx);
            return;
        }
        self.was_added = is_added;
        self.introduce_agent(&id, window, cx);
        let was_ready = self.setup == Setup::Ready;
        self.setup = self.store.read(cx).setup(&id, cx);
        if !was_ready && self.setup == Setup::Ready {
            self.advance(window, cx);
        }
        cx.notify();
    }

    fn adopt_first_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = store::remembered_agent(cx);
        if self.store.read(cx).setup(&first, cx) == Setup::Ready {
            self.switch_agent(&first, window, cx);
            cx.notify();
        }
    }

    pub fn install_agent(&mut self, cx: &mut Context<Self>) {
        if matches!(self.conversation, Conversation::Absent) {
            self.conversation = Conversation::Creating;
        }
        let id = self.agent.id.clone();
        self.store.update(cx, |store, cx| store.install(&id, cx));
    }

    pub fn cancel_install(&mut self, cx: &mut Context<Self>) {
        let id = self.agent.id.clone();
        self.store.update(cx, |store, cx| store.cancel(&id, cx));
    }

    pub(super) fn wait_for_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link = Link::Idle;
        self.setup = self.store.read(cx).setup(&self.agent.id, cx);
        self.take_back_unsent(window, cx);
        cx.notify();
    }

    pub fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reload = self.trouble.take().and_then(|trouble| trouble.reload);
        if matches!(self.conversation, Conversation::Absent) {
            self.conversation = match reload {
                Some(id) => Conversation::Loading(id),
                None => Conversation::Creating,
            };
        }
        self.advance(window, cx);
        cx.notify();
    }

    pub fn login_launch(&self, login: &Login, cx: &App) -> Option<Launch> {
        login.launch(&store::locate(&self.agent.id, cx)?)
    }

    pub fn sign_ins(&self, cx: &App) -> Vec<Login> {
        store::logins(&self.agent.id, &[], cx)
    }

    pub fn disconnects(&self, cx: &App) -> Vec<Login> {
        if self.is_signed_out() {
            return Vec::new();
        }
        store::logouts(&self.agent.id, cx)
    }

    pub fn can_sign_out(&self) -> bool {
        matches!(&self.link, Link::Ready(running) if running.can_log_out) && !self.is_signed_out()
    }

    fn is_signed_out(&self) -> bool {
        self.account
            .as_ref()
            .is_some_and(|account| !account.is_signed_in)
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let Link::Ready(running) = &self.link else {
            return;
        };
        let leaving = running.host.clone().log_out();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let left = leaving.await;
            let _ = this.update(cx, |this, cx| {
                match left {
                    Ok(()) => {
                        this.trouble = Some(Trouble {
                            problem: Problem::LoggedOut("You signed out.".into()),
                            reload: None,
                        });
                        this.refresh_account(cx);
                    }
                    Err(fault) => ToastRoot::show_detail(
                        cx,
                        ToastVariant::Error,
                        format!("Couldn't sign out of {}", this.agent.name).into(),
                        fault.reason().to_string().into(),
                    ),
                }
                cx.notify();
            });
        }));
    }

    pub fn can_sign_in(&self) -> bool {
        self.setup == Setup::Ready && !self.is_working() && self.logging_in.is_none()
    }

    pub fn run_errand(&mut self, errand: Errand, login: &Login, window: &mut Window, cx: &mut Context<Self>) {
        let command = self
            .login_launch(login, cx)
            .filter(|_| !terminal::CAN_OPEN)
            .map(|launch| for_terminal(&launch));
        match command {
            Some(command) => {
                cx.write_to_clipboard(ClipboardItem::new_string(command));
                ToastRoot::show(
                    cx,
                    ToastVariant::Info,
                    "Command copied. Paste it in a terminal, then restart Arc".into(),
                );
            }
            None => self.begin_errand(errand, login, window, cx),
        }
    }

    pub fn log_in(&mut self, login: &Login, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_errand(Errand::SignIn, login, window, cx);
    }

    fn begin_errand(
        &mut self,
        errand: Errand,
        login: &Login,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = match &self.link {
            Link::Ready(running) => Some(running.host.clone()),
            _ => None,
        };
        let launch = self.login_launch(login, cx);
        let listing = store::listing_providers(&self.agent.id, cx);
        let is_protocol = login.means == Means::Protocol;
        let id = login.id.clone();
        let finishing = async move {
            match (is_protocol, host, launch) {
                (true, Some(host), _) => host
                    .log_in(id)
                    .await
                    .map(|()| None)
                    .map_err(|fault| fault.reason().to_string()),
                (false, _, Some(launch)) => {
                    let (before, finished) = tokio::join!(
                        providers_of(listing.clone()),
                        terminal::run_until_dropped(launch)
                    );
                    finished?;
                    let after = providers_of(listing).await;
                    Ok(before
                        .zip(after)
                        .map(|(before, after)| Change::between(&before, &after)))
                }
                _ => Err("The agent isn't running. Try again.".into()),
            }
        };
        ToastRoot::hide(cx);
        let was_required = self.trouble.is_some();
        let reload = self.trouble.take().and_then(|trouble| trouble.reload);
        self.trouble = Some(Trouble {
            problem: Problem::Waiting(errand),
            reload: reload.clone(),
        });
        self.logging_in = Some(cx.spawn_in(window, async move |this, cx| {
            let finished = finishing.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.logging_in = None;
                match finished {
                    Ok(change) => {
                        let is_unchanged = errand == Errand::Disconnect
                            && change.as_ref().is_some_and(|change| change.disconnected.is_empty());
                        ToastRoot::show(
                            cx,
                            if is_unchanged { ToastVariant::Info } else { ToastVariant::Success },
                            errand.success(&this.agent.name, change.as_ref()).into(),
                        );
                        this.logged_in(!is_protocol, window, cx);
                        this.refresh_account(cx);
                    }
                    Err(reason) if !was_required => {
                        this.trouble = None;
                        ToastRoot::show_detail(
                            cx,
                            ToastVariant::Error,
                            errand.failure(&this.agent.name).into(),
                            reason.into(),
                        );
                    }
                    Err(reason) => {
                        this.trouble = Some(Trouble {
                            problem: Problem::LoggedOut(reason),
                            reload,
                        });
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn cancel_login(&mut self, cx: &mut Context<Self>) {
        self.logging_in = None;
        self.trouble = None;
        cx.notify();
    }

    fn logged_in(&mut self, needs_restart: bool, window: &mut Window, cx: &mut Context<Self>) {
        if needs_restart {
            self.disconnect();
            if let Conversation::Open(id) =
                std::mem::replace(&mut self.conversation, Conversation::Absent)
            {
                if !self.keeps_threads {
                    self.trouble = None;
                    return;
                }
                self.thread = self.title().map(Thread::named).unwrap_or_default();
                self.conversation = Conversation::Loading(id);
            }
        }
        self.retry(window, cx);
    }

    pub(super) fn remember_options(&mut self, cx: &mut Context<Self>) {
        let options: BTreeMap<String, String> = self
            .thread
            .config
            .iter()
            .filter(|option| !skips_approval(option))
            .map(|option| (option.id.clone(), option.current.clone()))
            .collect();
        let id = self.agent.id.to_string();
        if let Some(server) = AppSettings::global_mut(cx).agent_servers.get_mut(&id) {
            server.set_default_options(options);
            AppSettings::save(cx);
        }
    }
}
