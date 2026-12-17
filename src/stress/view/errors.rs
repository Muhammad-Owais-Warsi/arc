use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::format;
use crate::stress::model::StressTesting;
use crate::stress::report::{OutcomeGroup, share};

impl StressTesting {
    pub(super) fn render_errors(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let groups: Vec<AnyElement> = self
            .report
            .outcomes
            .iter()
            .filter(|group| !group.outcome.is_success())
            .enumerate()
            .map(|(ix, group)| self.render_error(ix, group, cx).into_any_element())
            .collect();
        let list = v_flex().id("stress-errors").flex_1().min_w_0();
        if groups.is_empty() {
            return list
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("No request has failed");
        }
        list.overflow_y_scroll()
            .track_scroll(&self.errors_scroll)
            .children(groups)
    }

    fn render_error(
        &self,
        ix: usize,
        group: &OutcomeGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (hovered, muted) = (theme.list_hover, theme.muted_foreground);
        let outcome = group.outcome;
        let reason = format!("{}: {}", outcome.label(), format::count(group.count));
        let when = format!(
            "{} of all requests, between {:.1}s and {:.1}s",
            format::percent(share(group.count, self.report.summary.count)),
            group.first_at,
            group.last_at
        );
        let example = group.example.lines().last().unwrap_or_default().to_string();
        v_flex()
            .id(("stress-error", ix))
            .flex_none()
            .w_full()
            .gap_1()
            .px_4()
            .py_2()
            .text_sm()
            .border_b_1()
            .border_color(theme.table_row_border)
            .cursor_pointer()
            .hover(|this| this.bg(hovered))
            .child(
                h_flex()
                    .gap_3()
                    .child(div().text_color(theme.danger).child(reason))
                    .child(div().text_color(muted).child(when)),
            )
            .child(div().truncate().text_color(muted).child(example))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter.outcome = None;
                this.narrow_to_outcome(outcome, cx);
            }))
    }
}
