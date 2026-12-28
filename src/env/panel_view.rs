use gpui_kit::component::tree::tree;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, StyledExt, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::actions::{CloneEnv, CopyEnv, DeleteEnv};
use super::panel_model::{EnvPanel, EnvPanelEvent};
use crate::ui::{IconName, MenuItem, RightClickMenu, panel_title, tree_row};

impl Render for EnvPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        let menu_focus = self.focus();

        let content = if self.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No environments")
                .into_any_element()
        } else {
            let active = self.active_env().to_string();
            let counts: std::collections::HashMap<String, usize> = self
                .env_names(cx)
                .into_iter()
                .map(|name| {
                    let count = self.variable_count(&name);
                    (name, count)
                })
                .collect();
            tree(
                &self.tree_state(),
                move |ix, entry, selected, _window, cx| {
                    let name = entry.item().label.to_string();
                    let row_panel = panel.clone();
                    let emit_name = name.clone();
                    let is_active = name == active;
                    let count = counts.get(&name).copied().unwrap_or_default();
                    let name_color = if selected || is_active {
                        cx.theme().foreground
                    } else {
                        cx.theme().muted_foreground
                    };
                    let menu_panel = panel.clone();
                    let menu_focus = menu_focus.clone();
                    let menu_name = name.clone();
                    tree_row(("env-row", ix), 0)
                        .child(
                            h_flex()
                                .w_full()
                                .gap_1p5()
                                .child(
                                    h_flex().flex_none().size_3p5().justify_center().child(
                                        div()
                                            .size_1p5()
                                            .rounded_full()
                                            .when(is_active, |this| this.bg(cx.theme().primary)),
                                    ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(name_color)
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(count.to_string()),
                                ),
                        )
                        .on_click(move |_, _, cx| {
                            row_panel
                                .update(cx, |_, cx| {
                                    cx.emit(EnvPanelEvent::EnvActivated {
                                        name: emit_name.clone(),
                                    });
                                })
                                .ok();
                        })
                        .right_click_menu(move |menu, _, cx| {
                            menu_panel
                                .update(cx, |panel, cx| panel.select_row(ix, menu_name.clone(), cx))
                                .ok();
                            menu.returning_to(menu_focus.clone())
                                .item(MenuItem::action("Clone", Box::new(CloneEnv)))
                                .item(MenuItem::action("Copy Variables", Box::new(CopyEnv)))
                                .separator()
                                .item(MenuItem::action("Delete", Box::new(DeleteEnv)))
                        })
                },
            )
            .into_any_element()
        };

        div()
            .id("env-panel")
            .key_context("EnvPanel")
            .track_focus(&self.focus())
            .h_full()
            .w_full()
            .v_flex()
            .overflow_hidden()
            .bg(cx.theme().tokens.sidebar)
            .on_action(cx.listener(Self::handle_copy_env))
            .on_action(cx.listener(Self::handle_delete_env))
            .on_action(cx.listener(Self::handle_clone_env))
            .child(panel_title("Environments"))
            .child(self.render_shared_row(cx))
            .child(div().flex_1().min_h_0().child(content))
    }
}

impl EnvPanel {
    fn render_shared_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        tree_row("env-shared", 0)
            .child(
                h_flex()
                    .w_full()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .flex_none()
                            .size_3p5()
                            .justify_center()
                            .child(Icon::new(IconName::Variable).xsmall().text_color(muted)),
                    )
                    .child(div().flex_1().min_w_0().truncate().text_color(muted).child("All Environments"))
                    .child(div().flex_none().text_xs().text_color(muted).child(self.shared_count().to_string())),
            )
            .on_click(cx.listener(|panel, _, _, cx| panel.open_shared(cx)))
    }
}
