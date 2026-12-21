use gpui_kit::*;

use crate::ApiClient;
use crate::actions::arc::{CheckForUpdates, QuitArc, RestartToUpdate, ShowWhatsNew};
use crate::ui::{Choice, prompt};
use crate::update::Updater;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leaving {
    Quitting,
    Updating,
}

impl Leaving {
    fn when(self) -> &'static str {
        match self {
            Self::Quitting => "before quitting",
            Self::Updating => "before restarting",
        }
    }
}

impl ApiClient {
    pub fn handle_quit_arc(&mut self, _: &QuitArc, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(Leaving::Quitting, window, cx);
    }

    pub fn handle_restart_to_update(
        &mut self,
        _: &RestartToUpdate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave(Leaving::Updating, window, cx);
    }

    pub fn handle_check_for_updates(
        &mut self,
        _: &CheckForUpdates,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Updater::global(cx).update(cx, |updater, cx| updater.check_now(cx));
    }

    pub fn handle_show_whats_new(
        &mut self,
        _: &ShowWhatsNew,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.open_whats_new_tab(window, cx));
    }

    pub fn handle_open_cookies(
        &mut self,
        _: &crate::actions::arc::OpenCookies,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.open_cookies_tab(window, cx));
    }

    pub fn ask_before_closing(client: &Entity<Self>, window: &Window, cx: &App) {
        let client = client.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let client = client.clone();
            window.defer(cx, move |window, cx| {
                let _ = client.update(cx, |client, cx| {
                    client.leave(Leaving::Quitting, window, cx);
                });
            });
            false
        });
    }

    pub fn leave(&mut self, leaving: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        let names = self.tab_manager.read(cx).unsaved_names(None, cx);
        if names.is_empty() {
            return self.go(leaving, cx);
        }
        let saving = cx.weak_entity();
        let discarding = cx.weak_entity();
        ask_to_save(
            &names,
            leaving.when(),
            move |window, cx| {
                let _ = saving.update(cx, |client, cx| {
                    let saved = client
                        .tab_manager
                        .update(cx, |tabs, cx| tabs.save_unsaved(None, window, cx));
                    if saved {
                        client.go(leaving, cx);
                    }
                });
            },
            move |_, cx| {
                let _ = discarding.update(cx, |client, cx| client.go(leaving, cx));
            },
            window,
            cx,
        );
    }

    fn go(&mut self, leaving: Leaving, cx: &mut Context<Self>) {
        self.tab_manager
            .update(cx, |tabs, cx| tabs.save_before_leaving(cx));
        match leaving {
            Leaving::Quitting => cx.quit(),
            Leaving::Updating => {
                Updater::global(cx).update(cx, |updater, cx| updater.install_and_restart(cx));
            }
        }
    }
}

const LISTED: usize = 8;

pub fn ask_to_save(
    names: &[SharedString],
    when: &str,
    save: impl Fn(&mut Window, &mut App) + 'static,
    discard: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (message, save_label, discard_label) = match names {
        [name] => (
            format!("Save changes to \u{201c}{name}\u{201d} {when}?"),
            "Save",
            "Don't Save",
        ),
        _ => (
            format!("Save changes to these {} files {when}?", names.len()),
            "Save All",
            "Discard All",
        ),
    };
    let detail = match names {
        [_] => "Your changes will be lost if you don't save them.".to_string(),
        _ => listed(names),
    };
    prompt(
        window,
        cx,
        message,
        Some(detail.into()),
        vec![
            Choice::new(save_label, save),
            Choice::new(discard_label, discard),
            Choice::cancel(),
        ],
    );
}

fn listed(names: &[SharedString]) -> String {
    let mut lines: Vec<String> = names.iter().take(LISTED).map(|name| name.to_string()).collect();
    let hidden = names.len().saturating_sub(LISTED);
    if hidden > 0 {
        lines.push(format!("and {hidden} more"));
    }
    lines.join("\n")
}
