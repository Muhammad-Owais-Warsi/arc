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
    shown: Vec<usize>,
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
            shown: Vec::new(),
            selected: None,
            query: String::new(),
        };
        list.arrange(cx);
        list.selected = list
            .shown
            .iter()
            .position(|ix| list.choices[*ix].value == list.current)
            .map(IndexPath::new);
        list
    }

    pub fn selected(&self) -> Option<IndexPath> {
        self.selected
    }

    fn arrange(&mut self, cx: &App) {
        let needle = self.query.to_lowercase();
        self.shown = (0..self.choices.len())
            .filter(|ix| self.choices[*ix].name.to_lowercase().contains(&needle))
            .collect();
        let choices = &self.choices;
        self.shown
            .sort_by_key(|ix| !is_favorite(&choices[*ix].value, cx));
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

fn star(ix: usize, value: String, group: SharedString, cx: &mut Context<ListState<ChoiceList>>) -> AnyElement {
    let favorite = is_favorite(&value, cx);
    div()
        .when(!favorite, |this| {
            this.invisible().group_hover(group, |this| this.visible())
        })
        .child(
            Button::new(("agent-favorite", ix))
                .ghost_on_panel(cx)
                .xsmall()
                .icon(Icon::new(if favorite {
                    IconName::StarFilled
                } else {
                    IconName::Star
                }))
                .tooltip(if favorite { "Unfavorite" } else { "Favorite" })
                .on_click(cx.listener(move |list, _, _, cx| {
                    cx.stop_propagation();
                    toggle_favorite(&value, cx);
                    list.delegate_mut().arrange(cx);
                    cx.notify();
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
        self.selected = (!self.shown.is_empty()).then(|| IndexPath::new(0));
        Task::ready(())
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.shown.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let choice = self.choices.get(*self.shown.get(ix.row)?)?.clone();
        let group = SharedString::from(format!("agent-choice-{}", ix.row));
        let current = choice.value == self.current;
        let can_favorite = self.option == MODEL_OPTION;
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
                            this.child(star(ix.row, choice.value, group, cx))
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
            .and_then(|ix| self.shown.get(ix.row))
            .map(|ix| self.choices[*ix].value.clone())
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
