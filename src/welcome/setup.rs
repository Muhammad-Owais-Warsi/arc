use gpui_kit::component::button::Button;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::theme_preview::FamilyPreview;
use super::welcome::render_brand;
use crate::actions::arc::FinishSetup;
use crate::agent::StarterAgents;
use crate::settings::{AUTO_UPDATE_DESCRIPTION, AUTO_UPDATE_TITLE, AppSettings};
use crate::theme_choice::{self, Appearance, FAMILIES, Family};
use crate::toast::{ToastRoot, ToastVariant};
use crate::ui::{FormControl, filled, segmented};

pub const SETUP_CONTEXT: &str = "Setup";
const COLUMN_WIDTH: Rems = rems(52.);
const IMPORT_COLUMNS: usize = 3;
const IMPORT_SOURCES: [&str; 6] = [
    "Postman",
    "Bruno",
    "Insomnia",
    "Hoppscotch",
    "Thunder Client",
    "OpenAPI",
];

pub struct SetupPage {
    previews: Vec<FamilyPreview>,
    agents: Entity<StarterAgents>,
}

impl SetupPage {
    pub fn new(cx: &mut App) -> Self {
        let agents = cx.new(StarterAgents::new);
        Self {
            previews: FAMILIES
                .iter()
                .map(|family| FamilyPreview::of(family, cx))
                .collect(),
            agents,
        }
    }

    pub fn render(&self, window: &Window, cx: &App) -> Div {
        v_flex()
            .w_full()
            .max_w(COLUMN_WIDTH)
            .p_8()
            .gap_6()
            .child(render_header(window, cx))
            .child(divider(cx))
            .child(self.render_themes(cx))
            .child(self.agents.clone())
            .child(render_import(cx))
            .child(render_updates(cx))
    }

    fn render_themes(&self, cx: &App) -> Div {
        let appearance = Appearance::current(cx);
        let chosen = Family::current(cx).map(|family| family.name);
        let switch = segmented(
            "setup-appearance",
            Appearance::ALL.map(Appearance::label),
            Appearance::ALL
                .iter()
                .position(|each| *each == appearance)
                .unwrap_or_default(),
            |ix, _, cx| {
                let family = Family::current(cx).unwrap_or(&FAMILIES[0]);
                theme_choice::choose(family, Appearance::ALL[ix], cx);
            },
            cx,
        );
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().text_sm().child("Theme"))
                    .child(switch),
            )
            .child(
                h_flex().gap_4().items_start().children(
                    FAMILIES
                        .iter()
                        .zip(&self.previews)
                        .enumerate()
                        .map(|(ix, (family, preview))| {
                            render_theme(
                                ix,
                                family,
                                preview.render(appearance),
                                chosen == Some(family.name),
                                cx,
                            )
                        }),
                ),
            )
    }
}

fn render_theme(
    ix: usize,
    family: &'static Family,
    preview: Option<Div>,
    is_chosen: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .id(("setup-theme", ix))
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_1p5()
        .cursor_pointer()
        .child(
            div()
                .w_full()
                .p_0p5()
                .rounded_lg()
                .border_2()
                .border_color(if is_chosen {
                    theme.primary
                } else {
                    theme.transparent
                })
                .children(preview),
        )
        .child(
            div()
                .text_xs()
                .when(!is_chosen, |this| this.text_color(theme.muted_foreground))
                .child(family.name),
        )
        .on_click(move |_, _, cx| theme_choice::choose(family, Appearance::current(cx), cx))
}

fn render_header(window: &Window, cx: &App) -> Div {
    let shortcut = Kbd::binding_for_action(&FinishSetup, Some(SETUP_CONTEXT), window);
    h_flex().flex_wrap().justify_between().gap_4().child(render_brand(cx)).child(filled(
        Button::new("finish-setup")
            .form_control()
            .flex_none()
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child("Finish Setup")
                    .children(shortcut.map(|shortcut| {
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(shortcut.appearance(false))
                    })),
            )
            .on_click(|_, window, cx| window.dispatch_action(Box::new(FinishSetup), cx)),
        cx,
    ))
}

fn render_import(cx: &App) -> Div {
    let (border, hovered) = (cx.theme().border, cx.theme().list_hover);
    let rows = IMPORT_SOURCES.chunks(IMPORT_COLUMNS).enumerate();
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .child(div().text_sm().child("Import Collections"))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Bring your requests over from another API client"),
                ),
        )
        .child(
            v_flex()
                .rounded_md()
                .border_1()
                .border_color(border)
                .overflow_hidden()
                .children(rows.map(|(row, sources)| {
                    h_flex()
                        .when(row > 0, |this| this.border_t_1().border_color(border))
                        .children(sources.iter().enumerate().map(|(column, source)| {
                            h_flex()
                                .id(*source)
                                .flex_1()
                                .min_w_0()
                                .justify_center()
                                .py_1p5()
                                .text_xs()
                                .cursor_pointer()
                                .when(column > 0, |this| this.border_l_1().border_color(border))
                                .hover(|this| this.bg(hovered))
                                .child(*source)
                                .on_click(|_, window, cx| announce_import(source, window, cx))
                        }))
                })),
        )
}

fn render_updates(cx: &App) -> Div {
    h_flex()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .child(div().text_sm().child(AUTO_UPDATE_TITLE))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(AUTO_UPDATE_DESCRIPTION),
                ),
        )
        .child(
            Switch::new("setup-auto-update")
                .checked(AppSettings::global(cx).auto_update)
                .on_click(|is_on, window, cx| {
                    AppSettings::global_mut(cx).auto_update = *is_on;
                    AppSettings::save(cx);
                    window.refresh();
                }),
        )
}

fn announce_import(source: &str, window: &mut Window, cx: &mut App) {
    match source {
        "Postman" => return window.dispatch_action(Box::new(crate::actions::arc::ImportPostman), cx),
        "OpenAPI" => return window.dispatch_action(Box::new(crate::actions::arc::ImportOpenApi), cx),
        "Bruno" => return window.dispatch_action(Box::new(crate::actions::arc::ImportBruno), cx),
        _ => {}
    }
    let message = format!("Importing from {source} isn't ready yet");
    ToastRoot::show(cx, ToastVariant::Info, message.into());
}

pub(super) fn divider(cx: &App) -> Div {
    div().w_full().h_px().bg(cx.theme().border)
}
