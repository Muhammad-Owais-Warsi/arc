use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme, Icon, IndexPath, Sizable, h_flex};
use gpui_kit::*;

use crate::fs::variables::{Sighting, Spot};
use crate::overlay::shell::{OverlayPosition, OverlayRequest, OverlayRoot};
use crate::theme::MONO_FONT;
use crate::ui::{IconName, picker_rows};

pub fn matching(sightings: &[Sighting], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    sightings
        .iter()
        .enumerate()
        .filter(|(_, sighting)| {
            query.is_empty()
                || sighting.variable.key.to_lowercase().contains(&query)
                || sighting.place.to_lowercase().contains(&query)
        })
        .map(|(ix, _)| ix)
        .collect()
}

pub fn open(window: &mut Window, cx: &mut App, on_pick: impl Fn(&Spot, &mut Window, &mut App) + 'static) {
    if OverlayRoot::is_open(cx) {
        OverlayRoot::hide(cx, window, true);
    }
    let state = cx.new(|cx| CommandState::new(window, cx));
    let sightings = Rc::new(crate::fs::variables::sightings());
    let rows = Rc::new(RefCell::new(matching(&sightings, "")));
    let on_pick = Rc::new(on_pick);
    let content_state = state.clone();
    let content: Rc<dyn Fn() -> AnyElement> = Rc::new(move || {
        let items = rows
            .borrow()
            .iter()
            .map(|&ix| {
                let sightings = sightings.clone();
                CommandItem::new()
                    .label(sightings[ix].variable.key.clone())
                    .child(move |_, cx| row(&sightings[ix], cx))
            })
            .collect::<Vec<_>>();
        let query_rows = rows.clone();
        let query_sightings = sightings.clone();
        let query_state = content_state.clone();
        let confirm_rows = rows.clone();
        let confirm_sightings = sightings.clone();
        let on_pick = on_pick.clone();
        picker_rows(
            Command::new(&content_state)
                .bordered(false)
                .filterable(false)
                .placeholder("Find a variable...")
                .max_h(rems(24.))
                .items(items)
                .empty(|_, _, cx| {
                    div()
                        .p_3()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("No variables by that name")
                })
                .on_query(move |query, window, cx| {
                    *query_rows.borrow_mut() = matching(&query_sightings, query);
                    OverlayRoot::refresh(cx);
                    let state = query_state.clone();
                    window.on_next_frame(move |window, cx| {
                        state.update(cx, |state, cx| state.set_selected_index(Some(IndexPath::new(0)), window, cx));
                    });
                })
                .on_confirm(move |index, window, cx| {
                    let Some(&ix) = confirm_rows.borrow().get(index.row) else {
                        return;
                    };
                    let spot = confirm_sightings[ix].spot.clone();
                    OverlayRoot::hide(cx, window, false);
                    let on_pick = on_pick.clone();
                    window.defer(cx, move |window, cx| on_pick(&spot, window, cx));
                }),
        )
        .into_any_element()
    });
    let autofocus: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
        state.update(cx, |state, cx| state.focus(window, cx));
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

fn row(sighting: &Sighting, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let icon = match sighting.spot {
        Spot::Workspace => IconName::BriefcaseBusiness,
        Spot::Folder(_) => IconName::Folder,
        Spot::Request(_) => IconName::File,
    };
    let place = match sighting.variable.environment.as_str() {
        "" => sighting.place.clone(),
        environment => format!("{} · {environment}", sighting.place),
    };
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .justify_between()
        .child(div().font_family(MONO_FONT).truncate().child(sighting.variable.key.clone()))
        .child(
            h_flex()
                .flex_none()
                .gap_1p5()
                .text_xs()
                .text_color(muted)
                .child(Icon::new(icon).xsmall())
                .child(place),
        )
        .into_any_element()
}
