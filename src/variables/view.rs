use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::table::TableRow;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::{Row, Variables};
use crate::fs;
use crate::fs::variable::ALL_ENVIRONMENTS;
use crate::table_paste::{self, Cell};
use crate::ui::draft_row;
use crate::ui::{
    FormControl, GhostButton, IconName, MenuButton, MenuItem, check_cell, edit_cell, edit_head, edit_table,
    edit_table_header, remove_cell, var_input,
};

const ENVIRONMENT_WIDTH: Rems = rems(8.);
const MENU_WIDTH: Rems = rems(2.25);

impl Variables {
    fn render_row(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> TableRow {
        let Some(row) = self.row(i) else {
            return self.render_draft(i, window, cx);
        };
        let table = cx.entity().downgrade();
        TableRow::new()
            .child(check_cell(crate::ui::tick_box::tick_box(
                format!("variable-check-{i}"),
                row.active,
                {
                    let table = table.clone();
                    move |ticked, _, cx| {
                        let _ = table.update(cx, |this, cx| this.set_active(i, ticked, cx));
                    }
                },
                cx,
            )))
            .child(edit_cell().child(Input::new(&row.key).form_control()))
            .child(edit_cell().child(var_input::wrap(&row.value, Input::new(&row.value).form_control(), cx)))
            .child(
                edit_cell()
                    .flex_none()
                    .min_w_0()
                    .w(ENVIRONMENT_WIDTH)
                    .child(self.environment_picker(i, &row, cx)),
            )
            .child(
                edit_cell()
                    .flex_none()
                    .min_w_0()
                    .w(MENU_WIDTH)
                    .px_0()
                    .child(self.row_menu(i, &row, cx)),
            )
            .child(remove_cell(
                Button::new(format!("del-variable-{i}"))
                    .ghost_on_panel(cx)
                    .small()
                    .size(crate::ui::metrics::button::size())
                    .tooltip("Delete")
                    .icon(IconName::Trash)
                    .on_click(cx.listener(move |this: &mut Self, _, _, cx| this.remove_row(i, cx))),
            ))
    }

    fn render_draft(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> TableRow {
        let table = cx.entity().downgrade();
        let draft = draft_row::draft(self, window, cx);
        TableRow::new()
            .child(check_cell(div()))
            .child(edit_cell().child(
                Input::new(&draft.key)
                    .form_control()
                    .on_paste(table_paste::handler(table, i, Cell::Key)),
            ))
            .child(edit_cell().child(var_input::wrap(&draft.value, Input::new(&draft.value).form_control(), cx)))
            .child(edit_cell().flex_none().min_w_0().w(ENVIRONMENT_WIDTH))
            .child(edit_cell().flex_none().min_w_0().w(MENU_WIDTH))
            .child(remove_cell(div()))
    }

    fn environment_picker(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> MenuButton {
        let table = cx.entity().downgrade();
        let chosen = row.environment.clone();
        let label = if chosen.is_empty() { ALL_ENVIRONMENTS.to_string() } else { chosen.clone() };
        let missing = !chosen.is_empty() && !fs::env::names().contains(&chosen);
        let trigger = Button::new(format!("variable-env-{i}"))
            .ghost_on_panel(cx)
            .small()
            .w_full()
            .justify_between()
            .label(label)
            .icon(IconName::ChevronDown)
            .when(chosen.is_empty(), |this| this.text_color(cx.theme().muted_foreground))
            .when(missing, |this| this.text_color(cx.theme().danger))
            .when(missing, |this| this.tooltip("This environment doesn't exist anymore"));
        MenuButton::new(format!("variable-env-menu-{i}"), trigger, Anchor::TopLeft, move |menu, _, _| {
            let mut menu = menu.heading("Use in");
            for name in std::iter::once(ALL_ENVIRONMENTS.to_string()).chain(fs::env::names()) {
                let table = table.clone();
                let picked = fs::variable::tag(&name);
                let checked = picked == chosen;
                menu = menu.item(
                    MenuItem::new(name.clone(), move |_, cx| {
                        let _ = table.update(cx, |this, cx| this.set_environment(i, &picked, cx));
                    })
                    .checked(checked),
                );
            }
            menu
        })
    }

    fn row_menu(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> MenuButton {
        let table = cx.entity().downgrade();
        let secret = row.secret;
        let own = row.environment.clone();
        let destinations = self.destinations();
        let trigger = Button::new(format!("variable-more-{i}"))
            .ghost_on_panel(cx)
            .small()
            .size(crate::ui::metrics::button::size())
            .icon(IconName::Ellipsis)
            .tooltip("More");
        MenuButton::new(format!("variable-more-menu-{i}"), trigger, Anchor::TopRight, move |menu, _, _| {
            let to_environment = {
                let table = table.clone();
                let own = own.clone();
                MenuItem::submenu("Copy to Environment", move |mut menu, _, _| {
                    for name in std::iter::once(ALL_ENVIRONMENTS.to_string()).chain(fs::env::names()) {
                        let tag = fs::variable::tag(&name);
                        if tag == own {
                            continue;
                        }
                        let table = table.clone();
                        menu = menu.item(MenuItem::new(name, move |window, cx| {
                            let _ = table.update(cx, |this, cx| this.copy_to_environment(i, &tag, window, cx));
                        }));
                    }
                    menu
                })
            };
            let to_place = {
                let table = table.clone();
                let destinations = destinations.clone();
                MenuItem::submenu("Copy to", move |mut menu, _, _| {
                    for (name, target) in destinations.clone() {
                        let table = table.clone();
                        let icon = match target {
                            fs::variables::Target::Workspace => IconName::BriefcaseBusiness,
                            fs::variables::Target::Folder(_) => IconName::Folder,
                        };
                        menu = menu.item(
                            MenuItem::new(name.clone(), move |_, cx| {
                                let _ = table.update(cx, |this, cx| this.copy_to_place(i, &name, &target, cx));
                            })
                            .icon(icon),
                        );
                    }
                    menu
                })
            };
            let secrecy = {
                let table = table.clone();
                let label = if secret { "Show as Plain Value" } else { "Mark as Secret" };
                MenuItem::new(label, move |window, cx| {
                    let _ = table.update(cx, |this, cx| this.set_secret(i, !secret, window, cx));
                })
                .icon(if secret { IconName::Eye } else { IconName::Lock })
            };
            menu.item(to_environment).item(to_place).separator().item(secrecy)
        })
    }
}

impl Render for Variables {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        edit_table(
            "variable-rows",
            edit_table_header([
                edit_head().child("Name"),
                edit_head().child("Value"),
                edit_head().flex_none().min_w_0().w(ENVIRONMENT_WIDTH).child("Environment"),
                edit_head().flex_none().min_w_0().w(MENU_WIDTH).child(""),
            ]),
            self.row_count() + 1,
            &self.scroll,
            cx.processor(|this, i, window, cx| this.render_row(i, window, cx)),
            cx,
        )
    }
}
