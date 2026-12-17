use gpui_kit::component::button::Button;
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::progress::{Installing, Stage};
use super::registry::Source;
use super::store::{AgentStore, Setup, is_added};
use super::view::parts::tinted;
use crate::ui::{GhostButton, IconName};

const ACTION_HEIGHT: Rems = rems(1.75);
const ACTION_TEXT: Rems = rems(0.65);
const NAME_TEXT: Rems = rems(0.7);

struct Starter {
    id: &'static str,
    name: &'static str,
}

const STARTERS: [Starter; 4] = [
    Starter { id: "claude-acp", name: "Claude Agent" },
    Starter { id: "codex-acp", name: "Codex" },
    Starter { id: "github-copilot-cli", name: "GitHub Copilot" },
    Starter { id: "cursor", name: "Cursor" },
];

pub struct StarterAgents {
    store: Entity<AgentStore>,
}

impl StarterAgents {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = AgentStore::global(cx);
        store.update(cx, |store, cx| {
            store.recheck(cx);
            store.refresh_if_stale(cx);
        });
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self { store }
    }

    fn setup(&self, starter: &Starter, cx: &App) -> Setup {
        if is_added(starter.id, cx) {
            self.store.read(cx).setup(starter.id, cx)
        } else {
            Setup::Missing
        }
    }

    fn is_supported(&self, starter: &Starter, cx: &App) -> bool {
        let listings = self.store.read(cx).listings();
        let listing = listings.iter().find(|listing| listing.id == starter.id);
        !listing.is_some_and(|listing| matches!(listing.source, Source::Unavailable(_)))
    }

    fn render_heading(&self, cx: &App) -> Div {
        v_flex()
            .child(div().text_sm().child("Agent Setup"))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Install your favorite agents and start your first thread."),
            )
    }

    fn render_tile(&self, starter: &Starter, cx: &Context<Self>) -> Div {
        let border = cx.theme().border;
        v_flex()
            .flex_1()
            .min_w_0()
            .rounded_md()
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .child(
                h_flex()
                    .justify_center()
                    .gap_1()
                    .px_0p5()
                    .py_1p5()
                    .text_size(NAME_TEXT)
                    .child(
                        self.store
                            .read(cx)
                            .icon(starter.id)
                            .xsmall()
                            .flex_none()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(div().min_w_0().truncate().child(starter.name)),
            )
            .child(
                h_flex()
                    .h(ACTION_HEIGHT)
                    .justify_center()
                    .border_t_1()
                    .border_color(border)
                    .child(self.render_action(starter, cx)),
            )
    }

    fn render_action(&self, starter: &Starter, cx: &Context<Self>) -> AnyElement {
        let id = starter.id;
        let action = Button::new(id)
            .ghost_on_panel(cx)
            .small()
            .size_full()
            .rounded(px(0.));
        match self.setup(starter, cx) {
            Setup::Ready => tinted(IconName::Check, cx.theme().success)
                .small()
                .into_any_element(),
            Setup::Installing(installing) => action
                .disabled(installing.stage == Stage::Stopping)
                .child(render_progress(id, &installing, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.update(cx, |store, cx| store.cancel(id, cx));
                }))
                .into_any_element(),
            setup => {
                let label = match setup {
                    Setup::Failed(_) => "Try Again",
                    _ => "Install",
                };
                action
                    .child(div().text_size(ACTION_TEXT).child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.update(cx, |store, cx| store.install(id, cx));
                    }))
                    .into_any_element()
            }
        }
    }

    fn render_failures(&self, cx: &App) -> Vec<Div> {
        STARTERS
            .iter()
            .filter_map(|starter| match self.setup(starter, cx) {
                Setup::Failed(reason) => Some(
                    h_flex()
                        .items_start()
                        .gap_1p5()
                        .text_xs()
                        .child(
                            Icon::new(IconName::CircleAlert)
                                .xsmall()
                                .flex_none()
                                .mt_0p5()
                                .text_color(cx.theme().danger),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("Couldn't install {}. {reason}", starter.name)),
                        ),
                ),
                _ => None,
            })
            .collect()
    }
}

fn render_progress(id: &'static str, installing: &Installing, cx: &App) -> Div {
    let label = match installing.stage {
        Stage::Stopping => "Stopping…",
        _ => "Cancel",
    };
    h_flex()
        .gap_1p5()
        .text_size(ACTION_TEXT)
        .when_some(installing.stage.percent(), |this, percent| {
            this.child(
                ProgressCircle::new(SharedString::from(format!("starter-progress-{id}")))
                    .xsmall()
                    .color(cx.theme().primary)
                    .value(percent)
                    .accessibility_label("Install progress"),
            )
        })
        .child(label)
}

impl Render for StarterAgents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles = STARTERS
            .iter()
            .filter(|starter| self.is_supported(starter, cx))
            .map(|starter| self.render_tile(starter, cx));
        v_flex()
            .gap_3()
            .child(self.render_heading(cx))
            .child(h_flex().gap_2().children(tiles))
            .children(self.render_failures(cx))
    }
}
