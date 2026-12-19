use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::ResponsePanel;
use crate::http::sse::{self, SseEvent};
use crate::ui::{Spinner, segmented};

const SHOWN_EVENTS: usize = 2000;
const TIME_WIDTH: Rems = rems(4.5);
const NAME_WIDTH: Rems = rems(7.5);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum StreamView {
    #[default]
    Events,
    Raw,
}

#[derive(Clone, Default)]
pub struct Stream {
    pub events: Vec<SseEvent>,
    pub live: Option<(u16, String)>,
    pub view: StreamView,
    pub scroll: ScrollHandle,
}

impl ResponsePanel {
    pub fn stream_opened(&mut self, status_code: u16, status_text: String, cx: &mut Context<Self>) {
        self.stream.events.clear();
        self.stream.live = Some((status_code, status_text));
        self.data = None;
        self.show = true;
        cx.notify();
    }

    pub fn add_events(&mut self, events: Vec<SseEvent>, cx: &mut Context<Self>) {
        if self.stream.live.is_none() {
            return;
        }
        self.stream.events.extend(events);
        self.stream.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn finish_stream(&mut self, body: &str, content_type: &str, ended: std::time::Duration) {
        self.stream.live = None;
        if !sse::is_stream(content_type) {
            self.stream.events.clear();
            return;
        }
        let parsed = sse::parse_all(body);
        let heard = self.stream.events.len();
        self.stream.events.extend(parsed.into_iter().skip(heard).map(|event| SseEvent {
            at: ended,
            ..event
        }));
    }

    pub fn is_live(&self) -> bool {
        self.stream.live.is_some()
    }

    pub fn is_stream(&self) -> bool {
        self.is_live()
            || self
                .response_data()
                .is_some_and(|data| sse::is_stream(&data.body.content_type))
    }

    pub fn shows_events(&self) -> bool {
        self.is_stream() && self.stream.view == StreamView::Events
    }

    fn set_stream_view(&mut self, view: StreamView, cx: &mut Context<Self>) {
        self.stream.view = view;
        cx.notify();
    }

    pub(super) fn render_live_status(&self, cx: &App) -> Option<AnyElement> {
        let (code, text) = self.stream.live.as_ref()?;
        Some(
            h_flex()
                .gap_2()
                .items_center()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                .child(format!("{code} {text} · Streaming · {}", count(self.stream.events.len())))
                .into_any_element(),
        )
    }

    pub(super) fn render_stream_switch(&self, cx: &mut Context<Self>) -> Div {
        let panel = cx.entity().downgrade();
        let chosen = match self.stream.view {
            StreamView::Events => 0,
            StreamView::Raw => 1,
        };
        h_flex()
            .flex_none()
            .w_full()
            .px_3()
            .py_1p5()
            .gap_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(segmented(
                "stream-view",
                ["Events", "Raw"],
                chosen,
                move |ix, _, cx| {
                    let view = if ix == 0 { StreamView::Events } else { StreamView::Raw };
                    let _ = panel.update(cx, |panel, cx| panel.set_stream_view(view, cx));
                },
                cx,
            ))
            .when(!self.is_live(), |bar| {
                bar.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(count(self.stream.events.len())),
                )
            })
    }

    pub(super) fn render_stream_body(&self, raw: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let body = match (self.stream.view, self.is_live()) {
            (StreamView::Events, _) => self.render_events(cx),
            (StreamView::Raw, true) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("The raw text shows when the stream ends.")
                .into_any_element(),
            (StreamView::Raw, false) => raw,
        };
        v_flex()
            .size_full()
            .child(self.render_stream_switch(cx))
            .child(div().flex_1().min_h(px(0.)).child(body))
            .into_any_element()
    }

    fn render_events(&self, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, mono) = (
            theme.muted_foreground,
            theme.table_row_border,
            theme.mono_font_family.clone(),
        );
        let events = &self.stream.events;
        if events.is_empty() {
            let waiting = match self.is_live() {
                true => "Waiting for the first event…",
                false => "The stream ended without any events.",
            };
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(muted)
                .child(waiting)
                .into_any_element();
        }
        let skipped = events.len().saturating_sub(SHOWN_EVENTS);
        v_flex()
            .id("stream-events")
            .size_full()
            .track_scroll(&self.stream.scroll)
            .overflow_y_scroll()
            .when(skipped > 0, |list| {
                list.child(
                    div()
                        .px_3()
                        .py_1p5()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{} earlier events are in Raw.", skipped)),
                )
            })
            .children(events.iter().skip(skipped).map(|event| {
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1p5()
                    .gap_3()
                    .items_start()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_none()
                            .w(TIME_WIDTH)
                            .text_xs()
                            .text_color(muted)
                            .child(moment(event.at)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(NAME_WIDTH)
                            .min_w_0()
                            .text_xs()
                            .truncate()
                            .child(event.event.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_family(mono.clone())
                            .child(event.data.clone()),
                    )
            }))
            .vertical_scrollbar(&self.stream.scroll)
            .into_any_element()
    }
}

fn moment(at: std::time::Duration) -> String {
    format!("+{:.2}s", at.as_secs_f64())
}

fn count(events: usize) -> String {
    match events {
        1 => "1 event".into(),
        n => format!("{n} events"),
    }
}
