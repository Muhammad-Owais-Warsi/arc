use std::path::{Path, PathBuf};

use gpui_kit::*;

use super::{Outcome, import_file};
use crate::env::Environments;
use crate::file_panel::FilePanel;
use crate::file_panel::model::DirTree;
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::prompt::{Choice, Link, notice, prompt};

const NO_WORKSPACE: &str = "Open a workspace first, then import into it.";

#[derive(Clone, Copy)]
pub enum Source {
    Postman,
    OpenApi,
    Bruno,
}

impl Source {
    fn title(self) -> &'static str {
        match self {
            Source::Postman => "Import from Postman",
            Source::OpenApi => "Import from OpenAPI",
            Source::Bruno => "Import from Bruno",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Source::Postman => &["json"],
            Source::OpenApi => &["json", "yaml", "yml"],
            Source::Bruno => &["json", "yml", "yaml", "bru"],
        }
    }

    fn filter(self) -> &'static str {
        match self {
            Source::Postman => "Postman collection or environment",
            Source::OpenApi => "OpenAPI or Swagger file",
            Source::Bruno => "Bruno collection: bruno.json, opencollection.yml or an export",
        }
    }
}

#[derive(Clone)]
pub struct Targets {
    pub files: Entity<FilePanel>,
    pub environments: Entity<Environments>,
}

struct Finished {
    path: PathBuf,
    result: Result<Outcome, String>,
    tree: Option<DirTree>,
}

impl Targets {
    pub fn pick(self, source: Source, window: &mut Window, cx: &mut App) {
        window
            .spawn(cx, async move |cx| {
                let Some(picked) = rfd::AsyncFileDialog::new()
                    .set_title(source.title())
                    .add_filter(source.filter(), source.extensions())
                    .pick_files()
                    .await
                else {
                    return;
                };
                let paths = picked.iter().map(|file| file.path().to_path_buf()).collect();
                let _ = cx.update(|window, cx| self.import(paths, window, cx));
            })
            .detach();
    }

    pub fn import(&self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut App) {
        if paths.is_empty() {
            return;
        }
        let Some(workspace) = self.files.read(cx).workspace_path() else {
            prompt(window, cx, "Couldn't import", Some(NO_WORKSPACE.into()), vec![Choice::new("OK", |_, _| {})]);
            return;
        };
        ToastRoot::show(cx, ToastVariant::Info, "Importing…".into());
        let targets = self.clone();
        window
            .spawn(cx, async move |cx| {
                let finished = cx
                    .background_executor()
                    .spawn(async move { paths.into_iter().map(|path| run(path, &workspace)).collect::<Vec<_>>() })
                    .await;
                let _ = cx.update(|window, cx| {
                    ToastRoot::hide(cx);
                    let results = finished
                        .into_iter()
                        .map(|done| {
                            targets.show_in_panels(&done, cx);
                            (done.path, done.result)
                        })
                        .collect();
                    show(results, window, cx);
                });
            })
            .detach();
    }

    pub async fn import_for_agent(&self, path: &str, cx: &mut AsyncWindowContext) -> Result<String, String> {
        let workspace = cx
            .update(|_, cx| self.files.read(cx).workspace_path())
            .ok()
            .flatten()
            .ok_or_else(|| NO_WORKSPACE.to_string())?;
        let path = PathBuf::from(path.trim());
        let done = cx
            .background_executor()
            .spawn(async move { run(path, &workspace) })
            .await;
        let _ = cx.update(|_, cx| self.show_in_panels(&done, cx));
        done.result.map(|outcome| outcome.for_agent())
    }

    fn show_in_panels(&self, done: &Finished, cx: &mut App) {
        if let (Ok(Outcome::Collection { written, .. }), Some(tree)) = (&done.result, &done.tree) {
            let folder = written.folder.clone();
            let tree = tree.clone();
            self.files
                .update(cx, |files, cx| files.include_folder(&folder, tree, cx));
        }
        if done.result.is_ok() {
            self.environments.update(cx, |panel, cx| panel.refresh(cx));
        }
    }
}

fn run(path: PathBuf, workspace: &Path) -> Finished {
    let result = import_file(&path, workspace);
    let tree = match &result {
        Ok(Outcome::Collection { written, .. }) => Some(FilePanel::read_dir_to_nodes(&written.folder)),
        _ => None,
    };
    Finished { path, result, tree }
}

fn show(results: Vec<(PathBuf, Result<Outcome, String>)>, window: &mut Window, cx: &mut App) {
    let left_out = results
        .iter()
        .find_map(|(_, result)| result.as_ref().ok().and_then(Outcome::left_out_of));
    let (title, detail) = match results.as_slice() {
        [] => return,
        [(_, Ok(outcome))] => (outcome.title(), outcome.detail()),
        [(path, Err(reason))] => (format!("Couldn't import {}", file_name(path)), reason.clone()),
        many => {
            let done = many.iter().filter(|(_, result)| result.is_ok()).count();
            let lines: Vec<String> = many
                .iter()
                .map(|(path, result)| match result {
                    Ok(outcome) => outcome.title(),
                    Err(reason) => format!("{}: {reason}", file_name(path)),
                })
                .collect();
            (format!("Imported {done} of {} files", many.len()), lines.join("\n"))
        }
    };
    let link = left_out.map(|format| Link::new("What isn't supported yet", format.limits()));
    notice(window, cx, title, detail, link);
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
