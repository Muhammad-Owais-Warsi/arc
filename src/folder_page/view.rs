use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::model::FolderPage;
use crate::theme::UI_FONT;
use crate::ui::IconName;

const DESCRIPTION: &str = "Requests in this folder that use Inherit from Folder get this auth.";

impl Render for FolderPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .track_focus(&self.focus_handle(cx))
            .font_family(UI_FONT)
            .size_full()
            .min_h(px(0.))
            .child(
                v_flex()
                    .flex_none()
                    .px_3()
                    .pt_3()
                    .pb_2()
                    .gap_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .child(Icon::new(IconName::Folder).small().text_color(muted))
                            .child(self.name.clone())
                            .child(div().text_color(muted).child("· Authorization")),
                    )
                    .child(div().text_xs().text_color(muted).child(DESCRIPTION)),
            )
            .child(div().flex_1().min_h(px(0.)).child(self.auth.clone()))
    }
}
