use std::rc::Rc;

use gpui_kit::base::actions::{Cancel, Confirm, SelectDown, SelectUp};
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::tokens::Tokens;
use crate::overlay::shell::OverlayPosition;
use crate::overlay::{OverlayRequest, OverlayRoot};

const KEY_CONTEXT: &str = "Prompt";
const WIDTH: Rems = rems(20.);

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct Choice {
    label: SharedString,
    run: Run,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            label: label.into(),
            run: Rc::new(run),
        }
    }

    pub fn cancel() -> Self {
        Self::new("Cancel", |_, _| {})
    }
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(KEY_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", SelectUp, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", SelectDown, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(KEY_CONTEXT)),
    ]);
}

pub fn prompt(
    window: &mut Window,
    cx: &mut App,
    message: impl Into<SharedString>,
    detail: Option<SharedString>,
    choices: Vec<Choice>,
) {
    let view = cx.new(|cx| Prompt {
        message: message.into(),
        detail,
        choices,
        active: 0,
        focus: cx.focus_handle(),
    });
    let focus = view.read(cx).focus.clone();
    OverlayRoot::show(
        cx,
        window,
        OverlayRequest {
            content: Rc::new(move || view.clone().into_any_element()),
            on_cancel: None,
            autofocus: Some(Rc::new(move |window, cx| window.focus(&focus, cx))),
            width: WIDTH,
            backdrop_closable: true,
            position: OverlayPosition::Center,
        },
    );
}

struct Prompt {
    message: SharedString,
    detail: Option<SharedString>,
    choices: Vec<Choice>,
    active: usize,
    focus: FocusHandle,
}

impl Prompt {
    fn pick(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.choices.get(ix) else {
            return;
        };
        let run = choice.run.clone();
        OverlayRoot::hide(cx, window, false);
        run(window, cx);
    }

    fn select_next(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.active = (self.active + 1) % self.choices.len().max(1);
        cx.notify();
    }

    fn select_previous(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.choices.len().max(1);
        self.active = (self.active + count - 1) % count;
        cx.notify();
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.pick(self.active, window, cx);
    }

    fn cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        OverlayRoot::hide(cx, window, true);
    }

    fn render_choice(&self, ix: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let active = ix == self.active;
        let accent = Tokens::of(cx).text_accent;
        div()
            .id(("prompt-choice", ix))
            .w_full()
            .py_1()
            .px_2()
            .rounded(theme.radius)
            .border_1()
            .text_sm()
            .text_center()
            .cursor_pointer()
            .map(|choice| {
                if active {
                    choice
                        .border_color(accent.opacity(0.5))
                        .bg(accent.opacity(0.14))
                        .text_color(accent)
                } else {
                    choice
                        .border_color(theme.border)
                        .text_color(theme.foreground)
                        .hover(|choice| choice.bg(theme.secondary_hover))
                }
            })
            .on_click(cx.listener(move |this, _, window, cx| this.pick(ix, window, cx)))
            .child(self.choices[ix].label.clone())
    }
}

impl Render for Prompt {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let choices: Vec<_> = (0..self.choices.len())
            .map(|ix| self.render_choice(ix, cx))
            .collect();
        v_flex()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::cancel))
            .p_4()
            .gap_4()
            .child(div().w_full().child(self.message.clone()))
            .when_some(self.detail.clone(), |prompt, detail| {
                prompt.child(div().w_full().text_xs().text_color(muted).child(detail))
            })
            .child(v_flex().gap_1().children(choices))
    }
}
