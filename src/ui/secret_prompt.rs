use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::*;

use super::{FormControl, GhostButton};
use crate::overlay::shell::OverlayPosition;
use crate::overlay::{OverlayRequest, OverlayRoot};

const WIDTH: Rems = rems(24.);

pub struct SecretQuestion {
    pub title: SharedString,
    pub label: SharedString,
    pub note: SharedString,
    pub hidden: bool,
}

type Reply = Rc<RefCell<Option<Box<dyn FnOnce(Option<String>)>>>>;

struct SecretPrompt {
    question: SecretQuestion,
    input: Entity<InputState>,
    reply: Reply,
}

pub fn ask_secret(
    question: SecretQuestion,
    window: &mut Window,
    cx: &mut App,
    reply: impl FnOnce(Option<String>) + 'static,
) {
    let reply: Reply = Rc::new(RefCell::new(Some(Box::new(reply))));
    let prompt = cx.new(|cx| SecretPrompt::new(question, reply.clone(), window, cx));
    let input = prompt.read(cx).input.clone();
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content: Rc::new(move || prompt.clone().into_any_element()),
            on_cancel: Some(Rc::new(move |_, _| send(&reply, None))),
            autofocus: Some(Rc::new(move |window, cx| {
                input.update(cx, |input, cx| input.focus(window, cx));
            })),
            width: WIDTH,
            backdrop_closable: false,
            position: OverlayPosition::Center,
        },
    );
}

fn send(reply: &Reply, answer: Option<String>) {
    if let Some(reply) = reply.borrow_mut().take() {
        reply(answer);
    }
}

impl SecretPrompt {
    fn new(question: SecretQuestion, reply: Reply, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hidden = question.hidden;
        let input = cx.new(|cx| InputState::new(window, cx).masked(hidden));
        cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.confirm(window, cx);
            }
        })
        .detach();
        Self { question, input, reply }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = self.input.read(cx).value().to_string();
        send(&self.reply, Some(answer));
        OverlayRoot::hide(cx, window, false);
    }
}

impl Render for SecretPrompt {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child(self.question.title.clone())
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().text_color(theme.muted_foreground).child(self.question.label.clone()))
                            .child(Input::new(&self.input).form_control()),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(self.question.note.clone())),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("secret-cancel")
                            .ghost_on_panel(cx)
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| OverlayRoot::hide(cx, window, true)),
                    )
                    .child(
                        Button::new("secret-confirm")
                            .primary()
                            .small()
                            .label("Continue")
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}
