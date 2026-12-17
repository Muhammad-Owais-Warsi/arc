use std::time::{Duration, Instant};

use gpui_kit::component::{Icon, Sizable, Size};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::IconName;

const TURN: Duration = Duration::from_secs(2);
const FRAME: Duration = Duration::from_millis(33);

#[derive(IntoElement)]
pub struct Spinner {
    size: Size,
    color: Option<Hsla>,
}

impl Spinner {
    pub fn new() -> Self {
        Self {
            size: Size::Medium,
            color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Sizable for Spinner {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

struct Turning {
    since: Instant,
    next_frame: Option<Task<()>>,
}

impl Turning {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            next_frame: None,
        }
    }

    fn progress(&self) -> f32 {
        (self.since.elapsed().as_secs_f32() / TURN.as_secs_f32()).fract()
    }

    fn keep_turning(&mut self, cx: &mut Context<Self>) {
        if self.next_frame.is_some() {
            return;
        }
        self.next_frame = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FRAME).await;
            let _ = this.update(cx, |this, cx| {
                this.next_frame = None;
                cx.notify();
            });
        }));
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let turning = window.use_keyed_state("spinner", cx, |_, _| Turning::new());
        turning.update(cx, |turning, cx| turning.keep_turning(cx));
        let progress = turning.read(cx).progress();
        Icon::new(IconName::Spinner)
            .with_size(self.size)
            .when_some(self.color, |icon, color| icon.text_color(color))
            .transform(Transformation::rotate(percentage(progress)))
    }
}
