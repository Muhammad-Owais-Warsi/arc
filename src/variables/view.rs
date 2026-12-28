use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::table::TableRow;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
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

const ENVIRONMENT_WIDTH: Rems = rems(10.);
const CHOOSER_WIDTH: Rems = rems(22.);
const CHOOSER_NAME_WIDTH: Rems = rems(6.);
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
            .child(edit_cell().child(self.value_cell(i, &row, cx)))
            .child(
                edit_cell()
                    .flex_none()
                    .min_w_0()
                    .w(ENVIRONMENT_WIDTH)
                    .child(self.environment_chooser(i, &row, cx)),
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

    fn value_cell(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let active = fs::env::read_active();
        if let Some(value) = row.shown(&active) {
            return var_input::wrap(&value.input, Input::new(&value.input).form_control(), cx).into_any_element();
        }
        let label = if active.is_empty() { "Not used".to_string() } else { format!("Not used in {active}") };
        Button::new(format!("variable-add-env-{i}"))
            .ghost_on_panel(cx)
            .small()
            .w_full()
            .justify_start()
            .text_color(cx.theme().muted_foreground)
            .label(label)
            .when(!active.is_empty(), |this| this.tooltip(format!("Add a value for {active}")))
            .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                let active = fs::env::read_active();
                if !active.is_empty() {
                    this.add_environment(i, &active, window, cx);
                }
            }))
            .into_any_element()
    }

    fn environment_chooser(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> Popover {
        let table = cx.entity().downgrade();
        let names = row.environments();
        let known = fs::env::names();
        let missing = names.iter().any(|name| !name.is_empty() && !known.contains(name));
        let label = match names.len() {
            count if count > 2 => format!("{count} environments"),
            _ => names
                .iter()
                .map(|name| if name.is_empty() { ALL_ENVIRONMENTS } else { name.as_str() })
                .collect::<Vec<_>>()
                .join(", "),
        };
        let only_all = names.len() == 1 && names[0].is_empty();
        let trigger = Button::new(format!("variable-env-{i}"))
            .ghost_on_panel(cx)
            .small()
            .label(label)
            .icon(IconName::ChevronDown)
            .when(only_all, |this| this.text_color(cx.theme().muted_foreground))
            .when(missing, |this| this.text_color(cx.theme().danger))
            .when(missing, |this| this.tooltip("Uses an environment that doesn't exist anymore"));
        Popover::new(("variable-env-chooser", i))
            .anchor(Anchor::TopLeft)
            .trigger(trigger)
            .content(move |_, _, cx| {
                let Some(row) = table.upgrade().and_then(|table| table.read(cx).row(i)) else {
                    return div().into_any_element();
                };
                let table = table.clone();
                let muted = cx.theme().muted_foreground;
                let choices = std::iter::once(String::new()).chain(fs::env::names()).map(|name| {
                    let value = row.value_for(&name).cloned();
                    let shown = if name.is_empty() { ALL_ENVIRONMENTS.to_string() } else { name.clone() };
                    let table = table.clone();
                    let toggled = name.clone();
                    h_flex()
                        .gap_2()
                        .h(rems(2.))
                        .child(crate::ui::tick_box::tick_box(
                            format!("variable-env-{i}-{shown}"),
                            value.is_some(),
                            move |_, window, cx| {
                                let _ = table.update(cx, |this, cx| this.toggle_environment(i, &toggled, window, cx));
                            },
                            cx,
                        ))
                        .child(div().flex_none().w(CHOOSER_NAME_WIDTH).truncate().child(shown))
                        .child(div().flex_1().min_w_0().map(|cell| match value {
                            Some(value) => cell.child(var_input::wrap(&value.input, Input::new(&value.input).form_control(), cx)),
                            None => cell.text_color(muted).child("Not used"),
                        }))
                });
                v_flex()
                    .w(CHOOSER_WIDTH)
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child("Use in"))
                    .children(choices)
                    .child(
                        div()
                            .pt_1()
                            .text_xs()
                            .text_color(muted)
                            .child("An environment's own value wins over All."),
                    )
                    .into_any_element()
            })
    }

    fn row_menu(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> MenuButton {
        let table = cx.entity().downgrade();
        let secret = row.secret;
        let destinations = self.destinations();
        let trigger = Button::new(format!("variable-more-{i}"))
            .ghost_on_panel(cx)
            .small()
            .size(crate::ui::metrics::button::size())
            .icon(IconName::Ellipsis)
            .tooltip("More");
        MenuButton::new(format!("variable-more-menu-{i}"), trigger, Anchor::TopRight, move |menu, _, _| {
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
            menu.item(to_place).separator().item(secrecy)
        })
    }
}

impl Render for Variables {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        edit_table(
            "variable-rows",
            edit_table_header([
                edit_head().child("Name"),
                edit_head().child(value_heading()),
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

fn value_heading() -> String {
    match fs::env::read_active() {
        active if active.is_empty() => "Value".to_string(),
        active => format!("Value in {active}"),
    }
}
