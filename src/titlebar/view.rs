use gpui_kit::component::button::Button;
use gpui_kit::component::command::{Command, CommandItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::{TitleBarEvent, TitleBarView};
use crate::env::save_report;
use crate::fs;
use crate::ui::metrics::button;
use crate::ui::{
    GhostButton, IconName, PICKER_WIDTH, picker_add_button, picker_footer,
    picker_panel, prepare_picker,
};
use crate::update::update_button;

impl Render for TitleBarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace_name = self.workspace_name();
        let env_panel = self.env_panel();
        let selected_workspace = self.selected_ix();
        let workspaces = self.workspace_list();

        // Palette handles live here — read directly from self.
        let workspace_palette = self.workspace_palette();
        let env_palette = self.env_palette();

        let app_menu = self.app_menu();
        let is_menu_open = app_menu.read(cx).is_open();

        let active_env = fs::env::read_active();
        let this = cx.entity(); // Entity<TitleBarView> — for popover-open mutations

        TitleBar::new()
            .h(bar_height(window))
            .when(!cfg!(target_os = "macos"), |bar| bar.pl_2())
            .bg(cx.theme().title_bar)
            .on_close_window({
                let this = this.clone();
                move |_, _, cx| {
                    this.update(cx, |_, cx| {
                        cx.emit(TitleBarEvent::MainWindowClosing);
                    });
                }
            })
            .child(
                h_flex()
                    .h_full()
                    .items_center()
                    .gap_0p5()
                    .child(app_menu)
                    .when(!is_menu_open, |bar| bar.child({
                        let this = this.clone();
                        let palette = workspace_palette.clone();
                        Popover::new("workspace-picker")
                            .appearance(false)
                            .open(self.workspace_picker_open())
                            .on_open_change({
                                let this = this.clone();
                                let palette = palette.clone();
                                move |is_open, window, cx| {
                                    if *is_open {
                                        prepare_picker(&palette, selected_workspace, window, cx);
                                    }
                                    this.update(cx, |t, cx| {
                                        t.set_workspace_picker_open(*is_open, cx);
                                    });
                                }
                            })
                            .trigger(
                                Button::new("workspace")
                                    .ghost_on_bar(cx)
                                    .xsmall()
                                    .h(button::size())
                                    .px(button::spacing())
                                    .label(workspace_name)
                                    .tooltip("Switch Workspace"),
                            )
                            .content({
                                let this = this.clone();
                                let palette = palette.clone();
                                move |_, _, cx| {
                                    let existing: Vec<SharedString> = workspaces
                                        .iter()
                                        .map(|(name, _)| name.clone().into())
                                        .collect();
                                    let items: Vec<CommandItem> = workspaces
                                        .iter()
                                        .enumerate()
                                        .map(|(i, (name, _))| {
                                            CommandItem::new()
                                                .label(name.clone())
                                                .icon(IconName::BriefcaseBusiness)
                                                .checked(Some(i) == selected_workspace)
                                        })
                                        .collect();
                                    picker_panel(
                                        &palette,
                                        {
                                            let this = this.clone();
                                            move |_, cx| {
                                                this.update(cx, |t, cx| {
                                                    t.create_workspace_from_picker(cx)
                                                })
                                            }
                                        },
                                        Command::new(&palette)
                                            .bordered(false)
                                            .placeholder("Switch workspace…")
                                            .w(PICKER_WIDTH)
                                            .items(items)
                                            .footer({
                                                let this = this.clone();
                                                move |state, _, cx| {
                                                    picker_footer(
                                                        picker_add_button(
                                                            "add-workspace",
                                                            &state.query(cx),
                                                            &existing,
                                                            cx,
                                                        )
                                                        .on_click({
                                                            let this = this.clone();
                                                            move |_, _, cx| {
                                                                this.update(cx, |t, cx| {
                                                                    t.create_workspace_from_picker(
                                                                        cx,
                                                                    )
                                                                })
                                                            }
                                                        }),
                                                        cx,
                                                    )
                                                    .into_any_element()
                                                }
                                            })
                                            .on_confirm({
                                                let this = this.clone();
                                                move |index, _, cx| {
                                                    this.update(cx, |t, cx| {
                                                        t.pick_workspace(index.row, cx);
                                                    });
                                                }
                                            }),
                                        cx,
                                    )
                                    .into_any_element()
                                }
                            })
                    }))
                    .when(selected_workspace.is_some() && !is_menu_open, |builder| {
                        let this = this.clone();
                        let palette = env_palette.clone();
                        let ep = env_panel.clone();
                        builder.child(
                            Popover::new("environment-picker")
                                .appearance(false)
                                .open(self.env_picker_open())
                                .on_open_change({
                                    let this = this.clone();
                                    let palette = palette.clone();
                                    let ep = ep.clone();
                                    let opened_env = active_env.clone();
                                    move |is_open, window, cx| {
                                        if *is_open {
                                            let active = ep
                                                .read(cx)
                                                .env_names(cx)
                                                .iter()
                                                .position(|name| *name == opened_env);
                                            prepare_picker(&palette, active, window, cx);
                                        }
                                        this.update(cx, |t, cx| {
                                            t.set_env_picker_open(*is_open, cx);
                                        });
                                    }
                                })
                                .trigger(
                                    Button::new("env-trigger")
                                        .ghost_on_bar(cx)
                                        .xsmall()
                                        .h(button::size())
                                        .px(button::spacing())
                                        .label(if active_env.is_empty() {
                                            "no env".into()
                                        } else {
                                            active_env.clone()
                                        })
                                        .tooltip("Switch Environment"),
                                )
                                .content(move |_, _, cx| {
                                    let envs = ep.read(cx).env_names(cx);
                                    let active = active_env.clone();
                                    let existing: Vec<SharedString> =
                                        envs.iter().map(|name| name.clone().into()).collect();
                                    let items: Vec<CommandItem> = envs
                                        .iter()
                                        .map(|name| {
                                            CommandItem::new()
                                                .label(name.clone())
                                                .icon(IconName::Variable)
                                                .checked(name == &active)
                                        })
                                        .collect();
                                    picker_panel(
                                        &palette,
                                        {
                                            let this = this.clone();
                                            move |_, cx| {
                                                this.update(cx, |t, cx| {
                                                    t.create_env_from_picker(cx)
                                                })
                                            }
                                        },
                                        Command::new(&palette)
                                            .bordered(false)
                                            .placeholder("Switch environment…")
                                            .w(PICKER_WIDTH)
                                            .items(items)
                                            .footer({
                                                let this = this.clone();
                                                move |state, _, cx| {
                                                    picker_footer(
                                                        picker_add_button(
                                                            "add-env",
                                                            &state.query(cx),
                                                            &existing,
                                                            cx,
                                                        )
                                                        .on_click({
                                                            let this = this.clone();
                                                            move |_, _, cx| {
                                                                this.update(cx, |t, cx| {
                                                                    t.create_env_from_picker(cx)
                                                                })
                                                            }
                                                        }),
                                                        cx,
                                                    )
                                                    .into_any_element()
                                                }
                                            })
                                            .on_confirm({
                                                let this = this.clone();
                                                let ep = ep.clone();
                                                move |index, _window, cx| {
                                                    let envs = ep.read(cx).env_names(cx);
                                                    if let Some(name) = envs.get(index.row) {
                                                        let name = name.clone();
                                                        save_report::saved(
                                                            fs::env::save_active(&name),
                                                            cx,
                                                        );
                                                        ep.update(cx, |panel, cx| {
                                                            panel.refresh(cx)
                                                        });
                                                        this.update(cx, |t, cx| {
                                                            t.close_env_picker(cx);
                                                        });
                                                    }
                                                }
                                            }),
                                        cx,
                                    )
                                    .into_any_element()
                                }),
                        )
                    }),
            )
            .child(h_flex().h_full().pr_1().gap_1().children(update_button(cx)))
            .into_any_element()
    }
}

fn bar_height(window: &Window) -> Pixels {
    if cfg!(target_os = "macos") {
        px(32.)
    } else {
        (window.rem_size() * 1.75).max(px(34.))
    }
}
