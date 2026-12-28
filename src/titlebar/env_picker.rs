use gpui_kit::base::actions::Cancel;
use gpui_kit::component::button::Button;
use gpui_kit::component::command::{Command, CommandItem};
use gpui_kit::component::input::Delete;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::TitleBarView;
use crate::ui::{GhostButton, IconName, PICKER_WIDTH, create_row, picker_panel, prepare_picker};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvMode {
    Pick,
    Rename(String),
    Delete { name: String, note: String },
}

enum Picked {
    Environment(String),
    NoEnvironment,
    Create,
    Variables,
}

impl TitleBarView {
    pub fn opened_env_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.env_mode = EnvMode::Pick;
        let environments = self.environments.read(cx);
        let active = environments.active().to_string();
        let row = environments
            .names()
            .iter()
            .position(|name| *name == active)
            .unwrap_or(environments.names().len());
        prepare_picker(&self.env_palette, Some(row), window, cx);
    }

    pub fn start_rename(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.env_mode = EnvMode::Rename(name.to_string());
        self.refill(name, window, cx);
    }

    pub fn start_delete(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.environments.read(cx).usage(name).note();
        self.env_mode = EnvMode::Delete {
            name: name.to_string(),
            note,
        };
        self.refill("", window, cx);
    }

    pub fn clone_environment(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let copy = self
            .environments
            .update(cx, |environments, cx| environments.clone_of(name, cx));
        if let Some(copy) = copy {
            self.start_rename(&copy, window, cx);
        }
    }

    fn back_to_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.env_mode = EnvMode::Pick;
        self.refill("", window, cx);
    }

    fn refill(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.env_palette.clone();
        palette.update(cx, |state, cx| state.set_query(query, window, cx));
        window.defer(cx, move |window, cx| {
            palette.update(cx, |state, cx| state.focus(window, cx));
        });
        cx.notify();
    }

    fn picked(&self, row: usize, cx: &App) -> Picked {
        let names = self.environments.read(cx).names();
        let query = self.env_palette.read(cx).query(cx);
        let creates = create_row(&query, &query, &known(names), |name| name.to_string()).is_some();
        match row {
            row if row < names.len() => Picked::Environment(names[row].clone()),
            row if row == names.len() => Picked::NoEnvironment,
            row if row == names.len() + 1 && creates => Picked::Create,
            _ => Picked::Variables,
        }
    }

    fn confirm_pick(&mut self, row: usize, cx: &mut Context<Self>) {
        let query = self.env_palette.read(cx).query(cx).trim().to_string();
        match self.picked(row, cx) {
            Picked::Environment(name) => self.activate(&name, cx),
            Picked::NoEnvironment => self.activate("", cx),
            Picked::Create => {
                self.environments
                    .update(cx, |environments, cx| environments.add(&query, cx));
                self.close_env_picker(cx);
            }
            Picked::Variables => {
                self.close_env_picker(cx);
                self.environments
                    .update(cx, |environments, cx| environments.open_variables(cx));
            }
        }
    }

    fn activate(&mut self, name: &str, cx: &mut Context<Self>) {
        self.environments
            .update(cx, |environments, cx| environments.activate(name, cx));
        self.close_env_picker(cx);
    }

    fn confirm_rename(&mut self, old: &str, window: &mut Window, cx: &mut Context<Self>) {
        let new = self.env_palette.read(cx).query(cx).trim().to_string();
        let renamed = self
            .environments
            .update(cx, |environments, cx| environments.rename(old, &new, cx));
        if renamed {
            self.back_to_list(window, cx);
        }
    }

    fn confirm_delete(&mut self, name: &str, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if row == 0 {
            self.environments
                .update(cx, |environments, cx| environments.delete(name, cx));
        }
        self.back_to_list(window, cx);
    }

    fn highlighted_environment(&self, cx: &App) -> Option<String> {
        let row = self.env_palette.read(cx).selected_index()?.row;
        self.environments.read(cx).names().get(row).cloned()
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.env_mode != EnvMode::Pick || event.keystroke.key != "f2" {
            return;
        }
        if let Some(name) = self.highlighted_environment(cx) {
            cx.stop_propagation();
            self.start_rename(&name, window, cx);
        }
    }

    fn delete_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let empty = self.env_palette.read(cx).query(cx).is_empty();
        if self.env_mode != EnvMode::Pick || !empty {
            return false;
        }
        let Some(name) = self.highlighted_environment(cx) else {
            return false;
        };
        self.start_delete(&name, window, cx);
        true
    }
}

pub fn env_picker(this: &Entity<TitleBarView>, cx: &mut App) -> AnyElement {
    let mode = this.read(cx).env_mode.clone();
    let command = match &mode {
        EnvMode::Pick => pick_list(this, cx),
        EnvMode::Rename(old) => rename_list(this, old, cx),
        EnvMode::Delete { name, note } => delete_list(this, name, note, cx),
    };
    let on_key = this.downgrade();
    let on_delete = this.downgrade();
    let on_cancel = this.downgrade();
    div()
        .capture_key_down(move |event, window, cx| {
            let _ = on_key.update(cx, |view, cx| view.key_down(event, window, cx));
        })
        .capture_action(move |_: &Delete, window, cx| {
            let handled = on_delete.update(cx, |view, cx| view.delete_key(window, cx));
            if handled.unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .when(mode != EnvMode::Pick, |this| {
            this.capture_action(move |_: &Cancel, window, cx| {
                cx.stop_propagation();
                let _ = on_cancel.update(cx, |view, cx| view.back_to_list(window, cx));
            })
        })
        .child(picker_panel(command.w(PICKER_WIDTH).bordered(false), cx))
        .into_any_element()
}

fn pick_list(this: &Entity<TitleBarView>, cx: &mut App) -> Command {
    let view = this.read(cx);
    let environments = view.environments.read(cx);
    let names = environments.names().to_vec();
    let active = environments.active().to_string();
    let palette = view.env_palette.clone();
    let query = palette.read(cx).query(cx);
    let rows = names.iter().enumerate().map(|(ix, name)| {
        let row = this.downgrade();
        let name = name.clone();
        let checked = name == active;
        CommandItem::new()
            .label(name.clone())
            .child(move |_, cx| environment_row(ix, &name, checked, row.clone(), cx))
    });
    let items: Vec<CommandItem> = rows
        .chain(std::iter::once(
            CommandItem::new().label("No environment").checked(active.is_empty()),
        ))
        .chain(create_row(&query, &query, &known(&names), |name| format!("Create \"{name}\"")))
        .chain(std::iter::once(
            CommandItem::new()
                .label("Workspace Variables")
                .icon(IconName::BriefcaseBusiness),
        ))
        .collect();
    let confirm = this.downgrade();
    Command::new(&palette)
        .placeholder("Find or create an environment…")
        .items(items)
        .on_confirm(move |index, _, cx| {
            let _ = confirm.update(cx, |view, cx| view.confirm_pick(index.row, cx));
        })
}

fn rename_list(this: &Entity<TitleBarView>, old: &str, cx: &mut App) -> Command {
    let view = this.read(cx);
    let palette = view.env_palette.clone();
    let typed = palette.read(cx).query(cx).trim().to_string();
    let problem = view.environments.read(cx).problem_with(&typed, Some(old));
    let label = problem.clone().unwrap_or_else(|| format!("Rename to “{typed}”"));
    let confirm = this.downgrade();
    let old = old.to_string();
    let heading = format!("Rename {old}");
    Command::new(&palette)
        .placeholder("New name")
        .filterable(false)
        .header(move |_, _, cx| hint(&heading, cx))
        .items([CommandItem::new()
            .label(label)
            .icon(IconName::SquarePen)
            .disabled(problem.is_some())])
        .on_confirm(move |_, window, cx| {
            let _ = confirm.update(cx, |view, cx| view.confirm_rename(&old, window, cx));
        })
}

fn delete_list(this: &Entity<TitleBarView>, name: &str, note: &str, cx: &mut App) -> Command {
    let palette = this.read(cx).env_palette.clone();
    let confirm = this.downgrade();
    let name = name.to_string();
    let heading = format!("{note}. This can't be undone.");
    Command::new(&palette)
        .placeholder("Enter deletes, Esc goes back")
        .filterable(false)
        .header(move |_, _, cx| hint(&heading, cx))
        .items([
            CommandItem::new()
                .label(format!("Delete {name}"))
                .icon(Icon::new(IconName::Trash).text_color(cx.theme().danger)),
            CommandItem::new().label("Cancel"),
        ])
        .on_confirm(move |index, window, cx| {
            let _ = confirm.update(cx, |view, cx| view.confirm_delete(&name, index.row, window, cx));
        })
}

fn hint(text: &str, cx: &App) -> Div {
    div()
        .px_3()
        .pt_2()
        .pb_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_string())
}

fn environment_row(
    ix: usize,
    name: &str,
    checked: bool,
    view: WeakEntity<TitleBarView>,
    cx: &App,
) -> Div {
    let group = SharedString::from(format!("env-row-{ix}"));
    let action = |id: &str, icon: IconName, tip: &'static str, run: fn(&mut TitleBarView, &str, &mut Window, &mut Context<TitleBarView>)| {
        let view = view.clone();
        let name = name.to_string();
        Button::new(SharedString::from(format!("env-{id}-{ix}")))
            .ghost_on_panel(cx)
            .xsmall()
            .icon(icon)
            .tooltip(tip)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                let _ = view.update(cx, |view, cx| run(view, &name, window, cx));
            })
    };
    h_flex()
        .group(group.clone())
        .w_full()
        .gap_1()
        .child(div().flex_1().min_w_0().truncate().child(name.to_string()))
        .child(
            h_flex()
                .invisible()
                .group_hover(group, |this| this.visible())
                .child(action("rename", IconName::SquarePen, "Rename (F2)", TitleBarView::start_rename))
                .child(action("clone", IconName::Copy, "Clone", TitleBarView::clone_environment))
                .child(action("delete", IconName::Trash, "Delete", TitleBarView::start_delete)),
        )
        .child(
            div()
                .flex_none()
                .size_4()
                .when(checked, |this| this.child(Icon::new(IconName::Check).small())),
        )
}

fn known(names: &[String]) -> Vec<SharedString> {
    names.iter().map(|name| name.clone().into()).collect()
}
