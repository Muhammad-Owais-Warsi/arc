use crate::ui::GhostButton;
use gpui_kit::component::button::Button;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::{ActiveTheme, Icon, IndexPath, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::panel_model::AgentPanel;
use super::wire::{ConfigChoice, ConfigOption};
use crate::settings::AppSettings;
use crate::ui::IconName;

pub const MODEL_OPTION: &str = "model";

pub struct ChoiceList {
    panel: WeakEntity<AgentPanel>,
    option: String,
    current: String,
    choices: Vec<ConfigChoice>,
    favorites: Vec<usize>,
    others: Vec<usize>,
    selected: Option<IndexPath>,
    query: String,
}

impl ChoiceList {
    pub fn new(panel: WeakEntity<AgentPanel>, option: &ConfigOption, cx: &App) -> Self {
        let mut list = Self {
            panel,
            option: option.id.clone(),
            current: option.current.clone(),
            choices: option.choices.clone(),
            favorites: Vec::new(),
            others: Vec::new(),
            selected: None,
            query: String::new(),
        };
        list.arrange(cx);
        list.selected = list.position_of(&list.current);
        list
    }

    pub fn selected(&self) -> Option<IndexPath> {
        self.selected
    }

    fn arrange(&mut self, cx: &App) {
        let needle = self.query.to_lowercase();
        (self.favorites, self.others) = (0..self.choices.len())
            .filter(|ix| self.choices[*ix].name.to_lowercase().contains(&needle))
            .partition(|ix| self.can_favorite() && is_favorite(&self.choices[*ix].value, cx));
    }

    fn can_favorite(&self) -> bool {
        self.option == MODEL_OPTION
    }

    fn groups(&self) -> impl Iterator<Item = &Vec<usize>> {
        [&self.favorites, &self.others]
            .into_iter()
            .filter(|group| !group.is_empty())
    }

    fn choice(&self, ix: IndexPath) -> Option<&ConfigChoice> {
        let choice = self.groups().nth(ix.section)?.get(ix.row)?;
        self.choices.get(*choice)
    }

    fn position_of(&self, value: &str) -> Option<IndexPath> {
        self.groups().enumerate().find_map(|(section, group)| {
            group
                .iter()
                .position(|ix| self.choices[*ix].value == value)
                .map(|row| IndexPath::new(row).section(section))
        })
    }
}

fn is_favorite(value: &str, cx: &App) -> bool {
    AppSettings::global(cx)
        .agent
        .favorite_models
        .iter()
        .any(|favorite| favorite == value)
}

fn toggle_favorite(value: &str, cx: &mut App) {
    let favorites = &mut AppSettings::global_mut(cx).agent.favorite_models;
    match favorites.iter().position(|favorite| favorite == value) {
        Some(ix) => {
            favorites.remove(ix);
        }
        None => favorites.push(value.to_string()),
    }
    AppSettings::save(cx);
}

fn star(value: String, group: SharedString, cx: &mut Context<ListState<ChoiceList>>) -> AnyElement {
    let favorite = is_favorite(&value, cx);
    div()
        .when(!favorite, |this| {
            this.invisible().group_hover(group, |this| this.visible())
        })
        .child(
            Button::new(SharedString::from(format!("agent-favorite-{value}")))
                .ghost_on_panel(cx)
                .xsmall()
                .icon(if favorite {
                    Icon::new(IconName::StarFilled).text_color(cx.theme().primary)
                } else {
                    Icon::new(IconName::Star)
                })
                .tooltip(if favorite { "Unfavorite" } else { "Favorite" })
                .on_click(cx.listener(move |list, _, window, cx| {
                    cx.stop_propagation();
                    toggle_favorite(&value, cx);
                    let choices = list.delegate_mut();
                    let selected = choices
                        .selected
                        .and_then(|ix| choices.choice(ix))
                        .map(|choice| choice.value.clone());
                    choices.arrange(cx);
                    let selected = selected.and_then(|value| choices.position_of(&value));
                    list.set_selected_index(selected, window, cx);
                })),
        )
        .into_any_element()
}

impl ListDelegate for ChoiceList {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.query = query.to_string();
        self.arrange(cx);
        let is_empty = self.favorites.is_empty() && self.others.is_empty();
        self.selected = (!is_empty).then(|| IndexPath::new(0));
        Task::ready(())
    }

    fn sections_count(&self, _: &App) -> usize {
        self.groups().count().max(1)
    }

    fn items_count(&self, section: usize, _: &App) -> usize {
        self.groups().nth(section).map_or(0, Vec::len)
    }

    fn render_section_header(
        &mut self,
        section: usize,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<impl IntoElement> {
        if self.favorites.is_empty() {
            return None;
        }
        let heading = h_flex().w_full().h_7().px_2();
        Some(match section {
            0 => heading
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Favorite"),
            _ => heading.child(div().w_full().h_px().bg(cx.theme().border)),
        })
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let choice = self.choice(ix)?.clone();
        let group = SharedString::from(format!("agent-choice-{}", choice.value));
        let current = choice.value == self.current;
        let can_favorite = self.can_favorite();
        Some(
            ListItem::new(ix)
                .px_2()
                .rounded_md()
                .selected(self.selected == Some(ix))
                .child(
                    h_flex()
                        .group(group.clone())
                        .w_full()
                        .gap_2()
                        .text_sm()
                        .child(div().flex_1().min_w_0().truncate().child(choice.name))
                        .when(can_favorite, |this| {
                            this.child(star(choice.value, group, cx))
                        })
                        .when(current, |this| {
                            this.child(
                                Icon::new(IconName::Check)
                                    .xsmall()
                                    .text_color(cx.theme().primary),
                            )
                        }),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .p_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child("No matches")
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
        cx.notify();
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let Some(choice) = self
            .selected
            .and_then(|ix| self.choice(ix))
            .map(|choice| choice.value.clone())
        else {
            return;
        };
        let (panel, option) = (self.panel.clone(), self.option.clone());
        window.defer(cx, move |window, cx| {
            let _ = panel.update(cx, |panel, cx| {
                panel.choose(option, choice, cx);
                panel.close_picker(window, cx);
            });
        });
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let panel = self.panel.clone();
        window.defer(cx, move |window, cx| {
            let _ = panel.update(cx, |panel, cx| panel.close_picker(window, cx));
        });
    }
}
