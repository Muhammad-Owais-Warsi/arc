use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::dock::{Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::edit::{Binding, Change, apply, same_binding};
use super::recorder::{KeystrokeRecorder, Purpose, RecorderEvent};
use super::rows::{Row, Source, State, chord_text, matches_keys, matches_name};
use super::agent_change::binding_of;
use super::{dialog, read_user_keymap, table, write_user_keymap};
use crate::actions::arc::OpenKeymapFile;
use crate::actions::keymap_editor::{
    CopyAction, CopyContext, CreateBinding, DeleteBinding, EditBinding, ToggleConflictFilter,
    ToggleExactKeystrokeMatching, ToggleKeystrokeSearch,
};
use crate::agent::icon_button;
use crate::command_palette::ranking::humanize;
use crate::dock::tabs::Playground;
use crate::toast::root::ToastRoot;
use crate::toast::view::ToastVariant;
use crate::ui::button::{Button, ButtonStyle};
use crate::ui::context_menu::RightClickMenu;
use crate::ui::menu::MenuButton;
use crate::ui::tokens::Tokens;
use crate::ui::{IconName, Menu, MenuItem};

const CONTEXT: &str = "KeymapEditor";
const TITLE: &str = "Keymap Editor";
const ICON_WIDTH: Pixels = px(36.);
const ACTION_WIDTH: f32 = 0.30;
const KEYS_WIDTH: f32 = 0.16;
const CONTEXT_WIDTH: f32 = 0.45;
const SOURCE_WIDTH: f32 = 0.09;
const SEARCH_HEIGHT: Rems = rems(2.);
const BUTTONS_WIDTH: Rems = rems(20.);
const STRIPE: f32 = 0.05;
const HOVER: f32 = 0.6;
const DIMMED: f32 = 0.5;
const DIVIDER: f32 = 0.8;
const CONFLICT: f32 = 0.15;
const OPERATORS: [&str; 2] = ["&&", "!"];
const NO_MATCHES: &str = "No matches found for the provided query";
const NO_KEYS: &str = "No keybinds found matching the entered keystrokes";
const NO_CONFLICTS: &str = "No conflicting keybinds found";
const BROKEN_FILE: &str = "keymap.json has a mistake. Fix it with Edit in JSON first.";

#[derive(Clone, Copy)]
struct Shown {
    user: bool,
    default: bool,
    conflicts_only: bool,
}

pub struct KeymapEditor {
    focus: FocusHandle,
    search: Entity<InputState>,
    keys: Entity<KeystrokeRecorder>,
    keystroke_search: bool,
    exact: bool,
    shown_kinds: Shown,
    rows: Vec<Row>,
    shown: Vec<usize>,
    selected: Option<usize>,
    version: Option<KeymapVersion>,
    scroll: UniformListScrollHandle,
}

impl KeymapEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter action names…"));
        let keys = cx.new(|cx| KeystrokeRecorder::new(Purpose::Search, cx));
        cx.subscribe_in(&search, window, |this: &mut Self, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter(cx);
            }
        })
        .detach();
        cx.subscribe_in(&keys, window, |this: &mut Self, _, event: &RecorderEvent, window, cx| match event {
            RecorderEvent::Changed => this.filter(cx),
            RecorderEvent::ToggleExact => this.toggle_exact(&ToggleExactKeystrokeMatching, window, cx),
        })
        .detach();
        let mut editor = Self {
            focus: cx.focus_handle(),
            search,
            keys,
            keystroke_search: false,
            exact: false,
            shown_kinds: Shown { user: true, default: true, conflicts_only: false },
            rows: Vec::new(),
            shown: Vec::new(),
            selected: None,
            version: None,
            scroll: UniformListScrollHandle::new(),
        };
        editor.refresh(cx);
        editor
    }

    pub fn search(&self) -> Entity<InputState> {
        self.search.clone()
    }

    fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.update(cx, |input, cx| input.focus(window, cx));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let version = Some(cx.key_bindings().borrow().version());
        if self.version == version {
            return;
        }
        self.version = version;
        self.rows = table::rows(cx);
        self.filter(cx);
    }

    fn filter(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().to_string();
        let typed = self.keys.read(cx).strokes().to_vec();
        let by_keys = self.keystroke_search;
        let kinds = self.shown_kinds;
        self.shown = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| matches_name(row, &query))
            .filter(|(_, row)| !by_keys || matches_keys(row, &typed, self.exact))
            .filter(|(_, row)| match row.source {
                Some(Source::User) => kinds.user,
                Some(Source::Default) => kinds.default,
                None => true,
            })
            .filter(|(_, row)| !kinds.conflicts_only || row.state == State::Conflict)
            .map(|(ix, _)| ix)
            .collect();
        self.selected = self.selected.filter(|selected| *selected < self.shown.len());
        cx.notify();
    }

    fn selected_row(&self) -> Option<Row> {
        self.shown.get(self.selected?).and_then(|ix| self.rows.get(*ix)).cloned()
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = Some(ix);
        cx.notify();
    }

    fn toggle_keystroke_search(&mut self, _: &ToggleKeystrokeSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.keystroke_search = !self.keystroke_search;
        if self.keystroke_search {
            let exact = Some(self.exact);
            let keys = self.keys.clone();
            keys.update(cx, |keys, cx| keys.set_exact(exact, cx));
            window.on_next_frame(move |window, cx| keys.update(cx, |keys, cx| keys.start(window, cx)));
        } else {
            self.keys.update(cx, |keys, cx| {
                keys.stop(cx);
                keys.clear(cx);
            });
            self.focus_search(window, cx);
        }
        self.filter(cx);
    }

    fn toggle_conflicts(&mut self, _: &ToggleConflictFilter, _: &mut Window, cx: &mut Context<Self>) {
        self.shown_kinds.conflicts_only = !self.shown_kinds.conflicts_only;
        self.filter(cx);
    }

    fn toggle_exact(&mut self, _: &ToggleExactKeystrokeMatching, _: &mut Window, cx: &mut Context<Self>) {
        self.exact = !self.exact;
        let exact = Some(self.exact);
        self.keys.update(cx, |keys, cx| keys.set_exact(exact, cx));
        self.filter(cx);
    }

    fn create(&mut self, _: &CreateBinding, window: &mut Window, cx: &mut Context<Self>) {
        dialog::open(None, self.on_saved(cx), window, cx);
    }

    fn edit(&mut self, _: &EditBinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected_row().filter(|row| row.state != State::Unbound) {
            dialog::open(Some(row), self.on_saved(cx), window, cx);
        }
    }

    fn on_saved(&self, cx: &mut Context<Self>) -> dialog::OnSaved {
        let editor = cx.weak_entity();
        Rc::new(move |binding, window, cx| {
            editor.update(cx, |editor, cx| editor.show_saved(binding, window, cx)).ok();
        })
    }

    fn show_saved(&mut self, saved: Binding, window: &mut Window, cx: &mut Context<Self>) {
        if self.keystroke_search {
            self.keystroke_search = false;
            self.keys.update(cx, |keys, cx| {
                keys.stop(cx);
                keys.clear(cx);
            });
        }
        let title = humanize(&saved.action);
        self.search.update(cx, |input, cx| input.set_value(title, window, cx));
        self.refresh(cx);
        self.filter(cx);
        self.selected = self.shown.iter().position(|ix| {
            let row = &self.rows[*ix];
            row.source == Some(Source::User) && row.chord.is_some() && same_binding(&binding_of(row), &saved)
        });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn delete(&mut self, _: &DeleteBinding, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().filter(|row| row.state != State::Unbound) else {
            return;
        };
        let Some(chord) = row.chord.clone() else {
            return;
        };
        let change = Change::Delete {
            old: Binding {
                context: row.context.clone(),
                chord,
                action: row.action.clone(),
                args: None,
            },
            yours: row.source == Some(Source::User),
        };
        let written = apply(&read_user_keymap(), &change)
            .map_err(|_| BROKEN_FILE.to_string())
            .and_then(|text| write_user_keymap(&text, cx).map_err(|error| error.to_string()));
        if let Err(problem) = written {
            ToastRoot::show_detail(cx, ToastVariant::Error, "Could not remove the keybinding".into(), problem.into());
        }
    }

    fn copy_action(&mut self, _: &CopyAction, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected_row() {
            cx.write_to_clipboard(ClipboardItem::new_string(row.action));
        }
    }

    fn copy_context(&mut self, _: &CopyContext, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected_row().filter(|row| !row.context.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(row.context));
        }
    }

    fn shortcut(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<String> {
        let binding = window.highest_precedence_binding_for_action_in(action, &self.focus)?;
        let os = cx.platform_info().os;
        let chord: Vec<String> = binding.keystrokes().iter().map(|stroke| stroke.unparse(os)).collect();
        Some(chord_text(&chord.join(" "), cfg!(target_os = "macos")))
    }

    fn render_toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::of(cx);
        let editor = cx.weak_entity();
        let kinds = self.shown_kinds;
        h_flex()
            .gap_2()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h(SEARCH_HEIGHT)
                    .px_2()
                    .border_1()
                    .border_color(t.border)
                    .rounded_md()
                    .child(Input::new(&self.search).appearance(false).px_0()),
            )
            .child(
                h_flex()
                    .gap_1()
                    .flex_none()
                    .min_w(BUTTONS_WIDTH)
                    .child(
                        icon_button("keystroke-search", IconName::Keyboard, "Search by Keystrokes", cx)
                            .selected(self.keystroke_search)
                            .on_click(|_, window, cx| window.dispatch_action(ToggleKeystrokeSearch.boxed_clone(), cx)),
                    )
                    .child(MenuButton::new(
                        "keymap-filters",
                        icon_button("keymap-filter-menu", IconName::SlidersHorizontal, "Filters", cx),
                        Anchor::TopRight,
                        move |menu, _, _| filter_menu(menu, kinds, editor.clone()),
                    ))
                    .child(
                        Button::new("edit-in-json", "Edit in JSON")
                            .shortcut(self.shortcut(&OpenKeymapFile, window, cx))
                            .on_click(|_, window, cx| window.dispatch_action(OpenKeymapFile.boxed_clone(), cx)),
                    )
                    .child(
                        Button::new("create-binding", "Create Keybinding")
                            .style(ButtonStyle::Outlined)
                            .shortcut(self.shortcut(&CreateBinding, window, cx))
                            .on_click(|_, window, cx| window.dispatch_action(CreateBinding.boxed_clone(), cx)),
                    ),
            )
    }

    fn render_header(&self, cx: &App) -> impl IntoElement {
        let t = Tokens::of(cx);
        h_flex()
            .py_1()
            .border_b_1()
            .border_color(t.border_variant)
            .child(div().w(ICON_WIDTH).flex_none())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .child(cell(ACTION_WIDTH).child("Action"))
                    .child(cell(KEYS_WIDTH).child("Keystrokes"))
                    .child(cell(CONTEXT_WIDTH).child("Context"))
                    .child(cell(SOURCE_WIDTH).child("Source")),
            )
    }

    fn render_icon(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let t = Tokens::of(cx);
        let (icon, color, tip): (IconName, Hsla, String) = match &row.state {
            State::Unbound => (IconName::TriangleAlert, t.text_muted, "This action is unbound".into()),
            State::Conflict => (IconName::TriangleAlert, t.error, "View conflicts".into()),
            State::Overridden(by) => (
                IconName::Info,
                t.text_muted,
                format!("This keybinding is overridden by the '{by}' binding from your keymap."),
            ),
            State::Normal => (IconName::Pencil, t.text_muted, "Edit Keybinding".into()),
        };
        let pencil = row.state == State::Normal;
        let selected = self.selected == Some(ix);
        div()
            .id(("keymap-icon", ix))
            .size(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .when(pencil && !selected, |this| this.invisible().group_hover(row_group(ix), |this| this.visible()))
            .when(row.state != State::Unbound, |this| {
                this.cursor_pointer()
                    .hover(|this| this.bg(t.ghost_element_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.select(ix, cx);
                        if this.rows.get(this.shown[ix]).is_some_and(|row| row.state == State::Conflict) {
                            this.toggle_conflicts(&ToggleConflictFilter, window, cx);
                        } else {
                            this.edit(&EditBinding, window, cx);
                        }
                    }))
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .child(Icon::new(icon).small().text_color(color))
            .into_any_element()
    }

    fn render_row(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let t = Tokens::of(cx);
        let selected = self.selected == Some(ix);
        let is_mac = cfg!(target_os = "macos");
        let focus = self.focus.clone();
        let editor = cx.weak_entity();
        let unbound = row.state == State::Unbound;
        let divider = t.border.opacity(DIVIDER);
        let icon = self.render_icon(ix, row, cx);
        h_flex()
            .id(("keymap-row", ix))
            .group(row_group(ix))
            .w_full()
            .border_2()
            .border_color(if selected { t.border_focused } else { t.border.opacity(0.) })
            .when(ix % 2 == 1, |this| this.bg(t.text.opacity(STRIPE)))
            .when(row.state == State::Conflict, |this| this.bg(t.error.opacity(CONFLICT)))
            .hover(|this| this.bg(t.element_hover.opacity(HOVER)))
            .when(unbound, |this| {
                this.on_click(cx.listener(move |this, _, window, cx| {
                    this.select(ix, cx);
                    window.focus(&this.focus, cx);
                }))
            })
            .when(!unbound, |this| {
                this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.select(ix, cx);
                    window.focus(&this.focus, cx);
                    if event.click_count() == 2 {
                        this.edit(&EditBinding, window, cx);
                    }
                }))
                .right_click_menu(move |menu: Menu, _, cx| {
                    editor.update(cx, |editor, cx| editor.select(ix, cx)).ok();
                    row_menu(menu.returning_to(focus.clone()))
                })
            })
            .child(
                h_flex()
                    .w(ICON_WIDTH)
                    .flex_none()
                    .self_stretch()
                    .justify_center()
                    .border_r_1()
                    .border_color(divider)
                    .child(icon),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .when(row.state.is_dimmed(), |this| this.opacity(DIMMED))
                    .child(
                        cell(ACTION_WIDTH)
                            .self_stretch()
                            .flex()
                            .items_center()
                            .border_r_1()
                            .border_color(divider)
                            .child(row.title()),
                    )
                    .child(cell(KEYS_WIDTH).child(row.keys_text(is_mac)))
                    .child(cell(CONTEXT_WIDTH).child(context_text(&row.context, t.text_accent)))
                    .child(cell(SOURCE_WIDTH).child(row.source.map(Source::label).unwrap_or_default())),
            )
            .into_any_element()
    }

    fn empty_text(&self) -> &'static str {
        match (self.shown_kinds.conflicts_only, self.keystroke_search) {
            (true, _) => NO_CONFLICTS,
            (false, true) => NO_KEYS,
            (false, false) => NO_MATCHES,
        }
    }
}

fn cell(width: f32) -> Div {
    div()
        .w(relative(width))
        .px_1()
        .py_0p5()
        .whitespace_nowrap()
        .text_ellipsis()
        .overflow_hidden()
}

fn row_group(ix: usize) -> SharedString {
    format!("keymap-row-{ix}").into()
}

fn context_text(context: &str, accent: Hsla) -> StyledText {
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = OPERATORS
        .iter()
        .flat_map(|operator| context.match_indices(operator).map(|(at, found)| at..at + found.len()))
        .map(|range| (range, HighlightStyle::color(accent)))
        .collect();
    highlights.sort_by_key(|(range, _)| range.start);
    StyledText::new(context.to_string()).with_highlights(highlights)
}

fn filter_menu(menu: Menu, kinds: Shown, editor: WeakEntity<KeymapEditor>) -> Menu {
    let toggle = move |change: fn(&mut Shown)| {
        let editor = editor.clone();
        move |_: &mut Window, cx: &mut App| {
            editor
                .update(cx, |editor, cx| {
                    change(&mut editor.shown_kinds);
                    editor.filter(cx);
                })
                .ok();
        }
    };
    menu.shortcuts_in(CONTEXT)
        .heading("Filters")
        .item(
            MenuItem::new("Conflicts", toggle(|kinds| kinds.conflicts_only = !kinds.conflicts_only))
                .checked(kinds.conflicts_only)
                .shortcut(Box::new(ToggleConflictFilter)),
        )
        .separator()
        .heading("Categories")
        .item(MenuItem::new("User", toggle(|kinds| kinds.user = !kinds.user)).checked(kinds.user))
        .item(MenuItem::new("Default", toggle(|kinds| kinds.default = !kinds.default)).checked(kinds.default))
}

fn row_menu(menu: Menu) -> Menu {
    menu.shortcuts_in(CONTEXT)
        .item(MenuItem::action("Edit", Box::new(EditBinding)))
        .item(MenuItem::action("Create", Box::new(CreateBinding)))
        .item(MenuItem::action("Delete", Box::new(DeleteBinding)))
        .separator()
        .item(MenuItem::action("Copy Action", Box::new(CopyAction)))
        .item(MenuItem::action("Copy Context", Box::new(CopyContext)))
}

impl Panel for KeymapEditor {
    fn panel_name(&self) -> &'static str {
        "keymap-editor"
    }

    fn zoomable(&self, _cx: &App) -> bool {
        false
    }
}

impl EventEmitter<PanelEvent> for KeymapEditor {}

impl Focusable for KeymapEditor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Playground for KeymapEditor {
    fn tab_label(&self, _cx: &App) -> SharedString {
        TITLE.into()
    }
}

impl Render for KeymapEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh(cx);
        let t = Tokens::of(cx);
        v_flex()
            .id("keymap-editor")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::toggle_keystroke_search))
            .on_action(cx.listener(Self::toggle_exact))
            .on_action(cx.listener(Self::toggle_conflicts))
            .on_action(cx.listener(Self::create))
            .on_action(cx.listener(Self::edit))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::copy_action))
            .on_action(cx.listener(Self::copy_context))
            .size_full()
            .p_2()
            .gap_1()
            .text_sm()
            .bg(t.background)
            .child(
                v_flex()
                    .gap_2()
                    .child(self.render_toolbar(window, cx))
                    .when(self.keystroke_search, |this| {
                        this.child(
                            h_flex()
                                .gap_2()
                                .child(div().flex_1().child(self.keys.clone()))
                                .child(div().flex_none().min_w(BUTTONS_WIDTH)),
                        )
                    }),
            )
            .child(self.render_header(cx))
            .child(if self.shown.is_empty() {
                div()
                    .py_2()
                    .w_full()
                    .text_center()
                    .text_color(t.text_muted)
                    .child(self.empty_text())
                    .into_any_element()
            } else {
                uniform_list(
                    "keymap-rows",
                    self.shown.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range
                            .filter_map(|ix| Some((ix, this.rows.get(*this.shown.get(ix)?)?.clone())))
                            .map(|(ix, row)| this.render_row(ix, &row, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .w_full()
                .flex_1()
                .into_any_element()
            })
    }
}
