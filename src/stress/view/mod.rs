mod charts;
mod detail;
mod errors;
mod joined_scroll;
mod outcomes;
mod past;
mod requests;
mod run_bar;
mod summary;

use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::actions::{CopySummary, ExportCsv, ExportHtml, ExportJson};
use super::export::Format;
use super::format;
use super::model::{Progress, StressTesting};

impl StressTesting {
    fn render_invitation(&self, cx: &App) -> impl IntoElement + use<> {
        let plan = self.planned(cx);
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_1()
            .text_sm()
            .child(format!(
                "{} requests, {} a second for {} seconds",
                format::count(plan.total()),
                plan.rate,
                plan.seconds
            ))
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child("Press Start to send them and see how the server copes"),
            )
    }

    fn render_results(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("stress-results")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll)
            .child(
                v_flex()
                    .w_full()
                    .min_h_full()
                    .child(self.render_summary(cx))
                    .child(self.render_charts(window, cx))
                    .child(self.render_listing(cx)),
            )
    }
}

impl Render for StressTesting {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = v_flex()
            .key_context("StressTest")
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(|this, _: &CopySummary, _, cx| this.export(Format::Summary, cx)))
            .on_action(cx.listener(|this, _: &ExportHtml, _, cx| this.export(Format::Html, cx)))
            .on_action(cx.listener(|this, _: &ExportJson, _, cx| this.export(Format::Json, cx)))
            .on_action(cx.listener(|this, _: &ExportCsv, _, cx| this.export(Format::Csv, cx)))
            .size_full()
            .bg(cx.theme().background)
            .child(self.render_run_bar(window, cx))
            .children(self.render_past_bar(cx));
        match self.progress {
            Progress::Unstarted => page.child(self.render_invitation(cx)),
            _ => page.child(self.render_results(window, cx)),
        }
    }
}

fn caption(label: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(label.into())
}

fn meter(share: f32, height: Rems, color: Hsla, track: Hsla) -> Div {
    div()
        .w_full()
        .h(height)
        .bg(track)
        .child(div().h_full().w(relative(share.clamp(0., 1.))).bg(color))
}
