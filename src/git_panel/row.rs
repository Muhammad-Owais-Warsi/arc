use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::GitPanel;
use crate::git::changes::{self, Entry, Kind, Lines, Section};
use crate::ui::IconName;
use crate::ui::tick_box::{Tick, tri_box};

const ROW_HEIGHT: Rems = rems(1.75);
const ROW_START: Rems = rems(0.625);
const ROW_END: Rems = rems(0.25);
const TREE_INDENT: f32 = 1.;
const ICON: Rems = rems(0.875);

pub fn section_row(
    ix: usize,
    section: Section,
    count: usize,
    tick: changes::Tick,
    folded: bool,
    panel: WeakEntity<GitPanel>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let title = match section {
        Section::Conflict => "Conflicts",
        Section::Tracked => "Tracked",
        Section::Untracked => "Untracked",
    };
    let chevron = if folded { IconName::ChevronRight } else { IconName::ChevronDown };
    let ticking = panel.clone();
    row(("git-section", ix), cx)
        .gap_2()
        .justify_between()
        .child(
            h_flex()
                .flex_1()
                .gap_1()
                .child(Icon::new(chevron).xsmall().text_color(theme.muted_foreground))
                .child(div().text_xs().text_color(theme.muted_foreground).child(title)),
        )
        .when(count > 0, |row| row.child(chip(count, cx)))
        .child(tri_box(("git-section-tick", ix), shown(tick), move |_, cx| {
            let _ = ticking.update(cx, |panel, cx| panel.toggle_group(section, None, cx));
        }, cx))
        .on_click(move |_, _, cx| {
            let _ = panel.update(cx, |panel, cx| panel.fold_section(section, cx));
        })
}

pub fn folder_row(
    ix: usize,
    section: Section,
    path: String,
    label: String,
    depth: usize,
    tick: changes::Tick,
    folded: bool,
    panel: WeakEntity<GitPanel>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let icon = if folded { IconName::Folder } else { IconName::FolderOpen };
    let ticking = (panel.clone(), path.clone());
    row(("git-folder", ix), cx)
        .gap_1p5()
        .justify_between()
        .children(guides(depth, cx))
        .child(
            name(depth)
                .child(Icon::new(icon).size(ICON).text_color(theme.muted_foreground))
                .child(label_text(label, theme.foreground)),
        )
        .child(tri_box(("git-folder-tick", ix), shown(tick), move |_, cx| {
            let (panel, path) = &ticking;
            let _ = panel.update(cx, |panel, cx| panel.toggle_group(section, Some(path.clone()), cx));
        }, cx))
        .on_click(move |_, _, cx| {
            let _ = panel.update(cx, |panel, cx| panel.fold_folder(section, &path, cx));
        })
}

pub fn file_row(ix: usize, index: usize, entry: &Entry, depth: usize, panel: WeakEntity<GitPanel>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (icon, color) = status_icon(entry, cx);
    let deleted = entry.kind() == Kind::Deleted;
    let ticking = panel.clone();
    row(("git-file", ix), cx)
        .gap_1p5()
        .children(guides(depth, cx))
        .child(
            name(depth)
                .flex_1()
                .child(Icon::new(icon).size(ICON).text_color(color))
                .child(label_text(display_name(&entry.path), theme.foreground).when(deleted, |label| label.line_through())),
        )
        .child(line_counts(entry.lines, cx))
        .child(tri_box(("git-file-tick", ix), shown(entry.tick()), move |_, cx| {
            let _ = ticking.update(cx, |panel, cx| panel.toggle_file(index, cx));
        }, cx))
        .on_click(move |_, _, cx| {
            let _ = panel.update(cx, |panel, cx| panel.open(index, cx));
        })
}

pub fn line_counts(lines: Lines, cx: &App) -> impl IntoElement {
    let git = crate::ui::git_colors(cx);
    h_flex()
        .flex_none()
        .gap_1()
        .text_xs()
        .when(lines.added > 0, |row| row.child(div().text_color(git.added).child(format!("+{}", grouped(lines.added)))))
        .when(lines.removed > 0, |row| row.child(div().text_color(git.deleted).child(format!("−{}", grouped(lines.removed)))))
}

pub fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn row(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().list_hover;
    h_flex()
        .id(id)
        .relative()
        .flex_none()
        .h(ROW_HEIGHT)
        .w_full()
        .pl(ROW_START)
        .pr(ROW_END)
        .cursor_pointer()
        .hover(move |row| row.bg(hover))
}

fn name(depth: usize) -> Div {
    h_flex().min_w_0().gap_1().pl(rems(depth as f32 * TREE_INDENT))
}

fn label_text(text: String, color: Hsla) -> Div {
    div().min_w_0().truncate().text_color(color).child(text)
}

fn chip(count: usize, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(count.to_string())
}

fn guides(depth: usize, cx: &App) -> impl Iterator<Item = AnyElement> + use<> {
    let line = cx.theme().border;
    (0..depth).map(move |level| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(ROW_START + rems(level as f32 * TREE_INDENT) + ICON / 2.)
            .w(px(1.))
            .bg(line)
            .into_any_element()
    })
}

pub fn shown(tick: changes::Tick) -> Tick {
    match tick {
        changes::Tick::On => Tick::On,
        changes::Tick::Off => Tick::Off,
        changes::Tick::Mixed => Tick::Mixed,
    }
}

fn status_icon(entry: &Entry, cx: &App) -> (IconName, Hsla) {
    let git = crate::ui::git_colors(cx);
    match (entry.section, entry.kind()) {
        (Section::Conflict, _) => (IconName::CircleAlert, cx.theme().danger),
        (Section::Untracked, _) | (_, Kind::Added) => (IconName::SquarePlus, git.added),
        (_, Kind::Deleted) => (IconName::SquareMinus, git.deleted),
        _ => (IconName::SquareDot, git.modified),
    }
}

fn display_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".json").unwrap_or(file).to_string()
}
