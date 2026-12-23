use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;

use crate::git::Change;
use crate::ui::IconName;
use crate::ui::tree_row::ICON_BOX;

pub fn leading(is_file: bool, expanded: bool, selected: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let icon = match (is_file, expanded) {
        (true, _) => IconName::Send,
        (false, true) => IconName::FolderOpen,
        (false, false) => IconName::Folder,
    };
    let highlighted = if is_file { selected } else { expanded };
    let color = if highlighted { theme.primary } else { theme.muted_foreground };
    div()
        .flex_none()
        .size(ICON_BOX)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).small().text_color(color))
        .into_any_element()
}

pub fn name_color(change: Option<Change>, selected: bool, cx: &App) -> Hsla {
    let theme = cx.theme();
    let git = crate::ui::git_colors(cx);
    match change {
        Some(Change::Untracked | Change::Added) => git.added,
        Some(Change::Modified) => git.modified,
        Some(Change::Deleted) => git.deleted,
        Some(Change::Conflict) => theme.danger,
        Some(Change::Ignored) => theme.muted_foreground.opacity(0.5),
        None if selected => theme.foreground,
        None => theme.muted_foreground,
    }
}
