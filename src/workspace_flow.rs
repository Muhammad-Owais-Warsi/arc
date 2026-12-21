use std::path::Path;
use std::rc::Rc;

use gpui_kit::*;

use crate::ApiClient;
use crate::actions::arc::CreateWorkspace;
use crate::fs;
use crate::playground::RequestPlayground;
use crate::leaving::ask_to_save;
use crate::ui::{NameQuestion, ask_name};

const FIRST_WORKSPACE: &str = "My Workspace";

impl ApiClient {
    pub fn handle_create_workspace(
        &mut self,
        _: &CreateWorkspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let titlebar = self.titlebar.clone();
        ask_name(
            NameQuestion {
                title: "Create Workspace",
                note: "A workspace keeps your requests and environments together.".into(),
                placeholder: "Workspace name",
                confirm_label: "Create",
            },
            window,
            cx,
            move |name, window, cx| {
                titlebar.update(cx, |titlebar, cx| titlebar.create_workspace(name, window, cx))
            },
        );
    }

    pub fn request_switch(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.titlebar.read(cx).workspace();
        if current.is_some_and(|(current, _)| current == name) {
            return;
        }
        self.leave_for(
            &name.clone(),
            move |client, window, cx| {
                client.titlebar.update(cx, |titlebar, cx| {
                    titlebar.switch_workspace_named(&name, window, cx);
                });
            },
            window,
            cx,
        );
    }

    pub fn request_create(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_for(
            &name.clone(),
            move |client, window, cx| {
                client
                    .titlebar
                    .update(cx, |titlebar, cx| titlebar.add_workspace(&name, window, cx));
            },
            window,
            cx,
        );
    }

    pub fn leave_for(
        &mut self,
        workspace: &str,
        leave: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let destination = fs::workspace::config_dir().join(workspace);
        let names = self
            .tab_manager
            .read(cx)
            .unsaved_names(Some(&destination), cx);
        if names.is_empty() {
            return leave(self, window, cx);
        }
        let leave = Rc::new(leave);
        let saving = (cx.weak_entity(), leave.clone(), destination);
        let discarding = cx.weak_entity();
        ask_to_save(
            &names,
            "before switching workspace",
            move |window, cx| {
                let (client, leave, destination) = &saving;
                let _ = client.update(cx, |client, cx| {
                    let saved = client.tab_manager.update(cx, |tabs, cx| {
                        tabs.save_unsaved(Some(destination), window, cx)
                    });
                    if saved {
                        leave(client, window, cx);
                    }
                });
            },
            move |window, cx| {
                let _ = discarding.update(cx, |client, cx| leave(client, window, cx));
            },
            window,
            cx,
        );
    }

    pub fn start_first_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_manager.update(cx, |tabs, cx| {
            if tabs.open_requests().is_empty() {
                tabs.open_untitled_request(window, cx);
            }
        });
    }

    pub fn ask_request_name(
        &mut self,
        request: Entity<RequestPlayground>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let destination = self
            .titlebar
            .read(cx)
            .workspace()
            .map_or(FIRST_WORKSPACE.to_string(), |(name, _)| name);
        let client = cx.weak_entity();
        ask_name(
            NameQuestion {
                title: "Save Request",
                note: format!("Saves to {destination}.").into(),
                placeholder: "Request name",
                confirm_label: "Save",
            },
            window,
            cx,
            move |name, window, cx| {
                client
                    .update(cx, |client, cx| client.save_request_as(&request, name, window, cx))
                    .unwrap_or_else(|err| Err(err.to_string()))
            },
        );
    }

    fn save_request_as(
        &mut self,
        request: &Entity<RequestPlayground>,
        typed: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let name = fs::file_name::clean_request(typed)?;
        let workspace = self.titlebar.update(cx, |titlebar, cx| {
            titlebar.ensure_workspace(FIRST_WORKSPACE, window, cx)
        })?;
        let path = fs::request::file(&name, &workspace).map_err(|err| match err.kind() {
            std::io::ErrorKind::AlreadyExists => format!("\"{name}\" already exists"),
            _ => err.to_string(),
        })?;
        let method = request.update(cx, |request, cx| {
            request.rename_file(name.clone(), path.clone(), cx);
            request.save(window, cx);
            request.method(cx)
        });
        self.file_panel.update(cx, |files, cx| {
            files.include_saved(Path::new(&workspace), &name, path, &method, cx);
        });
        self.tab_manager.update(cx, |tabs, cx| tabs.match_files(cx));
        Ok(())
    }
}
