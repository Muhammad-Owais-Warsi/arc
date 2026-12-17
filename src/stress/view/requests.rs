use std::ops::Range;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::charts::span_label;
use super::format;
use super::joined_scroll::joined_scroll;
use crate::response::ResponsePanel;
use crate::stress::model::{Listing, StressTesting};
use crate::stress::rows::{Column, Filter};
use crate::stress::sample::Sample;
use crate::ui::{GhostButton, IconName, segmented};

const LISTING_HEIGHT: Rems = rems(24.);

impl StressTesting {
    pub(super) fn render_listing(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let list = match self.listing {
            Listing::Errors => self.render_errors(cx).into_any_element(),
            _ => self.render_requests(cx).into_any_element(),
        };
        let detail = self
            .inspected_sample()
            .map(|sample| self.render_detail(sample, cx))
            .map(|detail| joined_scroll(&self.page_scroll, &self.detail_scroll, detail));
        let list_scroll = match self.listing {
            Listing::Errors => self.errors_scroll.clone(),
            _ => self.list_scroll.0.borrow().base_handle.clone(),
        };
        v_flex()
            .flex_1()
            .w_full()
            .h(LISTING_HEIGHT)
            .min_h(LISTING_HEIGHT)
            .child(self.render_listing_bar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        joined_scroll(&self.page_scroll, &list_scroll, list)
                            .flex_1()
                            .min_w_0(),
                    )
                    .children(detail),
            )
    }

    fn render_listing_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.weak_entity();
        let chosen = Listing::ALL
            .iter()
            .position(|listing| *listing == self.listing)
            .unwrap_or_default();
        let is_narrowed = self.listing != Listing::Errors && self.rows.len() != self.samples.len();
        let shown = is_narrowed.then(|| {
            let (rows, all) = (self.rows.len(), self.samples.len());
            format!("{} of {}", format::count(rows), format::count(all))
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .w_full()
            .gap_3()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(segmented(
                "stress-listing",
                Listing::ALL.map(Listing::label),
                chosen,
                move |ix, _, cx| {
                    let _ = this.update(cx, |this, cx| this.show(Listing::ALL[ix], cx));
                },
                cx,
            ))
            .children(
                self.filter_labels()
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (label, without))| {
                        let clear = Button::new(("stress-filter", ix))
                            .ghost_on_panel(cx)
                            .xsmall()
                            .icon(IconName::X)
                            .accessibility_label(format!("Clear {label}"))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.narrow(without.clone(), cx)),
                            );
                        filter_chip(label, clear, cx)
                    }),
            )
            .children(shown.map(|shown| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(shown)
            }))
    }

    fn filter_labels(&self) -> Vec<(String, Filter)> {
        let all = self.filter.clone();
        let sent = all.sent.map(|span| {
            let to = span.to.map(format::moment).unwrap_or_default();
            let label = format!("Sent {} to {to}", format::moment(span.from));
            (
                label,
                Filter {
                    sent: None,
                    ..all.clone()
                },
            )
        });
        let time = all.time.map(|span| {
            (
                span_label(&span),
                Filter {
                    time: None,
                    ..all.clone()
                },
            )
        });
        let outcome = all.outcome.map(|outcome| {
            (
                outcome.label(),
                Filter {
                    outcome: None,
                    ..all.clone()
                },
            )
        });
        [sent, time, outcome].into_iter().flatten().collect()
    }

    fn render_requests(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let columns: Vec<AnyElement> = Column::ALL
            .into_iter()
            .map(|column| self.render_column(column, cx).into_any_element())
            .collect();
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                h_flex()
                    .flex_none()
                    .h_8()
                    .w_full()
                    .bg(cx.theme().table_head)
                    .text_color(cx.theme().table_head_foreground)
                    .border_b_1()
                    .border_color(cx.theme().table_row_border)
                    .children(columns),
            )
            .child(
                uniform_list(
                    "stress-requests",
                    self.rows.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range
                            .filter_map(|ix| this.samples.get(*this.rows.get(ix)?))
                            .map(|sample| this.render_row(sample, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.list_scroll)
                .flex_1()
                .w_full(),
            )
    }

    fn render_column(&self, column: Column, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hovered = cx.theme().list_hover;
        let arrow = match self.sort.descending {
            true => IconName::ArrowDown,
            false => IconName::ArrowUp,
        };
        let is_sorted = self.sort.column == column;
        table_cell(column)
            .id(column.label())
            .h_full()
            .gap_1()
            .text_sm()
            .cursor_pointer()
            .hover(|this| this.bg(hovered))
            .child(column.label())
            .when(is_sorted, |this| this.child(Icon::new(arrow).xsmall()))
            .on_click(cx.listener(move |this, _, _, cx| this.sort_by(column, cx)))
    }

    fn render_row(&self, sample: &Sample, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let number = sample.number;
        let is_inspected = self.inspected == Some(number);
        let (hovered, chosen) = (theme.list_hover, theme.list_active);
        let cells = Column::ALL.map(|column| {
            let color = match column {
                Column::Number | Column::Sent => theme.muted_foreground,
                Column::Outcome if !sample.outcome.is_success() => theme.danger,
                _ => theme.foreground,
            };
            table_cell(column)
                .text_color(color)
                .child(div().truncate().child(cell_text(column, sample)))
        });
        h_flex()
            .id(("stress-row", number))
            .w_full()
            .h_8()
            .text_sm()
            .border_b_1()
            .border_color(theme.table_row_border)
            .cursor_pointer()
            .hover(|this| this.bg(hovered))
            .when(is_inspected, |this| this.bg(chosen))
            .children(cells)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.inspect((!is_inspected).then_some(number), cx);
            }))
    }
}

fn filter_chip(label: String, clear: Button, cx: &App) -> Div {
    h_flex()
        .gap_1()
        .pl_2()
        .pr_0p5()
        .py_0p5()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .text_sm()
        .child(label)
        .child(clear)
}

fn table_cell(column: Column) -> Div {
    let cell = h_flex().min_w_0().px_3();
    match column {
        Column::Number => cell.flex_none().pl_4().w(rems(4.5)),
        Column::Outcome => cell.flex_grow(2.).flex_basis(rems(9.)),
        Column::Download | Column::Size => cell.flex_grow(1.).flex_basis(rems(6.5)),
        _ => cell.flex_grow(1.).flex_basis(rems(5.5)),
    }
}

fn cell_text(column: Column, sample: &Sample) -> String {
    match column {
        Column::Number => sample.number.to_string(),
        Column::Sent => format!("{:.2}s", sample.sent_at),
        Column::Outcome => sample.outcome.label(),
        Column::Wait => format::time(sample.wait_ms),
        Column::Download => format::time(sample.download_ms),
        Column::Total => format::time(sample.total_ms()),
        Column::Size => ResponsePanel::format_size(sample.size),
    }
}
