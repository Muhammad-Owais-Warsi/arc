use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{IndexPath, h_flex};
use gpui_kit::*;

use super::ranking::{Ranked, humanize, is_shown, rank};
use super::recent;
use crate::overlay::shell::{OverlayPosition, OverlayRequest, OverlayRoot};
use crate::ui::picker_rows;

struct Entry {
    action: Box<dyn Action>,
    label: SharedString,
    shortcut: Option<Keystroke>,
}

fn entries(window: &Window, cx: &App) -> Vec<Entry> {
    window
        .available_actions(cx)
        .into_iter()
        .filter(|action| is_shown(action.name()))
        .map(|action| Entry {
            label: humanize(action.name()).into(),
            shortcut: shortcut(action.as_ref(), window),
            action,
        })
        .collect()
}

fn shortcut(action: &dyn Action, window: &Window) -> Option<Keystroke> {
    let binding = window.highest_precedence_binding_for_action(action)?;
    let first = binding.keystrokes().first()?;
    Some(Keystroke {
        modifiers: *first.modifiers(),
        key: first.key().into(),
        key_char: None,
    })
}

fn row(entry: &Entry, positions: &[usize], cx: &App) -> AnyElement {
    let style = HighlightStyle {
        color: Some(cx.theme().list_highlight_foreground),
        ..Default::default()
    };
    let label = entry.label.clone();
    let highlights = positions
        .iter()
        .filter_map(|&at| {
            let width = label[at..].chars().next()?.len_utf8();
            Some((at..at + width, style))
        })
        .collect::<Vec<_>>();
    h_flex()
        .flex_1()
        .gap_2()
        .justify_between()
        .child(StyledText::new(label).with_highlights(highlights))
        .children(entry.shortcut.clone().map(|stroke| {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(Kbd::new(stroke).appearance(false))
        }))
        .into_any_element()
}

pub fn open(state: Entity<CommandState>, window: &mut Window, cx: &mut App) {
    if OverlayRoot::is_open(cx) {
        OverlayRoot::hide(cx, window, true);
        return;
    }
    let entries = Rc::new(entries(window, cx));
    let labels: Rc<Vec<String>> = Rc::new(entries.iter().map(|entry| entry.label.to_string()).collect());
    let used = Rc::new(recent::load());
    let rows: Rc<RefCell<Vec<Ranked>>> = Rc::new(RefCell::new(rank("", &labels, &used)));
    state.update(cx, |state, cx| state.set_query("", window, cx));

    let content_state = state.clone();
    let content: Rc<dyn Fn() -> AnyElement> = Rc::new(move || {
        let items = rows
            .borrow()
            .iter()
            .map(|ranked| {
                let entries = entries.clone();
                let ranked = ranked.clone();
                CommandItem::new()
                    .label(entries[ranked.index].label.clone())
                    .child(move |_, cx| row(&entries[ranked.index], &ranked.positions, cx))
            })
            .collect::<Vec<_>>();
        let query_rows = rows.clone();
        let query_labels = labels.clone();
        let query_used = used.clone();
        let query_state = content_state.clone();
        let confirm_rows = rows.clone();
        let confirm_entries = entries.clone();
        picker_rows(
            Command::new(&content_state)
                .bordered(false)
                .filterable(false)
                .placeholder("Execute a command...")
                .max_h(rems(24.))
                .items(items)
                .empty(|_, _, cx| {
                    div()
                        .p_3()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("No matching commands")
                })
                .on_query(move |query, window, cx| {
                    *query_rows.borrow_mut() = rank(query, &query_labels, &query_used);
                    OverlayRoot::refresh(cx);
                    let state = query_state.clone();
                    window.on_next_frame(move |window, cx| {
                        state.update(cx, |state, cx| {
                            state.set_selected_index(Some(IndexPath::new(0)), window, cx);
                        });
                    });
                })
                .on_confirm(move |index, window, cx| {
                    let Some(ranked) = confirm_rows.borrow().get(index.row).cloned() else {
                        return;
                    };
                    let entry = &confirm_entries[ranked.index];
                    recent::record(&entry.label);
                    let action = entry.action.boxed_clone();
                    OverlayRoot::hide(cx, window, false);
                    window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                }),
        )
        .into_any_element()
    });
    let autofocus_state = state.clone();
    let autofocus: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
        autofocus_state.update(cx, |state, cx| state.focus(window, cx));
    });
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content,
            on_cancel: None,
            autofocus: Some(autofocus),
            width: rems(34.),
            backdrop_closable: true,
            position: OverlayPosition::TopCenter,
        },
    );
}
