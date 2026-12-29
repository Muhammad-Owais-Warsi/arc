use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::combobox::Combobox;
use gpui_kit::component::table::TableRow;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::{Row, Variables, label_of};
use gpui_kit::component::searchable_list::SearchableVec;
use crate::fs;
use crate::table_paste::{self, Cell};
use crate::ui::draft_row;
use crate::ui::tinted::TINT_HOVER;
use crate::ui::var_token::{TOKEN_EDGE, TOKEN_FILL, TOKEN_RADIUS};
use crate::ui::tokens::alpha;
use crate::ui::{
    FormControl, GhostButton, IconName, MenuButton, MenuItem, check_cell, edit_cell, edit_head, edit_table,
    edit_table_header, remove_cell, var_input,
};

const ENVIRONMENT_WIDTH: Rems = rems(13.);
const SHOWN_CHIPS: usize = 2;
const CHIP_HEIGHT: Rems = rems(1.25);
const CHIP_CLOSE_WIDTH: Rems = rems(0.75);
const MENU_WIDTH: Rems = rems(2.25);

impl Variables {
    fn render_row(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> TableRow {
        let Some(row) = self.row(i) else {
            return self.render_draft(i, window, cx);
        };
        let table = cx.entity().downgrade();
        let name = row.key.read(cx).value().trim().to_string();
        let overridden = self.overrides(&name);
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
            .child(
                edit_cell().child(
                    Input::new(&row.key)
                        .form_control()
                        .when_some(overridden, |input, place| input.suffix(overrides_label(place, cx))),
                ),
            )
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
                    .when(!self.at_workspace(), |cell| cell.child(self.row_menu(i, cx))),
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
            let group = SharedString::from(format!("variable-value-{i}"));
            let input = Input::new(&value.input)
                .form_control()
                .suffix(self.secret_toggle(i, row.secret, group.clone(), cx));
            return div()
                .group(group)
                .w_full()
                .child(var_input::wrap(&value.input, input, cx))
                .into_any_element();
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

    fn environment_chooser(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> Combobox<SearchableVec<String>> {
        let table = cx.entity().downgrade();
        let known = fs::env::names();
        let values: Vec<(String, String, bool)> = row
            .environments()
            .into_iter()
            .map(|name| {
                let value = match row.secret {
                    true => "\u{2022}\u{2022}\u{2022}\u{2022}".to_string(),
                    false => row.value_for(&name).map(|value| value.input.read(cx).value().to_string()).unwrap_or_default(),
                };
                let missing = !name.is_empty() && !known.contains(&name);
                (label_of(&name), value, missing)
            })
            .collect();
        Combobox::new(&row.select)
            .small()
            .w_full()
            .menu_width(rems(12.))
            .render_trigger(move |_, _, cx| {
                let removable = values.len() > 1;
                let only_all = values.len() == 1 && values[0].0 == fs::variable::ALL_ENVIRONMENTS;
                let muted = cx.theme().muted_foreground;
                let chevron = div()
                    .flex_none()
                    .ml_auto()
                    .text_color(muted)
                    .child(gpui_kit::component::Icon::new(IconName::ChevronDown).xsmall());
                if only_all {
                    return h_flex()
                        .w_full()
                        .text_color(muted)
                        .child(fs::variable::ALL_ENVIRONMENTS)
                        .child(chevron);
                }
                let hidden = values.len().saturating_sub(SHOWN_CHIPS);
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1()
                    .overflow_hidden()
                    .children(values.iter().take(SHOWN_CHIPS).map(|(label, value, missing)| {
                        chip(i, label, value, *missing, removable.then(|| table.clone()), cx)
                    }))
                    .when(hidden > 0, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .px_1()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("+{hidden}")),
                        )
                    })
                    .child(chevron)
            })
    }

    fn row_menu(&self, i: usize, cx: &mut Context<Self>) -> MenuButton {
        let table = cx.entity().downgrade();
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
            menu.item(to_place)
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

impl Variables {
    fn secret_toggle(&self, i: usize, secret: bool, group: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, tooltip, color) = match secret {
            true => (IconName::Lock, "Secret, encrypted on this computer. Select to show as plain value", cx.theme().foreground),
            false => (IconName::LockOpen, "Mark as Secret", cx.theme().muted_foreground),
        };
        let button = Button::new(format!("variable-secret-{i}"))
            .ghost()
            .xsmall()
            .icon(Icon::new(icon).text_color(color))
            .tooltip(tooltip)
            .on_click(cx.listener(move |this: &mut Self, _, window, cx| this.set_secret(i, !secret, window, cx)));
        div()
            .when(!secret, |this| this.opacity(0.).group_hover(group, |this| this.opacity(1.)))
            .child(button)
    }
}

fn overrides_label(place: String, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(format!("Overrides {place}"))
}

fn value_heading() -> String {
    match fs::env::read_active() {
        active if active.is_empty() => "Value".to_string(),
        active => format!("Value in {active}"),
    }
}

fn chip(
    i: usize,
    label: &str,
    value: &str,
    missing: bool,
    table: Option<WeakEntity<Variables>>,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let tone = if missing { theme.danger } else { theme.primary };
    let name = label.to_string();
    let group = SharedString::from(format!("variable-env-chip-{i}-{label}"));
    let tip = match (missing, value.is_empty()) {
        (true, _) => format!("{label} doesn't exist anymore"),
        (false, true) => format!("Empty in {label}"),
        (false, false) => format!("{value} in {label}"),
    };
    h_flex()
        .id(group.clone())
        .group(group.clone())
        .flex_none()
        .h(CHIP_HEIGHT)
        .px_1()
        .gap_0p5()
        .rounded(px(TOKEN_RADIUS))
        .border_1()
        .border_color(alpha(tone, TOKEN_EDGE))
        .bg(alpha(tone, TOKEN_FILL))
        .hover(|this| this.bg(alpha(tone, TINT_HOVER)))
        .text_xs()
        .text_color(tone)
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
        .child(label.to_string())
        .when_some(table, |this, table| {
            this.child(
                div()
                    .id(SharedString::from(format!("variable-env-chip-x-{i}-{name}")))
                    .flex_none()
                    .w_0()
                    .overflow_hidden()
                    .group_hover(group, |this| this.w(CHIP_CLOSE_WIDTH))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = table.update(cx, |this, cx| this.drop_environment(i, &name, window, cx));
                    })
                    .child(gpui_kit::component::Icon::new(IconName::Close).xsmall()),
            )
        })
}
