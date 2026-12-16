mod approval_card;
mod composer;
mod header;
mod messages;
pub mod parts;
mod queue;
mod setup_screen;

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::panel_model::AgentPanel;
use super::store::Setup;
use crate::actions::agent::NewThread;
use crate::ui::tokens::Tokens;

const PANEL_CONTEXT: &str = "AgentPanel";

impl Render for AgentPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::of(cx);
        let blank = self.thread().is_empty() && !self.is_loading();
        let panel = v_flex()
            .size_full()
            .key_context(PANEL_CONTEXT)
            .on_action(cx.listener(|this, _: &NewThread, window, cx| {
                this.new_default_thread(window, cx);
            }))
            .bg(tokens.surface_background)
            .text_color(tokens.text)
            .child(self.render_header(cx));
        if *self.setup() != Setup::Ready {
            return panel.child(self.render_setup(cx));
        }
        let trouble = self.trouble().cloned();
        let unattended = self.unattended_setting().map(str::to_string);
        panel
            .when(!blank, |this| this.child(self.render_thread(window, cx)))
            .when(self.has_activity(), |this| {
                this.child(self.render_activity(cx))
            })
            .children(unattended.map(|setting| self.render_unattended(&setting, blank, cx)))
            .children(trouble.map(|trouble| self.render_trouble(&trouble, blank, cx)))
            .child(self.render_composer(blank, cx))
    }
}
