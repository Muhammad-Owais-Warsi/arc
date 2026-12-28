use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::Variables;
use crate::fs;
use crate::fs::variable::{ALL_ENVIRONMENTS, Variable};
use crate::fs::variables::Target;
use crate::overlay::shell::OverlayPosition;
use crate::overlay::{OverlayRequest, OverlayRoot};
use crate::ui::{FormControl, GhostButton, IconName, MenuButton, MenuItem};

const WIDTH: Rems = rems(26.);
const LABEL_WIDTH: Rems = rems(5.);

#[derive(Clone)]
struct Home {
    focus: FocusHandle,
    table: WeakEntity<Variables>,
    start: Option<PathBuf>,
}

#[derive(Default)]
struct Homes(Option<Home>);

impl Global for Homes {}

pub fn offer_home(focus: &FocusHandle, table: &Entity<Variables>, start: Option<PathBuf>, window: &Window, cx: &mut App) {
    if !focus.contains_focused(window, cx) {
        return;
    }
    let same = cx
        .try_global::<Homes>()
        .and_then(|homes| homes.0.as_ref())
        .is_some_and(|home| home.focus == *focus && home.start == start);
    if !same {
        cx.set_global(Homes(Some(Home {
            focus: focus.clone(),
            table: table.downgrade(),
            start,
        })));
    }
}

fn home_of(window: &Window, cx: &App) -> Option<Home> {
    cx.try_global::<Homes>()
        .and_then(|homes| homes.0.clone())
        .filter(|home| home.focus.contains_focused(window, cx))
}

#[derive(Clone)]
enum Place {
    Own(WeakEntity<Variables>),
    Shared(Target),
}

pub fn can_make(input: &Entity<InputState>, cx: &App) -> bool {
    let state = input.read(cx);
    !state.presentation().is_masked() && !state.selected_range().is_empty()
}

pub fn open(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    if !can_make(input, cx) {
        return;
    }
    let home = home_of(window, cx);
    let prompt = cx.new(|cx| MakeVariable::new(input.clone(), home, window, cx));
    let name = prompt.read(cx).name.clone();
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content: Rc::new(move || prompt.clone().into_any_element()),
            on_cancel: None,
            autofocus: Some(Rc::new(move |window, cx| {
                name.update(cx, |name, cx| name.focus(window, cx));
            })),
            width: WIDTH,
            backdrop_closable: true,
            position: OverlayPosition::Center,
        },
    );
}

struct MakeVariable {
    source: Entity<InputState>,
    selection: std::ops::Range<usize>,
    value: String,
    name: Entity<InputState>,
    places: Vec<(String, Place)>,
    place: usize,
    environment: String,
    problem: Option<SharedString>,
}

impl MakeVariable {
    fn new(source: Entity<InputState>, home: Option<Home>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = source.read(cx);
        let selection = state.selected_range();
        let value = state.value().get(selection.clone()).unwrap_or_default().to_string();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        cx.subscribe_in(&name, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.confirm(window, cx),
            InputEvent::Change => {
                this.problem = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        let shared = home
            .as_ref()
            .and_then(|home| home.start.as_deref())
            .map(fs::variables::destinations)
            .unwrap_or_else(|| vec![("Workspace".to_string(), Target::Workspace)]);
        let places: Vec<(String, Place)> = home
            .map(|home| ("This request".to_string(), Place::Own(home.table)))
            .into_iter()
            .chain(shared.into_iter().map(|(label, target)| (label, Place::Shared(target))))
            .collect();
        Self {
            source,
            selection,
            value,
            name,
            places,
            place: 0,
            environment: String::new(),
            problem: None,
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.name.read(cx).value().trim().to_string();
        if let Err(problem) = valid_name(&key) {
            self.problem = Some(problem.into());
            cx.notify();
            return;
        }
        let variable = Variable {
            environment: self.environment.clone(),
            ..Variable::new(key.clone(), self.value.clone())
        };
        let saved = match self.places.get(self.place).map(|(_, place)| place.clone()) {
            Some(Place::Own(table)) => table
                .update(cx, |table, cx| table.add_variable(variable, window, cx))
                .map_err(|_| "This request was closed".to_string()),
            Some(Place::Shared(target)) => fs::variables::copy_into(&target, &variable).map_err(|err| err.to_string()),
            None => Err("Pick where to keep it".to_string()),
        };
        if let Err(problem) = saved {
            self.problem = Some(problem.into());
            cx.notify();
            return;
        }
        let selection = self.selection.clone();
        self.source.update(cx, |state, cx| {
            state.set_selected_range(selection, cx);
            state.replace(format!("{{{{{key}}}}}"), window, cx);
        });
        OverlayRoot::hide(cx, window, false);
    }

    fn place_picker(&self, cx: &mut Context<Self>) -> MenuButton {
        let prompt = cx.entity().downgrade();
        let chosen = self.places.get(self.place).map(|(label, _)| label.clone()).unwrap_or_default();
        let options: Vec<(usize, String, IconName)> = self
            .places
            .iter()
            .enumerate()
            .map(|(ix, (label, place))| (ix, label.clone(), place_icon(place)))
            .collect();
        let current = self.place;
        let trigger = picker_trigger("make-variable-place", chosen, cx);
        MenuButton::new("make-variable-place-menu", trigger, Anchor::TopLeft, move |mut menu, _, _| {
            for (ix, label, icon) in options.clone() {
                let prompt = prompt.clone();
                menu = menu.item(
                    MenuItem::new(label, move |_, cx| {
                        let _ = prompt.update(cx, |this, cx| {
                            this.place = ix;
                            cx.notify();
                        });
                    })
                    .icon(icon)
                    .checked(ix == current),
                );
            }
            menu
        })
    }

    fn environment_picker(&self, cx: &mut Context<Self>) -> MenuButton {
        let prompt = cx.entity().downgrade();
        let chosen = self.environment.clone();
        let label = if chosen.is_empty() { ALL_ENVIRONMENTS.to_string() } else { chosen.clone() };
        let trigger = picker_trigger("make-variable-env", label, cx);
        MenuButton::new("make-variable-env-menu", trigger, Anchor::TopLeft, move |mut menu, _, _| {
            for name in std::iter::once(ALL_ENVIRONMENTS.to_string()).chain(fs::env::names()) {
                let prompt = prompt.clone();
                let tag = fs::variable::tag(&name);
                let checked = tag == chosen;
                menu = menu.item(
                    MenuItem::new(name, move |_, cx| {
                        let _ = prompt.update(cx, |this, cx| {
                            this.environment = tag.clone();
                            cx.notify();
                        });
                    })
                    .checked(checked),
                );
            }
            menu
        })
    }
}

impl Render for MakeVariable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger, border) = (cx.theme().muted_foreground, cx.theme().danger, cx.theme().border);
        let field = |label: &'static str, control: AnyElement| {
            h_flex()
                .gap_3()
                .child(div().flex_none().w(LABEL_WIDTH).text_sm().text_color(muted).child(label))
                .child(h_flex().flex_1().min_w_0().child(control))
        };
        let note = self
            .problem
            .clone()
            .unwrap_or_else(|| "The selected text becomes the value and is replaced with the variable.".into());
        v_flex()
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child("Make Variable")
                    .child(field("Name", Input::new(&self.name).form_control().into_any_element()))
                    .child(field(
                        "Value",
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_sm()
                            .truncate()
                            .child(self.value.clone())
                            .into_any_element(),
                    ))
                    .child(field("Keep in", self.place_picker(cx).into_any_element()))
                    .child(field("Use in", self.environment_picker(cx).into_any_element()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .when(self.problem.is_some(), |note| note.text_color(danger))
                            .child(note),
                    ),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        Button::new("make-variable-cancel")
                            .ghost_on_panel(cx)
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| OverlayRoot::hide(cx, window, true)),
                    )
                    .child(
                        Button::new("make-variable-confirm")
                            .primary()
                            .small()
                            .label("Make Variable")
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}

fn picker_trigger(id: &'static str, label: String, cx: &App) -> Button {
    Button::new(id)
        .ghost_on_panel(cx)
        .small()
        .label(label)
        .icon(IconName::ChevronDown)
}

fn place_icon(place: &Place) -> IconName {
    match place {
        Place::Own(_) => IconName::File,
        Place::Shared(Target::Folder(_)) => IconName::Folder,
        Place::Shared(Target::Workspace) => IconName::BriefcaseBusiness,
    }
}

pub fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Give it a name".to_string());
    }
    if name.contains(['{', '}']) || name.chars().any(char::is_whitespace) {
        return Err("Names can't have spaces or braces".to_string());
    }
    Ok(())
}
