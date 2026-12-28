use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;

use super::model::WorkspacePage;
use crate::theme::UI_FONT;
use crate::ui::{GhostButton, IconName};

const NOTE: &str = "Every request in the workspace can use these. Folders and requests that set the same name win over these.";

impl Render for WorkspacePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .child(Icon::new(IconName::BriefcaseBusiness).small().text_color(muted))
                            .child("Workspace Variables")
                            .child(div().flex_1())
                            .child(
                                Button::new("add-workspace-variable")
                                    .small()
                                    .label("Add Variable")
                                    .icon(IconName::Plus)
                                    .ghost_on_panel(cx)
                                    .on_click(cx.listener(|page, _, window, cx| page.add_variable(window, cx))),
                            ),
                    )
                    .child(div().text_xs().text_color(muted).child(NOTE)),
            )
            .child(div().flex_1().min_h(px(0.)).child(self.variables.clone()))
    }
}
