use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState, NumberInput};
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{caption, meter};
use crate::stress::model::StressTesting;
use crate::stress::actions::{CopySummary, ExportCsv, ExportHtml, ExportJson};
use crate::stress::export::Format;
use crate::ui::{IconName, Menu, MenuButton, MenuItem, method_tag};

const COUNTER_WIDTH: Rems = rems(7.);
const PROGRESS_HEIGHT: Rems = rems(0.125);

impl StressTesting {
    pub(super) fn render_run_bar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let request = self.request(cx);
        let url = self.url_input(&request.url, window, cx).clone();
        let button = Button::new("stress-run").small().rounded_r_none();
        let button = if self.is_running() {
            button.danger().icon(IconName::Stop).label("Stop")
        } else {
            button.primary().icon(IconName::Send).label("Start")
        };
        let progress = match self.is_running() {
            true => self.elapsed.as_secs_f64() / self.plan.seconds as f64,
            false => 0.,
        };
        v_flex()
            .flex_none()
            .w_full()
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(rems(14.))
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(
                                Input::new(&url)
                                    .small()
                                    .disabled(true)
                                    .prefix(method_tag(&request.method)),
                            ),
                    )
                    .child(counter("Per second", self.rate_input(), cx))
                    .child(counter("Seconds", self.seconds_input(), cx))
                    .when(self.keeps_history(cx), |bar| bar.child(self.render_history_menu(cx)))
                    .child(
                        h_flex()
                            .child(button.on_click(cx.listener(|this, _, _, cx| this.toggle(cx))))
                            .child(self.render_export_menu(cx)),
                    ),
            )
            .child(meter(
                progress as f32,
                PROGRESS_HEIGHT,
                cx.theme().primary,
                cx.theme().border,
            ))
    }
}

impl StressTesting {
    fn render_export_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let running = self.is_running();
        let ready = self.can_export();
        let page = cx.entity().downgrade();
        MenuButton::new(
            "stress-export",
            Button::new("stress-export-trigger")
                .small()
                .rounded_l_none()
                .border_l_1()
                .border_color(cx.theme().primary_foreground.opacity(0.25))
                .px_1p5()
                .when(running, |this| this.danger())
                .when(!running, |this| this.primary().bg(cx.theme().primary))
                .icon(IconName::ChevronDown)
                .tooltip("Export Results"),
            Anchor::TopRight,
            move |menu: Menu, _, _| {
                let item = |label: &'static str, format: Format, action: Box<dyn Action>| {
                    let page = page.clone();
                    MenuItem::new(label, move |_, cx| {
                        let _ = page.update(cx, |page, cx| page.export(format, cx));
                    })
                    .shortcut(action)
                    .disabled(!ready)
                };
                menu.shortcuts_in("StressTest")
                    .item(item("Copy Summary", Format::Summary, Box::new(CopySummary)))
                    .separator()
                    .item(item("Export HTML Report…", Format::Html, Box::new(ExportHtml)))
                    .item(item("Export JSON…", Format::Json, Box::new(ExportJson)))
                    .item(item("Export CSV…", Format::Csv, Box::new(ExportCsv)))
            },
        )
    }
}

fn counter(label: &'static str, input: &Entity<InputState>, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .flex_none()
        .gap_2()
        .child(caption(label, cx))
        .child(NumberInput::new(input).small().w(COUNTER_WIDTH))
}
