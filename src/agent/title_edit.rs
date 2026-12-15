use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;

pub struct TitleEdit {
    thread: String,
    input: Entity<InputState>,
    _finished: Subscription,
}

impl TitleEdit {
    pub fn begin<Owner: 'static>(
        thread: String,
        title: String,
        finish: impl Fn(&mut Owner, &mut Window, &mut Context<Owner>) + 'static,
        window: &mut Window,
        cx: &mut Context<Owner>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        let finished = cx.subscribe_in(&input, window, move |owner, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                finish(owner, window, cx);
            }
        });
        let opened = input.clone();
        window.on_next_frame(move |window, cx| {
            opened.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
        });
        Self {
            thread,
            input,
            _finished: finished,
        }
    }

    pub fn thread(&self) -> &str {
        &self.thread
    }

    pub fn title(&self, cx: &App) -> Option<String> {
        let title = self.input.read(cx).value().trim().to_string();
        (!title.is_empty()).then_some(title)
    }

    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }

    pub fn field(&self) -> Div {
        title_field(&self.input)
    }

    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }
}

pub fn title_field(input: &Entity<InputState>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(Input::new(input).small().appearance(false).p_0())
}
