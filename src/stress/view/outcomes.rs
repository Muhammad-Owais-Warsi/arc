use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::charts::CHART_HEIGHT;
use super::{format, meter};
use crate::stress::model::StressTesting;
use crate::stress::report::{OutcomeGroup, share};

const BAR_HEIGHT: Rems = rems(0.1875);
const SHARE_WIDTH: Rems = rems(3.5);

impl StressTesting {
    pub(super) fn render_outcomes(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows: Vec<AnyElement> = self
            .report
            .outcomes
            .iter()
            .enumerate()
            .map(|(ix, group)| self.render_outcome(ix, group, cx).into_any_element())
            .collect();
        v_flex().w_full().min_h(CHART_HEIGHT).children(rows)
    }

    fn render_outcome(
        &self,
        ix: usize,
        group: &OutcomeGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let outcome = group.outcome;
        let color = match outcome.is_success() {
            true => theme.success,
            false => theme.danger,
        };
        let (hovered, chosen) = (theme.list_hover, theme.list_active);
        let part = share(group.count, self.report.summary.count);
        v_flex()
            .id(("stress-outcome", ix))
            .flex_none()
            .w_full()
            .gap_0p5()
            .px_2()
            .py_0p5()
            .cursor_pointer()
            .hover(|this| this.bg(hovered))
            .when(self.filter.outcome == Some(outcome), |this| this.bg(chosen))
            .child(
                h_flex()
                    .text_sm()
                    .child(div().flex_1().truncate().child(outcome.label()))
                    .child(format::count(group.count))
                    .child(
                        h_flex()
                            .w(SHARE_WIDTH)
                            .justify_end()
                            .text_color(theme.muted_foreground)
                            .child(format::percent(part)),
                    ),
            )
            .child(meter(part as f32 / 100., BAR_HEIGHT, color, chosen))
            .on_click(cx.listener(move |this, _, _, cx| this.narrow_to_outcome(outcome, cx)))
    }
}
