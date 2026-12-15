use std::path::PathBuf;

use gpui_kit::component::input::{InlineToken, InputContent};
use gpui_kit::*;

use super::attachment::{Attachment, IMAGE_EXTENSIONS};
use super::mention::{self, Mention, MentionKind};
use super::message::{Mentioned, Message};
use super::panel_model::AgentPanel;
use super::report;
use crate::toast::{ToastRoot, ToastVariant};

const SUGGESTION_LIMIT: usize = 50;
const RECENT_LIMIT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Files,
    Folders,
    Images,
}

pub enum Suggestion {
    Recent(Attachment),
    Saved(Attachment),
    Workspace,
    Browse(Place),
    Command { name: String, description: String },
}

pub struct Suggestions {
    pub items: Vec<Suggestion>,
    pub selected: usize,
    pub scroll: ScrollHandle,
    mention: Mention,
}

enum Incoming {
    Path(PathBuf),
    Picture(Image),
}

impl Incoming {
    fn load(self) -> Result<Attachment, String> {
        match self {
            Self::Path(path) => Attachment::from_path(&path),
            Self::Picture(image) => Attachment::from_image(image),
        }
    }
}

impl AgentPanel {
    pub fn attachment(&self, id: &str) -> Option<&Attachment> {
        self.attached.get(id)
    }

    pub fn suggestions(&self) -> Option<&Suggestions> {
        self.suggestions.as_ref()
    }

    pub fn begin_mention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_composer(window, cx);
        self.space_before_caret(window, cx);
        self.browsing_workspace = true;
        self.composer
            .update(cx, |composer, cx| composer.replace("@", window, cx));
        self.refresh_suggestions(cx);
    }

    fn space_before_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |composer, cx| {
            let before = &composer.value()[..composer.selected_range().start];
            let touching = before
                .chars()
                .next_back()
                .is_some_and(|last| !last.is_whitespace());
            if touching {
                composer.replace(" ", window, cx);
            }
        });
    }

    pub(super) fn refresh_suggestions(&mut self, cx: &mut Context<Self>) {
        let composer = self.composer.read(cx);
        let found = mention::mention_at(&composer.value(), composer.cursor()).filter(|mention| {
            let settled = |start| composer.tokens().iter().any(|span| span.range().start == start);
            !settled(mention.span.start)
        });
        let Some(mention) = found else {
            self.browsing_workspace = false;
            return self.dismiss_suggestions(cx);
        };
        let items = match mention.kind {
            MentionKind::Command => self.matching_commands(&mention.partial),
            MentionKind::Attachment if mention.partial.is_empty() && !self.browsing_workspace => {
                self.starting_points(cx)
            }
            MentionKind::Attachment => self.matching_saved(&mention.partial, cx),
        };
        self.suggestions = (!items.is_empty()).then(|| Suggestions {
            mention,
            items,
            selected: 0,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    fn matching_commands(&self, partial: &str) -> Vec<Suggestion> {
        self.thread
            .commands
            .iter()
            .filter(|command| mention::matches(partial, &command.name))
            .take(SUGGESTION_LIMIT)
            .map(|command| Suggestion::Command {
                name: command.name.clone(),
                description: command.description.clone(),
            })
            .collect()
    }

    fn matching_saved(&self, partial: &str, cx: &App) -> Vec<Suggestion> {
        self.saved_attachments(cx)
            .into_iter()
            .filter(|attachment| mention::matches(partial, &attachment.location))
            .take(SUGGESTION_LIMIT)
            .map(Suggestion::Saved)
            .collect()
    }

    pub(super) fn saved_attachments(&self, cx: &App) -> Vec<Attachment> {
        report::tree_paths(&self.file_panel.read(cx).snapshot())
            .iter()
            .map(|(_, path, is_file)| Attachment::saved(path, *is_file))
            .collect()
    }

    fn starting_points(&self, cx: &App) -> Vec<Suggestion> {
        let open = self.tab_manager.read(cx).open_requests();
        report::tree_paths(&self.file_panel.read(cx).snapshot())
            .iter()
            .filter(|(id, _, is_file)| *is_file && open.iter().any(|(tab, _)| tab == id))
            .take(RECENT_LIMIT)
            .map(|(_, path, _)| Suggestion::Recent(Attachment::saved(path, true)))
            .chain([
                Suggestion::Workspace,
                Suggestion::Browse(Place::Files),
                Suggestion::Browse(Place::Folders),
                Suggestion::Browse(Place::Images),
            ])
            .collect()
    }

    pub fn dismiss_suggestions(&mut self, cx: &mut Context<Self>) {
        if self.suggestions.take().is_some() {
            cx.notify();
        }
    }

    pub fn step_suggestion(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.suggestions {
            let count = open.items.len() as isize;
            open.selected = (open.selected as isize + delta).rem_euclid(count) as usize;
            open.scroll.scroll_to_item(open.selected);
            cx.notify();
        }
    }

    pub fn accept_suggestion(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut open) = self.suggestions.take() else {
            return;
        };
        if ix >= open.items.len() {
            return;
        }
        let item = open.items.swap_remove(ix);
        if matches!(item, Suggestion::Workspace) {
            self.browsing_workspace = true;
            self.focus_composer(window, cx);
            return self.refresh_suggestions(cx);
        }
        self.composer.update(cx, |composer, cx| {
            composer.set_selected_range(open.mention.span.clone(), cx);
        });
        match item {
            Suggestion::Recent(attachment) | Suggestion::Saved(attachment) => {
                self.insert(attachment, window, cx);
            }
            Suggestion::Command { name, .. } => self.composer.update(cx, |composer, cx| {
                composer.replace(format!("/{name} "), window, cx);
            }),
            Suggestion::Browse(place) => {
                self.composer
                    .update(cx, |composer, cx| composer.replace("", window, cx));
                self.browse(place, window, cx);
            }
            Suggestion::Workspace => {}
        }
        self.browsing_workspace = false;
        self.suggestions = None;
        self.focus_composer(window, cx);
        cx.notify();
    }

    fn insert(&mut self, attachment: Attachment, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.remember(attachment);
        self.composer.update(cx, |composer, cx| {
            if composer.replace_with_token(token, window, cx).is_ok() {
                composer.replace(" ", window, cx);
            }
        });
    }

    fn remember(&mut self, attachment: Attachment) -> InlineToken {
        self.attachment_count += 1;
        let id = SharedString::from(self.attachment_count.to_string());
        let token = InlineToken::new(id.clone(), attachment.mention())
            .with_label(attachment.name.clone());
        self.attached.insert(id, attachment);
        token
    }

    pub fn browse(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let dialog = rfd::AsyncFileDialog::new();
            let picked = match place {
                Place::Files => dialog.pick_files().await,
                Place::Folders => dialog.pick_folders().await,
                Place::Images => {
                    let images = dialog.add_filter("Images", &IMAGE_EXTENSIONS);
                    images.pick_files().await
                }
            };
            let paths = picked.into_iter().flatten();
            let incoming = paths
                .map(|handle| Incoming::Path(handle.path().to_path_buf()))
                .collect();
            let _ = this.update_in(cx, |this, window, cx| this.attach(incoming, window, cx));
        })
        .detach();
    }

    pub fn attach_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let incoming = paths.iter().cloned().map(Incoming::Path).collect();
        self.attach(incoming, window, cx);
    }

    pub fn paste(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let has_text = item
            .entries()
            .iter()
            .any(|entry| matches!(entry, ClipboardEntry::String(text) if !text.text().is_empty()));
        let mut incoming = Vec::new();
        for entry in item.entries() {
            match entry {
                ClipboardEntry::ExternalPaths(paths) => {
                    incoming.extend(paths.paths().iter().cloned().map(Incoming::Path));
                }
                ClipboardEntry::Image(image) if !has_text => {
                    incoming.push(Incoming::Picture(image.clone()));
                }
                _ => {}
            }
        }
        let taken = !incoming.is_empty();
        self.attach(incoming, window, cx);
        taken
    }

    fn attach(&mut self, incoming: Vec<Incoming>, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_composer(window, cx);
        if incoming.is_empty() {
            return;
        }
        let loading = cx.background_spawn(async move {
            incoming
                .into_iter()
                .map(Incoming::load)
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update_in(cx, |this, window, cx| {
                for result in loaded {
                    match result {
                        Ok(attachment) => {
                            this.space_before_caret(window, cx);
                            this.insert(attachment, window, cx);
                        }
                        Err(reason) => ToastRoot::show(cx, ToastVariant::Error, reason.into()),
                    }
                }
                this.focus_composer(window, cx);
            });
        })
        .detach();
    }

    fn draft(&self, cx: &App) -> Message {
        let composer = self.composer.read(cx);
        let mentions = composer
            .tokens()
            .iter()
            .filter_map(|span| {
                Some(Mentioned {
                    span: span.range(),
                    attachment: self.attached.get(span.token().id())?.clone(),
                })
            })
            .collect();
        Message::new(&composer.value(), mentions)
    }

    pub(super) fn take_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Message {
        let draft = self.draft(cx);
        self.attached.clear();
        self.suggestions = None;
        self.composer
            .update(cx, |composer, cx| composer.set_value("", window, cx));
        draft
    }

    pub(super) fn give_back(
        &mut self,
        message: Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let restored = message.followed_by(self.take_draft(window, cx));
        let mut content = InputContent::new(restored.text);
        for mentioned in restored.mentions {
            let token = self.remember(mentioned.attachment);
            if let Ok(with_token) = content.clone().with_token(mentioned.span, token) {
                content = with_token;
            }
        }
        self.composer
            .update(cx, |composer, cx| composer.set_value(content, window, cx));
        cx.notify();
    }
}
