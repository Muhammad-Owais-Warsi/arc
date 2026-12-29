use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::button::Button;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffFile, DiffGutterMarker, DiffFileStatus, DiffHunkSeparator, DiffLinePosition, DiffMode, DiffSide,
    DiffState,
};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, Theme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::GitPanel;
use super::row::{line_counts, shown};
use crate::dock::tabs::Playground;
use crate::git::changes::Lines;
use crate::git::hunks::{Change, Side};
use crate::git::repo::Repo;
use crate::response::json_paint::paint;
use crate::ui::tick_box::tri_box;
use crate::ui::{EDITOR_TRACK, GhostButton, IconName, editor_look, filled, rem_scope};

const CODE_REM: f32 = 16.;
const FAINT: f32 = 0.6;
const ACTIONS_INSET: Pixels = px(16.);
const ACTIONS_MARKER: &str = "diff-change-actions";
const RESTING_MARKER: &str = "diff-change-resting";
const COVERED_CHEVRON: Pixels = px(28.);
const TITLE: &str = "Uncommitted Changes";

#[derive(Clone)]
struct Shown {
    change: Change,
    staged: bool,
}
const REQUEST_LANGUAGE: &str = "json";

pub type OpenFile = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct DiffTarget {
    pub panel: WeakEntity<GitPanel>,
    pub repo: Repo,
    pub focus: Option<String>,
}

pub struct DiffPage {
    target: DiffTarget,
    open: OpenFile,
    diff: Entity<DiffState>,
    problem: Option<String>,
    shown_changes: String,
    shown_diff: String,
    changes: Rc<Vec<Shown>>,
    hovered: Option<usize>,
    gutter_left: Rc<Cell<Pixels>>,
    body_right: Rc<Cell<Pixels>>,
    focus: FocusHandle,
    reading: Option<Task<()>>,
    painting_json: bool,
    _activation: Subscription,
    _theme: Subscription,
    _panel: Option<Subscription>,
}

impl DiffPage {
    pub fn new(target: DiffTarget, open: OpenFile, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.reload(cx);
            }
        });
        let diff = cx.new(|cx| DiffState::new(Vec::new(), cx));
        cx.observe(&diff, |_, _, cx| cx.notify()).detach();
        let theme = cx.observe_global::<Theme>(|this, cx| {
            if this.painting_json {
                let highlighter = json_highlighter(cx);
                this.diff.update(cx, |diff, cx| diff.set_syntax_highlighter(highlighter, cx));
            }
        });
        let mut page = Self {
            target,
            open,
            diff,
            problem: None,
            shown_changes: String::new(),
            shown_diff: String::new(),
            changes: Rc::default(),
            hovered: None,
            gutter_left: Rc::default(),
            body_right: Rc::default(),
            focus: cx.focus_handle(),
            reading: None,
            painting_json: false,
            _activation: activation,
            _theme: theme,
            _panel: None,
        };
        page.watch_panel(cx);
        page.reload(cx);
        page
    }

    pub fn show(&mut self, target: DiffTarget, open: OpenFile, cx: &mut Context<Self>) {
        self.target = target;
        self.open = open;
        self.watch_panel(cx);
        self.reload(cx);
    }

    fn watch_panel(&mut self, cx: &mut Context<Self>) {
        self._panel = self.target.panel.upgrade().map(|panel| {
            cx.observe(&panel, |this, panel, cx| {
                if !panel.read(cx).busy() && this.changes_fingerprint(cx) != this.shown_changes {
                    this.reload(cx);
                }
                cx.notify();
            })
        });
    }

    fn changes_fingerprint(&self, cx: &App) -> String {
        self.target
            .panel
            .upgrade()
            .map(|panel| {
                let panel = panel.read(cx);
                let entries: String = panel
                    .changes()
                    .entries
                    .iter()
                    .map(|entry| format!("{}:{}:{}\n", entry.path, entry.lines.added, entry.lines.removed))
                    .collect();
                format!("{}\n{entries}", panel.generation())
            })
            .unwrap_or_default()
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.shown_changes = self.changes_fingerprint(cx);
        let repo = self.target.repo.clone();
        let reading = cx.background_spawn(async move {
            let found = repo.uncommitted()?;
            let changes: Vec<Shown> = found.changes.into_iter().map(|(change, staged)| Shown { change, staged }).collect();
            let shown: String = found.shown.split_inclusive('\n').filter(|line| !line.starts_with("\\ ")).collect();
            let files = DiffFile::parse(&shown).map_err(|err| err.to_string())?;
            let files: Vec<DiffFile> = files.into_iter().map(with_language).collect();
            Ok::<_, String>((shown, files, changes))
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let found = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                match found {
                    Ok((shown, files, changes)) => {
                        this.problem = None;
                        this.hovered = this.hovered.filter(|ix| *ix < changes.len());
                        this.changes = Rc::new(changes);
                        let focus = this.target.focus.take();
                        if shown == this.shown_diff {
                            if let Some(path) = focus {
                                this.diff.update(cx, |diff, cx| diff.scroll_to_file(&path, cx));
                            }
                            cx.notify();
                            return;
                        }
                        this.shown_diff = shown;
                        this.paint_json_when_all_json(&files, cx);
                        this.diff.update(cx, |diff, cx| {
                            diff.set_files(files, cx);
                            if let Some(path) = focus {
                                diff.scroll_to_file(&path, cx);
                            }
                        });
                    }
                    Err(problem) => {
                        this.shown_diff.clear();
                        this.problem = Some(problem);
                        this.changes = Rc::default();
                        this.hovered = None;
                        this.diff.update(cx, |diff, cx| diff.set_files(Vec::new(), cx));
                    }
                }
                cx.notify();
            });
        }));
    }

    fn paint_json_when_all_json(&mut self, files: &[DiffFile], cx: &mut Context<Self>) {
        let all_json = !files.is_empty() && files.iter().all(|file| file.language() == REQUEST_LANGUAGE);
        if all_json == self.painting_json {
            return;
        }
        self.painting_json = all_json;
        let highlighter = all_json.then(|| json_highlighter(cx));
        self.diff.update(cx, |diff, cx| match highlighter {
            Some(highlighter) => diff.set_syntax_highlighter(highlighter, cx),
            None => diff.clear_syntax_highlighter(cx),
        });
    }

    fn lines(&self, cx: &App) -> Lines {
        let files = self.diff.read(cx).files();
        Lines {
            added: files.iter().map(|file| file.additions() as u32).sum(),
            removed: files.iter().map(|file| file.deletions() as u32).sum(),
        }
    }

    fn set_mode(&mut self, mode: DiffMode, cx: &mut Context<Self>) {
        self.diff.update(cx, |diff, cx| diff.set_mode(mode, cx));
    }

    fn toggle_all_files(&mut self, cx: &mut Context<Self>) {
        let collapse = !self.all_collapsed(cx);
        self.diff.update(cx, |diff, cx| diff.set_all_files_collapsed(collapse, cx));
    }

    fn all_collapsed(&self, cx: &App) -> bool {
        let diff = self.diff.read(cx);
        !diff.files().is_empty() && diff.files().iter().all(|file| diff.is_file_collapsed(file.path()))
    }

    fn hover(&mut self, position: Option<&DiffLinePosition>, cx: &mut Context<Self>) {
        let Some(position) = position else {
            return;
        };
        let side = match position.side() {
            DiffSide::Original => Side::Old,
            DiffSide::Modified => Side::New,
        };
        let found = self
            .changes
            .iter()
            .position(|shown| shown.change.path == position.path().as_ref() && shown.change.covers(side, position.line()));
        if found != self.hovered {
            self.hovered = found;
            cx.notify();
        }
    }

    fn hovered(&self) -> Option<&Shown> {
        self.hovered.and_then(|ix| self.changes.get(ix))
    }

    fn act(&mut self, action: ChangeAction, cx: &mut Context<Self>) {
        let Some(shown) = self.hovered().cloned() else {
            return;
        };
        let change = shown.change;
        let _ = self.target.panel.update(cx, |panel, cx| match action {
            ChangeAction::Stage => panel.stage_change(change, cx),
            ChangeAction::Unstage => panel.unstage_change(change, cx),
            ChangeAction::Restore => panel.restore_change(change, cx),
        });
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let divider = theme.border;
        let mode = self.diff.read(cx).mode();
        let has_changes = self.diff.read(cx).files().iter().any(DiffFile::has_changes);
        let panel = self.target.panel.upgrade();
        let all_staged = panel.as_ref().is_some_and(|panel| panel.read(cx).changes().all_staged());
        let can_commit = panel.as_ref().is_some_and(|panel| panel.read(cx).can_commit(cx));
        let hovered = self.hovered().map(|shown| shown.staged);
        let collapsed = self.all_collapsed(cx);
        let stage_panel = self.target.panel.clone();
        let commit_panel = self.target.panel.clone();
        let divider_line = move || div().w(px(1.)).h(rems(1.)).bg(divider);
        h_flex()
            .flex_none()
            .h(rems(2.5))
            .px_2()
            .gap_1p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .flex_1()
                    .gap_0p5()
                    .child(
                        Button::new("diff-fold-all")
                            .ghost_on_panel(cx)
                            .small()
                            .icon(if collapsed { IconName::ChevronsUpDown } else { IconName::ChevronsDownUp })
                            .disabled(!has_changes)
                            .tooltip(if collapsed { "Expand All Files" } else { "Collapse All Files" })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_all_files(cx))),
                    )
                    .child(
                        Button::new("diff-unified")
                            .ghost_on_panel(cx)
                            .small()
                            .icon(mode_icon(IconName::DiffUnified, mode == DiffMode::Unified, cx))
                            .tooltip("Unified")
                            .on_click(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Unified, cx))),
                    )
                    .child(
                        Button::new("diff-split")
                            .ghost_on_panel(cx)
                            .small()
                            .icon(mode_icon(IconName::DiffSplit, mode == DiffMode::Split, cx))
                            .tooltip("Split")
                            .on_click(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Split, cx))),
                    ),
            )
            .when(has_changes, |bar| bar.child(line_counts(self.lines(cx), cx)).child(divider_line()))
            .child(
                h_flex()
                    .gap_0p5()
                    .child(
                        Button::new("diff-previous")
                            .ghost_on_panel(cx)
                            .small()
                            .icon(IconName::ArrowUp)
                            .disabled(!has_changes)
                            .tooltip("Go to Previous Change")
                            .on_click(cx.listener(|this, _, _, cx| this.diff.update(cx, |diff, cx| diff.previous_change(cx)))),
                    )
                    .child(
                        Button::new("diff-next")
                            .ghost_on_panel(cx)
                            .small()
                            .icon(IconName::ArrowDown)
                            .disabled(!has_changes)
                            .tooltip("Go to Next Change")
                            .on_click(cx.listener(|this, _, _, cx| this.diff.update(cx, |diff, cx| diff.next_change(cx)))),
                    ),
            )
            .child(divider_line())
            .child(
                h_flex()
                    .gap_0p5()
                    .child(
                        Button::new("diff-stage-change")
                            .ghost_on_panel(cx)
                            .small()
                            .label("Stage")
                            .disabled(hovered != Some(false))
                            .tooltip("Stage the change under the pointer")
                            .on_click(cx.listener(|this, _, _, cx| this.act(ChangeAction::Stage, cx))),
                    )
                    .child(
                        Button::new("diff-unstage-change")
                            .ghost_on_panel(cx)
                            .small()
                            .label("Unstage")
                            .disabled(hovered != Some(true))
                            .tooltip("Unstage the change under the pointer")
                            .on_click(cx.listener(|this, _, _, cx| this.act(ChangeAction::Unstage, cx))),
                    ),
            )
            .child(divider_line())
            .child(
                Button::new("diff-stage-all")
                    .ghost_on_panel(cx)
                    .small()
                    .min_w(rems(6.5))
                    .label(if all_staged { "Unstage All" } else { "Stage All" })
                    .disabled(!has_changes)
                    .on_click(move |_, _, cx| {
                        let _ = stage_panel.update(cx, |panel, cx| panel.toggle_all(cx));
                    }),
            )
            .child(divider_line())
            .child(
                Button::new("diff-commit")
                    .ghost_on_panel(cx)
                    .small()
                    .label("Commit")
                    .disabled(!can_commit)
                    .tooltip(if can_commit { "Commit" } else { "Write a commit message in the Git panel first" })
                    .on_click(move |_, window, cx| {
                        let _ = commit_panel.update(cx, |panel, cx| panel.commit(window, cx));
                    }),
            )
    }

    fn render_body(&self, rem: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        if let Some(problem) = &self.problem {
            return centered(problem.clone().into(), muted).into_any_element();
        }
        if !self.diff.read(cx).files().iter().any(DiffFile::has_changes) {
            let note = if self.reading.is_some() { "" } else { "No uncommitted changes" };
            return centered(note.into(), muted).into_any_element();
        }
        let folded: HashSet<String> = {
            let diff = self.diff.read(cx);
            diff.files().iter().map(|file| file.path().to_string()).filter(|path| diff.is_file_collapsed(path)).collect()
        };
        let header = Header { panel: self.target.panel.clone(), diff: self.diff.downgrade(), folded: Rc::new(folded), open: self.open.clone(), rem, muted };
        let marker = match self.hovered() {
            Some(shown) => {
                let (side, line) = shown.change.first_line();
                let side = match side {
                    Side::Old => DiffSide::Original,
                    Side::New => DiffSide::Modified,
                };
                DiffGutterMarker::new(ACTIONS_MARKER, DiffLinePosition::new(shown.change.path.clone(), side, line))
            }
            None => DiffGutterMarker::new(RESTING_MARKER, DiffLinePosition::new("", DiffSide::Modified, 0)),
        };
        let wrapping = self.diff.read(cx).mode() == DiffMode::Split;
        let reach = self.body_right.get() - self.gutter_left.get() - ACTIONS_INSET;
        let gutter_left = self.gutter_left.clone();
        let staged = self.hovered().is_some_and(|shown| shown.staged);
        let page = cx.weak_entity();
        let hovering = page.clone();
        let diff = Diff::new(&self.diff)
            .hunk_separator(DiffHunkSeparator::Simple)
            .change_indicator(DiffChangeIndicator::Bars)
            .soft_wrap(wrapping)
            .render_header(move |file, _, cx| header.render(file, cx))
            .on_line_hover(move |position, _, cx| {
                let _ = hovering.update(cx, |page, cx| page.hover(position, cx));
            })
            .gutter_markers([marker])
            .render_gutter_marker(move |marker, _, cx| match *marker.id() == ElementId::from(ACTIONS_MARKER) {
                true => floating_actions(Floating { page: page.clone(), staged, reach, gutter_left: gutter_left.clone(), rem }, cx),
                false => div().into_any_element(),
            })
            .border_0()
            .size_full();
        let track_edge = div().absolute().top_0().bottom_0().right(EDITOR_TRACK).w(px(1.)).bg(cx.theme().border.opacity(FAINT));
        div().relative().size_full().child(editor_look(rem_scope(px(CODE_REM), diff))).child(track_edge).into_any_element()
    }
}

#[derive(Clone, Copy)]
enum ChangeAction {
    Stage,
    Unstage,
    Restore,
}

struct Floating {
    page: WeakEntity<DiffPage>,
    staged: bool,
    reach: Pixels,
    gutter_left: Rc<Cell<Pixels>>,
    rem: Pixels,
}

fn floating_actions(floating: Floating, cx: &App) -> AnyElement {
    let Floating { page, staged, reach, gutter_left, rem } = floating;
    let measured = page.clone();
    let actions = rem_scope(rem, change_actions(page, staged, cx));
    div()
        .size_full()
        .child(deferred(h_flex().w(reach).justify_end().child(actions)).with_priority(1))
        .child(
            canvas(
                move |bounds, _, cx| {
                    if gutter_left.get() != bounds.left() {
                        gutter_left.set(bounds.left());
                        refresh_later(measured, cx);
                    }
                },
                |_, _, _, _| {},
            )
            .size_full(),
        )
        .into_any_element()
}

fn refresh_later(page: WeakEntity<DiffPage>, cx: &mut App) {
    cx.defer(move |cx| {
        let _ = page.update(cx, |_, cx| cx.notify());
    });
}

fn change_actions(page: WeakEntity<DiffPage>, staged: bool, cx: &App) -> impl IntoElement {
    let restoring = page.clone();
    let (label, action) = if staged { ("Unstage", ChangeAction::Unstage) } else { ("Stage", ChangeAction::Stage) };
    h_flex()
        .gap_1()
        .pt_1()
        .font_family(cx.theme().font_family.clone())
        .child(filled(
            Button::new("diff-change-stage").xsmall().label(label).on_click(move |_, _, cx| {
                let _ = page.update(cx, |page, cx| page.act(action, cx));
            }),
            cx,
        ))
        .child(filled(
            Button::new("diff-change-restore").xsmall().label("Restore").on_click(move |_, _, cx| {
                let _ = restoring.update(cx, |page, cx| page.act(ChangeAction::Restore, cx));
            }),
            cx,
        ))
}

struct Header {
    panel: WeakEntity<GitPanel>,
    diff: WeakEntity<DiffState>,
    folded: Rc<HashSet<String>>,
    open: OpenFile,
    rem: Pixels,
    muted: Hsla,
}

impl Header {
    fn fold_button(&self, path: &str, cx: &App) -> impl IntoElement {
        let collapsed = self.folded.contains(path);
        let (diff, path) = (self.diff.clone(), path.to_string());
        Button::new(SharedString::from(format!("diff-fold-{path}")))
            .ghost_on_panel(cx)
            .xsmall()
            .icon(if collapsed { IconName::ChevronRight } else { IconName::ChevronDown })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let _ = diff.update(cx, |diff, cx| diff.set_file_collapsed(&path, !collapsed, cx));
            })
    }

    fn render(&self, file: &DiffFile, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let path = file.path().to_string();
        let (folder, name) = match path.rsplit_once('/') {
            Some((folder, name)) => (format!("{folder}/"), name.to_string()),
            None => (String::new(), path.clone()),
        };
        let lines = Lines { added: file.additions() as u32, removed: file.deletions() as u32 };
        let git = crate::ui::git_colors(cx);
        let name_color = match file.status() {
            DiffFileStatus::Added => git.added,
            DiffFileStatus::Deleted => git.deleted,
            _ => git.modified,
        };
        let card = h_flex()
            .ml(-COVERED_CHEVRON)
            .mr(EDITOR_TRACK)
            .flex_1()
            .min_h(rems(2.5))
            .pl_1()
            .pr_1p5()
            .gap_2()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .bg(theme.sidebar)
            .child(self.fold_button(&path, cx))
            .child(stage_box(file, &self.panel, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .pl_3()
                    .font_family(theme.mono_font_family.clone())
                    .text_sm()
                    .child(div().flex_none().text_color(name_color).child(name))
                    .when(!folder.is_empty(), |row| row.child(div().min_w_0().truncate().text_color(self.muted).child(folder))),
            )
            .child(line_counts(lines, cx))
            .child(open_button(file, &self.open, cx));
        rem_scope(self.rem, card).into_any_element()
    }
}

fn stage_box(file: &DiffFile, panel: &WeakEntity<GitPanel>, cx: &App) -> AnyElement {
    let path = file.path().to_string();
    let Some(entry) = panel
        .upgrade()
        .and_then(|panel| panel.read(cx).changes().entries.iter().position(|entry| entry.path == path).map(|index| (panel, index)))
    else {
        return div().into_any_element();
    };
    let (panel, index) = entry;
    let tick = shown(panel.read(cx).changes().entries[index].tick());
    let panel = panel.downgrade();
    tri_box(SharedString::from(format!("diff-stage-{path}")), tick, move |_, cx| {
        let _ = panel.update(cx, |panel, cx| panel.toggle_file(index, cx));
    }, cx)
    .into_any_element()
}

fn open_button(file: &DiffFile, open: &OpenFile, cx: &App) -> AnyElement {
    let request = !file.path().rsplit('/').next().unwrap_or_default().contains('.');
    if file.status() == DiffFileStatus::Deleted || !request {
        return div().into_any_element();
    }
    let path = file.path().to_string();
    let open = open.clone();
    Button::new(SharedString::from(format!("diff-open-{path}")))
        .ghost_on_panel(cx)
        .xsmall()
        .border_1()
        .border_color(cx.theme().border.opacity(FAINT))
        .label("Open Request")
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            open(&path, window, cx);
        })
        .into_any_element()
}

fn mode_icon(icon: IconName, chosen: bool, cx: &App) -> Icon {
    let theme = cx.theme();
    Icon::new(icon).text_color(if chosen { theme.primary } else { theme.muted_foreground })
}

pub(crate) fn json_highlighter(cx: &App) -> impl Fn(&str, &str) -> Vec<(std::ops::Range<usize>, HighlightStyle)> + Send + Sync + 'static {
    let theme = cx.theme().highlight_theme.clone();
    move |language, text| {
        if language != REQUEST_LANGUAGE {
            return Vec::new();
        }
        paint(text)
            .into_iter()
            .filter_map(|(range, kind)| Some((range, theme.style(kind.style_name()?)?)))
            .collect()
    }
}

fn with_language(file: DiffFile) -> DiffFile {
    let named = file.path().rsplit('/').next().is_some_and(|name| name.contains('.'));
    if named { file } else { file.with_language(REQUEST_LANGUAGE) }
}

fn centered(note: SharedString, color: Hsla) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(color)
        .child(note)
}

impl Panel for DiffPage {
    fn panel_name(&self) -> &'static str {
        "git-diff"
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for DiffPage {}

impl Focusable for DiffPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for DiffPage {
    fn tab_label(&self, _: &App) -> SharedString {
        TITLE.into()
    }
}

impl Render for DiffPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rem = window.rem_size();
        let (body_right, page) = (self.body_right.clone(), cx.weak_entity());
        let measure_body = canvas(
            move |bounds, _, cx| {
                if body_right.get() != bounds.right() {
                    body_right.set(bounds.right());
                    refresh_later(page, cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_toolbar(cx))
            .child(div().relative().flex_1().min_h_0().child(self.render_body(rem, cx)).child(measure_body))
    }
}
