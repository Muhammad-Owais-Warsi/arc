use gpui_kit::*;

use super::prompt::{Choice, prompt};

pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    confirm_label: impl Into<SharedString>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    prompt(
        window,
        cx,
        title,
        Some(body.into()),
        vec![Choice::new(confirm_label, on_confirm), Choice::cancel()],
    );
}
