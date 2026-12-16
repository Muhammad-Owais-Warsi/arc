use chrono::{Local, Utc};
use gpui_kit::component::input::InputState;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::{ActiveTheme, Sizable, IndexPath, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::ThreadsSidebar;
use crate::actions::agent::DeleteThread;
use crate::agent::{
    AgentStore, PastThread, Period, can_delete, icon_button, icon_button_with, title_field,
    working_dots,
};
use crate::ui::IconName;
use crate::ui::ghost::GhostButton;

const ROW: &str = "thread-row";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Workspace,
    Everywhere,
}

impl Scope {
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Workspace => "Search threads…",
            Self::Everywhere => "Search all threads…",
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Activity {
    pub current: Option<String>,
    pub working: bool,
    pub frame: usize,
}

struct Section {
    period: Option<Period>,
    threads: Vec<PastThread>,
}

pub struct ThreadList {
    agents: Entity<AgentStore>,
    sidebar: WeakEntity<ThreadsSidebar>,
    scope: Scope,
    sections: Vec<Section>,
    activity: Activity,
    notice: SharedString,
    selected: Option<IndexPath>,
    hovered: Option<String>,
    renaming: Option<(String, Entity<InputState>)>,
}

impl ThreadList {
    pub fn new(sidebar: WeakEntity<ThreadsSidebar>, agents: Entity<AgentStore>) -> Self {
        Self {
            agents,
            sidebar,
            scope: Scope::Workspace,
            sections: Vec::new(),
            activity: Activity::default(),
            notice: SharedString::default(),
            selected: None,
            hovered: None,
            renaming: None,
        }
    }

    pub fn show(&mut self, scope: Scope, threads: Vec<PastThread>, notice: SharedString) {
        let today = Local::now().date_naive();
        self.scope = scope;
        self.notice = notice;
        self.sections.clear();
        for thread in threads {
            let period = (scope == Scope::Everywhere).then(|| {
                let day = thread
                    .updated
                    .map(|updated| updated.with_timezone(&Local).date_naive());
                Period::of(day, today)
            });
            match self.sections.last_mut() {
                Some(section) if section.period == period => section.threads.push(thread),
                _ => self.sections.push(Section {
                    period,
                    threads: vec![thread],
                }),
            }
        }
    }

    pub fn set_activity(&mut self, activity: Activity) {
        self.activity = activity;
    }

    pub fn set_renaming(&mut self, renaming: Option<(String, Entity<InputState>)>) {
        self.renaming = renaming;
    }

    pub fn pointed(&self) -> Option<&PastThread> {
        let hovered = self.hovered.as_ref();
        self.threads()
            .find(|thread| hovered == Some(&thread.id))
            .or_else(|| self.chosen())
            .or_else(|| {
                let current = self.activity.current.as_ref();
                self.threads().find(|thread| current == Some(&thread.id))
            })
    }

    pub fn ignore_mouse(&mut self) {
        self.hovered = None;
    }

    fn hover(&mut self, thread: &str, entered: bool) {
        if entered {
            self.hovered = Some(thread.to_string());
        } else if self.hovered.as_deref() == Some(thread) {
            self.hovered = None;
        }
    }

    fn threads(&self) -> impl Iterator<Item = &PastThread> {
        self.rows().map(|(_, thread)| thread)
    }

    pub fn count(&self) -> usize {
        self.sections
            .iter()
            .map(|section| section.threads.len())
            .sum()
    }

    pub fn neighbour(&self, step: isize) -> Option<IndexPath> {
        let rows: Vec<IndexPath> = self.rows().map(|(row, _)| row).collect();
        let at = self
            .selected
            .and_then(|selected| rows.iter().position(|row| *row == selected));
        let next = match at {
            Some(at) => at
                .saturating_add_signed(step)
                .min(rows.len().saturating_sub(1)),
            None => 0,
        };
        rows.get(next).copied()
    }

    pub fn position(&self, id: &str) -> Option<IndexPath> {
        self.rows()
            .find(|(_, thread)| thread.id == id)
            .map(|(row, _)| row)
    }

    fn rows(&self) -> impl Iterator<Item = (IndexPath, &PastThread)> {
        self.sections.iter().enumerate().flat_map(|(nth, section)| {
            section
                .threads
                .iter()
                .enumerate()
                .map(move |(row, thread)| (IndexPath::new(row).section(nth), thread))
        })
    }

    pub fn chosen(&self) -> Option<&PastThread> {
        let selected = self.selected?;
        self.sections
            .get(selected.section)?
            .threads
            .get(selected.row)
    }

    fn render_title(&self, thread: &PastThread) -> Div {
        match &self.renaming {
            Some((id, input)) if *id == thread.id => h_flex().h_6().child(title_field(input)),
            _ => div().text_sm().truncate().child(thread.title.clone()),
        }
    }

    fn render_actions(&self, thread: &PastThread, is_current: bool, cx: &App) -> impl IntoElement {
        let background = if is_current {
            cx.theme().secondary_active
        } else {
            cx.theme().accent
        };
        let (edit, delete) = (self.sidebar.clone(), self.sidebar.clone());
        let (edited, deleted) = (thread.clone(), thread.clone());
        h_flex()
            .absolute()
            .top_1()
            .right_1()
            .pl_1()
            .gap_0p5()
            .bg(background)
            .opacity(0.)
            .group_hover(ROW, |this| this.opacity(1.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                icon_button("thread-edit", IconName::Pencil, "Edit Thread Title", cx)
                    .ghost_on_row(cx)
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = edit.update(cx, |sidebar, cx| {
                            sidebar.edit_title(&edited, window, cx);
                        });
                    }),
            )
            .when(can_delete(&thread.agent, cx), |this| {
                this.child(
                    icon_button_with(
                        "thread-delete",
                        IconName::Trash,
                        "Delete Thread",
                        |hint| hint.action(&DeleteThread, Some("ThreadsSidebar")),
                        cx,
                    )
                    .ghost_on_row(cx)
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = delete.update(cx, |sidebar, cx| {
                            sidebar.confirm_delete(deleted.clone(), window, cx);
                        });
                    }),
                )
            })
    }

    fn details(&self, thread: &PastThread, cx: &App) -> Div {
        let age = thread.age(Utc::now());
        let place = (self.scope == Scope::Everywhere).then(|| thread.workspace.clone());
        h_flex()
            .gap_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .when_some(place, |this, place| {
                this.child(div().min_w_0().truncate().child(place))
                    .child(div().flex_none().opacity(0.5).child("•"))
            })
            .child(div().flex_none().child(age))
    }
}

impl ListDelegate for ThreadList {
    type Item = ListItem;

    fn sections_count(&self, _: &App) -> usize {
        self.sections.len().max(1)
    }

    fn items_count(&self, section: usize, _: &App) -> usize {
        self.sections
            .get(section)
            .map_or(0, |section| section.threads.len())
    }

    fn render_section_header(
        &mut self,
        section: usize,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<impl IntoElement> {
        let period = self.sections.get(section)?.period?;
        Some(
            div()
                .px_2p5()
                .pt_3()
                .pb_1()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(period.label()),
        )
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let thread = self.sections.get(ix.section)?.threads.get(ix.row)?;
        let is_current = self.activity.current.as_ref() == Some(&thread.id);
        let is_renaming = self.renaming.as_ref().is_some_and(|(id, _)| *id == thread.id);
        let hovered = thread.id.clone();
        let mark = if is_current && self.activity.working {
            working_dots(self.activity.frame, cx).into_any_element()
        } else {
            self.agents
                .read(cx)
                .icon(&thread.agent)
                .small()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        };
        Some(
            ListItem::new(ix)
                .p_0()
                .child(
                    h_flex()
                        .id("thread-row")
                        .group(ROW)
                        .relative()
                        .on_hover(cx.listener(move |list, entered: &bool, _, _| {
                            list.delegate_mut().hover(&hovered, *entered);
                        }))
                        .w_full()
                        .px_2()
                        .py_1p5()
                        .when(is_current, |this| this.bg(cx.theme().secondary_active))
                        .items_start()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .flex_none()
                                .w_4()
                                .h_6()
                                .justify_center()
                                .child(mark),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(self.render_title(thread))
                                .child(self.details(thread, cx)),
                        )
                        .when(!is_renaming, |this| {
                            this.child(self.render_actions(thread, is_current, cx))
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
            .child(self.notice.clone())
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
        let sidebar = self.sidebar.clone();
        window.defer(cx, move |window, cx| {
            let _ = sidebar.update(cx, |sidebar, cx| sidebar.open_chosen(window, cx));
        });
    }
}
