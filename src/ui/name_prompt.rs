use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{FormControl, GhostButton};
use crate::overlay::shell::OverlayPosition;
use crate::overlay::{OverlayRequest, OverlayRoot};

const WIDTH: Rems = rems(24.);

type Submit = Rc<dyn Fn(&str, &mut Window, &mut App) -> Result<(), String>>;

pub struct NameQuestion {
    pub title: &'static str,
    pub note: SharedString,
    pub placeholder: &'static str,
    pub confirm_label: &'static str,
}

struct NamePrompt {
    question: NameQuestion,
    input: Entity<InputState>,
    problem: Option<SharedString>,
    submit: Submit,
}

pub fn ask_name(
    question: NameQuestion,
    window: &mut Window,
    cx: &mut App,
    submit: impl Fn(&str, &mut Window, &mut App) -> Result<(), String> + 'static,
) {
    let prompt = cx.new(|cx| NamePrompt::new(question, Rc::new(submit), window, cx));
    let input = prompt.read(cx).input.clone();
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content: Rc::new(move || prompt.clone().into_any_element()),
            on_cancel: None,
            autofocus: Some(Rc::new(move |window, cx| {
                input.update(cx, |input, cx| input.focus(window, cx));
            })),
            width: WIDTH,
            backdrop_closable: true,
            position: OverlayPosition::Center,
        },
    );
}

impl NamePrompt {
    fn new(
        question: NameQuestion,
        submit: Submit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(question.placeholder));
        cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.confirm(window, cx),
            InputEvent::Change => {
                this.problem = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        Self {
            question,
            input,
            problem: None,
            submit,
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input.read(cx).value().to_string();
        match (self.submit.clone())(&name, window, cx) {
            Ok(()) => OverlayRoot::hide(cx, window, false),
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }
}

impl Render for NamePrompt {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let failed = self.problem.is_some();
        let note = self
            .problem
            .clone()
            .unwrap_or_else(|| self.question.note.clone());
        v_flex()
            .child(
                v_flex()
                    .gap_3()
                    .p_4()
                    .child(self.question.title)
                    .child(Input::new(&self.input).form_control())
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .when(failed, |note| note.text_color(theme.danger))
                            .child(note),
                    ),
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
                        Button::new("name-cancel")
                            .ghost_on_panel(cx)
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| OverlayRoot::hide(cx, window, true)),
                    )
                    .child(
                        Button::new("name-confirm")
                            .primary()
                            .small()
                            .label(self.question.confirm_label)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}
