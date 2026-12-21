use std::path::{Path, PathBuf};

use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::*;
use serde_json::json;

use crate::auth::{Auth, AuthEvent};
use crate::dock::tabs::Playground;
use crate::fs;
use crate::fs::folder::FolderFile;
use crate::toast::{ToastRoot, ToastVariant};

pub enum FolderPageEvent {
    Saved,
    OpenFolder(PathBuf, String),
}

impl EventEmitter<FolderPageEvent> for FolderPage {}

pub struct FolderPage {
    pub(super) path: PathBuf,
    pub(super) name: SharedString,
    pub(super) auth: Entity<Auth>,
    focus: FocusHandle,
}

impl FolderPage {
    pub fn new(path: PathBuf, name: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = cx.new(|cx| Auth::new(window, cx));
        let saved = fs::folder::read(&path);
        auth.update(cx, |auth, cx| {
            auth.load_from_json(&json!({ "auth": saved.auth }), window, cx)
        });
        cx.subscribe_in(&auth, window, |page: &mut Self, _, event, _, cx| match event {
            AuthEvent::Changed => page.save(cx),
            AuthEvent::OpenFolder { path, name } => {
                cx.emit(FolderPageEvent::OpenFolder(path.clone(), name.clone()))
            }
        })
        .detach();
        let mut page = Self {
            path,
            name: name.into(),
            auth,
            focus: cx.focus_handle(),
        };
        page.refresh_inherited(cx);
        page
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = fs::folder::read(&self.path);
        self.auth.update(cx, |auth, cx| {
            auth.load_from_json(&json!({ "auth": saved.auth }), window, cx)
        });
        self.refresh_inherited(cx);
    }

    pub fn follow_move(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let Ok(rest) = self.path.strip_prefix(from) else {
            return;
        };
        self.path = to.join(rest);
        if let Some(name) = self.path.file_name() {
            self.name = name.to_string_lossy().into_owned().into();
        }
        self.refresh_inherited(cx);
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let file = FolderFile {
            auth: self.auth.read(cx).credentials(cx),
        };
        match fs::folder::write(&self.path, &file) {
            Ok(()) => cx.emit(FolderPageEvent::Saved),
            Err(err) => ToastRoot::show_detail(
                cx,
                ToastVariant::Error,
                "Could not save folder settings".into(),
                err.to_string().into(),
            ),
        }
    }

    pub fn refresh_inherited(&mut self, cx: &mut Context<Self>) {
        let Some(root) = fs::workspace::root() else {
            return;
        };
        let parent = self.path.parent().filter(|_| self.path != root);
        let above = parent.map(|parent| parent.to_path_buf());
        let inherited = match above {
            Some(start) => crate::auth::Inherited::above(&start, &root),
            None => crate::auth::Inherited {
                scheme: "",
                folder: None,
            },
        };
        self.auth
            .update(cx, |auth, cx| auth.set_inherited(inherited, cx));
    }
}

impl Panel for FolderPage {
    fn panel_name(&self) -> &'static str {
        "folder-settings"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for FolderPage {}

impl Focusable for FolderPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for FolderPage {
    fn tab_label(&self, _: &App) -> SharedString {
        self.name.clone()
    }
}
