use std::time::Duration;

use gpui_kit::component::ThemeStyled as _;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::var_card::VarCard;

const OPEN_DELAY: Duration = Duration::from_millis(400);
const CLOSE_DELAY: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Hover {
    open: bool,
    over_token: bool,
    over_card: bool,
    card: Option<Entity<VarCard>>,
    timer: Option<Task<()>>,
}

impl Hover {
    fn token_hovered(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.over_token = hovered;
        self.settle(window, cx);
    }

    fn card_hovered(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.over_card = hovered;
        self.settle(window, cx);
    }

    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.over_token || self.over_card;
        if wanted == self.open {
            self.timer = None;
            return;
        }
        let delay = if wanted { OPEN_DELAY } else { CLOSE_DELAY };
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |hover, window, cx| {
                let wanted = hover.over_token || hover.over_card;
                if wanted || !hover.editing(window, cx) {
                    hover.set_open(wanted, cx);
                }
            });
        }));
    }

    fn editing(&self, window: &Window, cx: &App) -> bool {
        self.card
            .as_ref()
            .is_some_and(|card| card.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.timer = None;
        if self.open != open {
            self.open = open;
            cx.notify();
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.over_token = false;
        self.over_card = false;
        self.set_open(false, cx);
    }
}

#[derive(IntoElement)]
pub struct TokenHover {
    id: ElementId,
    name: SharedString,
    token: AnyElement,
}

impl TokenHover {
    pub fn new(id: impl Into<ElementId>, name: SharedString, token: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            name,
            token: token.into_any_element(),
        }
    }
}

impl RenderOnce for TokenHover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover = window.use_keyed_state(self.id.clone(), cx, |_, _| Hover::default());
        let open = hover.read(cx).open;
        let trigger = div()
            .id("token")
            .flex()
            .child(self.token)
            .on_hover(window.listener_for(&hover, |hover, hovered, window, cx| {
                hover.token_hovered(*hovered, window, cx)
            }));
        let card = open.then(|| {
            let name = self.name.clone();
            let key = ElementId::Name(format!("var-card-{name}").into());
            let card = window.use_keyed_state(key, cx, |window, cx| VarCard::new(name, window, cx));
            hover.update(cx, |hover, _| hover.card = Some(card.clone()));
            card
        });
        div().relative().flex().child(trigger).when_some(card, |this, card| {
            this.child(
                div().absolute().top_full().left_0().child(
                    deferred(
                        anchored().snap_to_window_with_margin(px(8.)).child(
                            div()
                                .id("var-card")
                                .occlude()
                                .mt_1()
                                .popover_style(cx)
                                .on_hover(window.listener_for(&hover, |hover, hovered, window, cx| {
                                    hover.card_hovered(*hovered, window, cx)
                                }))
                                .on_mouse_down_out(window.listener_for(&hover, |hover, _, _, cx| hover.close(cx)))
                                .on_key_down(window.listener_for(&hover, |hover, event: &KeyDownEvent, _, cx| {
                                    if event.keystroke.key == "escape" {
                                        hover.close(cx);
                                    }
                                }))
                                .child(card),
                        ),
                    )
                    .with_priority(1),
                ),
            )
        })
    }
}
