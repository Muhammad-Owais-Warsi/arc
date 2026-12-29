use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable as _, Icon, Selectable as _, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::response::history::when;
use crate::stress::model::{StressTesting, run_label};
use crate::ui::{IconName, MenuButton, MenuItem};

impl StressTesting {
    pub(super) fn render_history_menu(&self, cx: &mut Context<Self>) -> MenuButton {
        let page = cx.entity().downgrade();
        let runs = self.history().to_vec();
        let shown = self
            .viewing()
            .filter(|_| self.baseline().is_none())
            .map(|run| run.id)
            .or(runs.first().map(|run| run.id));
        let trigger = Button::new("stress-history")
            .ghost()
            .small()
            .icon(IconName::History)
            .tooltip("Stress Test History")
            .disabled(self.is_running());
        MenuButton::new("stress-history-menu", trigger, Anchor::TopRight, move |mut menu, _, _| {
            menu = menu.heading("Stress Test History");
            if runs.is_empty() {
                return menu.item(MenuItem::new("Runs you finish are kept here", |_, _| {}).disabled(true));
            }
            for run in runs.clone() {
                let page = page.clone();
                let checked = Some(run.id) == shown;
                menu = menu.item(
                    MenuItem::new(run_label(&run), move |_, cx| {
                        let run = run.clone();
                        let _ = page.update(cx, |page, cx| page.show_past(run, cx));
                    })
                    .checked(checked),
                );
            }
            let page = page.clone();
            menu.footer().separator().item(
                MenuItem::new("Clear History", move |_, cx| {
                    let _ = page.update(cx, |page, cx| page.clear_history(cx));
                })
                .icon(IconName::Trash),
            )
        })
    }

    pub(super) fn render_past_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let run = self.viewing()?;
        let comparing = self.baseline().is_some();
        let mut note = match comparing {
            true => format!("Latest run compared with the run from {}", when(run.started_at)),
            false => format!("From {}", when(run.started_at)),
        };
        if !run.environment.is_empty() {
            note.push_str(&format!(" in {}", run.environment));
        }
        if run.cut {
            note.push_str(", some error details cut short");
        }
        let muted = cx.theme().muted_foreground;
        Some(
            h_flex()
                .w_full()
                .flex_none()
                .px_4()
                .py_1()
                .gap_2()
                .items_center()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().tokens.tab_bar)
                .child(Icon::new(IconName::History).xsmall().text_color(muted))
                .child(div().flex_1().min_w_0().text_xs().text_color(muted).child(note))
                .child(
                    Button::new("stress-compare")
                        .ghost()
                        .xsmall()
                        .label(if comparing { "Hide Comparison" } else { "Compare with Latest" })
                        .selected(comparing)
                        .on_click(cx.listener(|page, _, _, cx| page.toggle_compare(cx))),
                )
                .child(
                    Button::new("stress-latest")
                        .ghost()
                        .xsmall()
                        .label("Back to Latest")
                        .on_click(cx.listener(|page, _, _, cx| page.back_to_latest(cx))),
                )
                .into_any_element(),
        )
    }
}
