use std::collections::BTreeMap;

use gpui_kit::*;

use super::autonomy::{skips_approval, unattended};
use super::connection::Fault;
use super::launch::Launch;
use super::login::{Login, Means};
use super::panel_model::{AgentPanel, Conversation, Link, invitation};
use super::store::{self, Setup};
use super::terminal;
use super::thread::Thread;
use crate::http::HttpClient;
use crate::settings::AppSettings;
use crate::toast::{ToastRoot, ToastVariant};

#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Failed(String),
    LoggedOut(String),
    LoggingIn,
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

    pub(super) fn switch_agent(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_workspace(cx);
        self.logins.clear();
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
            let next = if store::is_added(&next, cx) { next } else { id.to_string() };
            self.switch_agent(&next, window, cx);
            cx.notify();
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

    pub fn install_agent(&mut self, cx: &mut Context<Self>) {
        if matches!(self.conversation, Conversation::Absent) {
            self.conversation = Conversation::Creating;
        }
        let id = self.agent.id.clone();
        self.store.update(cx, |store, cx| store.install(&id, cx));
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

    pub fn log_in(&mut self, login: &Login, window: &mut Window, cx: &mut Context<Self>) {
        let host = match &self.link {
            Link::Ready(running) => Some(running.host.clone()),
            _ => None,
        };
        let launch = self.login_launch(login, cx);
        let is_protocol = login.means == Means::Protocol;
        let id = login.id.clone();
        let finishing = async move {
            match (is_protocol, host, launch) {
                (true, Some(host), _) => host
                    .log_in(id)
                    .await
                    .map_err(|fault| fault.reason().to_string()),
                (false, _, Some(launch)) => HttpClient::runtime()
                    .spawn(terminal::run(launch))
                    .await
                    .unwrap_or_else(|err| Err(err.to_string())),
                _ => Err("The agent isn't running. Try again.".into()),
            }
        };
        let reload = self.trouble.take().and_then(|trouble| trouble.reload);
        self.trouble = Some(Trouble {
            problem: Problem::LoggingIn,
            reload: reload.clone(),
        });
        self.logging_in = Some(cx.spawn_in(window, async move |this, cx| {
            let finished = finishing.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match finished {
                    Ok(()) => this.logged_in(!is_protocol, window, cx),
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

    pub fn save_as_default(&mut self, cx: &mut Context<Self>) {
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
            ToastRoot::show(
                cx,
                ToastVariant::Success,
                format!("New {} threads will start this way", self.agent.name).into(),
            );
        }
    }
}
