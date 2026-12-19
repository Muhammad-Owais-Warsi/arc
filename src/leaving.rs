use gpui_kit::*;

use crate::ApiClient;
use crate::actions::arc::{CheckForUpdates, QuitArc, RestartToUpdate, ShowWhatsNew};
use crate::ui::confirm;
use crate::update::Updater;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leaving {
    Quitting,
    Updating,
}

impl Leaving {
    fn question(self) -> &'static str {
        match self {
            Self::Quitting => "Quit Arc?",
            Self::Updating => "Restart Arc?",
        }
    }

    fn go_ahead(self) -> &'static str {
        match self {
            Self::Quitting => "Quit Anyway",
            Self::Updating => "Restart Anyway",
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
        let unsaved = self.tab_manager.read(cx).unsaved_count(cx);
        if unsaved == 0 {
            return self.go(leaving, cx);
        }
        let client = cx.weak_entity();
        confirm(
            window,
            cx,
            leaving.question(),
            warning(unsaved),
            leaving.go_ahead(),
            move |_, cx| {
                let _ = client.update(cx, |client, cx| client.go(leaving, cx));
            },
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

fn warning(unsaved: usize) -> String {
    let files = match unsaved {
        1 => "1 file has".into(),
        many => format!("{many} files have"),
    };
    format!("{files} unsaved changes. They will be lost.")
}
