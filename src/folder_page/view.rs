use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::model::FolderPage;
use crate::theme::UI_FONT;
use crate::ui::{GhostButton, IconName};

const TABS: [&str; 2] = ["Authorization", "Variables"];
const VARIABLES_TAB: usize = 1;
const AUTH_NOTE: &str = "Requests in this folder that use Inherit from Folder get this auth.";
const VARIABLES_NOTE: &str =
    "Requests in this folder can use these. A request's own variables win over these, and these win over folders above and the workspace.";

impl Render for FolderPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let page = cx.entity().downgrade();
        let on_variables = self.tab == VARIABLES_TAB;
        let note = if on_variables { VARIABLES_NOTE } else { AUTH_NOTE };
        let variables = self.variables.clone();
        let tabs = crate::ui::tab_strip(
            "folder-tabs",
            TABS,
            self.tab,
            move |ix, _, cx| {
                let _ = page.update(cx, |page, cx| page.select_tab(ix, cx));
            },
            window,
            cx,
        )
        .when(on_variables, |tabs| {
            tabs.child(
                div().ml_auto().flex().items_center().child(
                    Button::new("add-variable")
                        .small()
                        .label("Add Variable")
                        .icon(IconName::Plus)
                        .ghost_on_panel(cx)
                        .on_click(move |_, window, cx| {
                            variables.update(cx, |table, cx| table.add_row(window, cx));
                        }),
                ),
            )
        });
        let content: AnyView = if on_variables {
            self.variables.clone().into()
        } else {
            self.auth.clone().into()
        };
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
                            .child(Icon::new(IconName::Folder).small().text_color(muted))
                            .child(self.name.clone()),
                    )
                    .child(div().text_xs().text_color(muted).child(note)),
            )
            .child(tabs)
            .child(div().flex_1().min_h(px(0.)).child(content))
    }
}
