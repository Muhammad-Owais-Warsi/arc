mod approval_card;
mod composer;
mod header;
mod messages;
pub mod parts;
mod queue;

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::panel_model::AgentPanel;
use crate::actions::agent::NewThread;
use crate::theme::UI_FONT;
use crate::ui::tokens::Tokens;

impl Render for AgentPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let blank = self.thread().is_empty() && !self.is_loading();
        v_flex()
            .size_full()
            .key_context("AgentPanel")
            .on_action(cx.listener(|this, _: &NewThread, window, cx| {
                this.new_thread(window, cx);
            }))
            .bg(tokens.surface_background)
            .text_color(tokens.text)
            .font_family(UI_FONT)
            .child(self.render_header(cx))
            .when(!blank, |this| this.child(self.render_thread(window, cx)))
            .when(self.has_activity(), |this| {
                this.child(self.render_activity(cx))
            })
            .child(self.render_composer(blank, cx))
    }
}
