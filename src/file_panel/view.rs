use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::tree;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, StyledExt, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::actions::{
    CopyPath, CopyRelativePath, CreateFile, CreateFolder, DeleteItem, RenameItem,
    FolderSettings, StressTestPlayground, TrashItem,
};
use super::model::{FilePanel, FilePanelEvent};
use crate::actions::arc::{CopyAsCode, CopyAsCurl, CreateWorkspace};
use crate::ui::tokens::Tokens;
use crate::ui::{FormControl, IconName, Menu, MenuItem, RightClickMenu, method_tag, tree_row};

#[derive(Clone)]
pub struct DraggedNode {
    id: usize,
    name: SharedString,
    is_file: bool,
}

struct DragCard {
    node: DraggedNode,
    offset: Point<Pixels>,
}

impl Render for DragCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let icon = if self.node.is_file {
            IconName::File
        } else {
            IconName::Folder
        };
        h_flex()
            .pl(self.offset.x + px(12.))
            .pt(self.offset.y + px(12.))
            .child(
                h_flex()
                    .gap_1()
                    .py_1()
                    .px_2()
                    .rounded_lg()
                    .text_sm()
                    .bg(cx.theme().background)
                    .text_color(cx.theme().foreground)
                    .child(
                        Icon::new(icon)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(self.node.name.clone()),
            )
    }
}

fn row_menu(menu: Menu, is_file: bool, is_root: bool) -> Menu {
    let menu = if is_file {
        menu.item(MenuItem::action(
            "Stress Test",
            Box::new(StressTestPlayground),
        ))
        .item(MenuItem::action("Copy as Code", Box::new(CopyAsCode)))
        .item(MenuItem::action("Copy as cURL", Box::new(CopyAsCurl)))
    } else {
        menu.item(MenuItem::action("Folder Settings…", Box::new(FolderSettings)))
            .separator()
            .item(MenuItem::action("Create File", Box::new(CreateFile)))
            .item(MenuItem::action("Create Folder", Box::new(CreateFolder)))
    };
    menu.separator()
        .item(MenuItem::action("Copy Path", Box::new(CopyPath)))
        .item(MenuItem::action(
            "Copy Relative Path",
            Box::new(CopyRelativePath),
        ))
        .when(!is_root, |menu| {
            menu.separator()
                .item(MenuItem::action("Rename", Box::new(RenameItem)))
                .item(MenuItem::action("Trash", Box::new(TrashItem)))
                .item(MenuItem::action("Delete", Box::new(DeleteItem)))
        })
}

fn name_row(
    row: ListItem,
    input: &Entity<InputState>,
    error: Option<String>,
    cx: &App,
) -> ListItem {
    let error = error.map(|message| {
        deferred(
            div()
                .absolute()
                .top_full()
                .left_0()
                .right_0()
                .px_2()
                .py_1()
                .border_1()
                .border_color(cx.theme().danger)
                .rounded_md()
                .bg(cx.theme().popover)
                .text_xs()
                .text_color(cx.theme().danger)
                .child(message),
        )
    });
    row.child(
        div()
            .relative()
            .w_full()
            .child(Input::new(input).small().px_0().appearance(false))
            .children(error),
    )
}

impl Render for FilePanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snap = self.snapshot();
        let panel = cx.weak_entity();

        let nodes = snap.nodes.clone();
        let pending_new = snap.pending_new.clone();
        let pending_rename = snap.pending_rename.clone();
        let pending_error = snap.pending_error.clone();
        let menu_focus = snap.focus.clone();
        let root_id = snap.root_id;
        let drop_area = self
            .drop_target()
            .and_then(|id| nodes.get(&id))
            .map(|folder| std::path::PathBuf::from(&folder.path));
        let drop_color = Tokens::of(cx).drop_target_background;
        let content = if self.is_empty() {
            div()
                .size_full()
                .v_flex()
                .items_center()
                .justify_center()
                .gap_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No workspace")
                .child(
                    Button::new("create-workspace")
                        .outline()
                        .form_control()
                        .label("Create Workspace")
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(CreateWorkspace), cx);
                        }),
                )
                .into_any_element()
        } else {
            tree(
                &self.tree_state(),
                move |ix, entry, selected, _window, cx| {
                    let key = entry.item().id.clone();
                    if key.as_ref() == "pending:new" {
                        if let Some(input) = pending_new.clone() {
                            return name_row(
                                tree_row(("pending-row", ix), entry.depth()),
                                &input,
                                pending_error.clone(),
                                cx,
                            );
                        }
                    }
                    let node_id: usize = key.parse().unwrap_or(usize::MAX);
                    let Some(node) = nodes.get(&node_id).cloned() else {
                        return ListItem::new(("missing-row", ix));
                    };
                    if let Some((rename_id, input)) = pending_rename.clone() {
                        if rename_id == node_id {
                            return name_row(
                                tree_row(("rename-row", ix), entry.depth()),
                                &input,
                                pending_error.clone(),
                                cx,
                            );
                        }
                    }
                    let expanded = entry.is_expanded();
                    let icon = if node.is_file {
                        IconName::File
                    } else if expanded {
                        IconName::FolderOpen
                    } else {
                        IconName::Folder
                    };
                    let chevron = if node.is_file {
                        None
                    } else if expanded {
                        Some(IconName::ChevronDown)
                    } else {
                        Some(IconName::ChevronRight)
                    };
                    let muted = cx.theme().muted_foreground;
                    let name_color = if selected {
                        cx.theme().foreground
                    } else {
                        muted
                    };
                    let is_root = root_id == Some(node_id);
                    let is_file = node.is_file;
                    let row_panel = panel.clone();
                    let menu_panel = panel.clone();
                    let aim_panel = panel.clone();
                    let drop_panel = panel.clone();
                    let menu_focus = menu_focus.clone();
                    let in_drop_area = drop_area
                        .as_ref()
                        .is_some_and(|area| std::path::Path::new(&node.path).starts_with(area));
                    let dragged = DraggedNode {
                        id: node_id,
                        name: node.name.clone().into(),
                        is_file,
                    };
                    tree_row(("file-row", ix), entry.depth())
                        .when(in_drop_area, |row| row.bg(drop_color))
                        .when(!is_root, |row| {
                            row.on_drag(dragged, |node, offset, _, cx| {
                                cx.new(|_| DragCard {
                                    node: node.clone(),
                                    offset,
                                })
                            })
                        })
                        .on_drag_move::<DraggedNode>(move |event, window, cx| {
                            let at = event.event.position;
                            if event.bounds.contains(&at) {
                                aim_panel
                                    .update(cx, |panel, cx| {
                                        panel.aim_drop(node_id, at, window, cx)
                                    })
                                    .ok();
                            }
                        })
                        .on_drop(move |dragged: &DraggedNode, _, cx| {
                            drop_panel
                                .update(cx, |panel, cx| {
                                    panel.drop_onto(dragged.id, Some(node_id), cx)
                                })
                                .ok();
                        })
                        .child(
                            h_flex()
                                .w_full()
                                .gap_1()
                                .child(Icon::new(icon).small().flex_none().text_color(muted))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(name_color)
                                        .child(node.name.clone()),
                                )
                                .when(is_file, |this| this.child(method_tag(&node.method)))
                                .children(chevron.map(|icon| {
                                    Icon::new(icon).xsmall().flex_none().text_color(muted)
                                })),
                        )
                        .on_click(move |_, window, cx| {
                            row_panel
                                .update(cx, |p, cx| {
                                    p.click_node(node_id, window, cx);
                                })
                                .ok();
                        })
                        .right_click_menu(move |menu, _, cx| {
                            menu_panel
                                .update(cx, |panel, cx| panel.select_row(ix, node_id, cx))
                                .ok();
                            row_menu(menu.returning_to(menu_focus.clone()), is_file, is_root)
                        })
                },
            )
            .into_any_element()
        };

        div()
            .id("file-panel")
            .key_context("FilePanel")
            .track_focus(&self.focus())
            .h_full()
            .w_full()
            .v_flex()
            .overflow_hidden()
            .bg(cx.theme().tokens.sidebar)
            .capture_action(cx.listener(Self::abandon_name))
            .on_action(cx.listener(Self::handle_create_file))
            .on_action(cx.listener(Self::handle_create_folder))
            .on_action(cx.listener(Self::handle_rename_item))
            .on_action(cx.listener(Self::handle_delete_item))
            .on_action(cx.listener(Self::handle_trash_item))
            .on_action(cx.listener(Self::handle_copy_path))
            .on_action(cx.listener(Self::handle_copy_relative_path))
            .on_action(cx.listener(Self::activate_stress_test_playground))
            .on_action(cx.listener(Self::open_folder_settings))
            .on_action(cx.listener(Self::handle_copy_as_code))
            .on_action(cx.listener(Self::handle_copy_as_curl))
            .child(
                div()
                    .id("file-panel-tree")
                    .flex_1()
                    .min_h_0()
                    .on_drag_move(cx.listener(|panel, event: &DragMoveEvent<DraggedNode>, _, cx| {
                        let at = event.event.position;
                        panel.aim_drop_at_background(at, event.bounds.contains(&at), cx);
                    }))
                    .on_drop(cx.listener(|panel, dragged: &DraggedNode, _, cx| {
                        panel.drop_onto(dragged.id, None, cx);
                    }))
                    .drag_over::<ExternalPaths>(move |area, _, _, _| area.bg(drop_color))
                    .on_drop(cx.listener(|_, dropped: &ExternalPaths, _, cx| {
                        cx.emit(FilePanelEvent::Import(dropped.paths().to_vec()));
                    }))
                    .child(content),
            )
            .into_element()
    }
}
