use gpui_kit::component::input::{InlineToken, InputContent, InputState};
use gpui_kit::{App, Entity, Window};


/// Build an `InputContent` where every known `{{var}}` carries an `InlineToken`.
/// Unknown `{{...}}` stays plain text (signals unresolved).
/// `id` = var name, `text` = `{{name}}` (so `value()`/save/interpolate keep
/// working), `label` = var name (what the pill displays).
pub fn tokenize(text: &str) -> InputContent {
    let mut content = InputContent::new(text.to_string());
    for (start, end, name) in super::env::all_variable_spans(text) {
        let raw = &text[start..end];
        let token = InlineToken::new(name.clone(), raw.to_string()).with_label(name);
        // Ranges are produced by the scan above so they are valid;
        // skip (don't fail) if a future validation rejects one.
        // `with_token` consumes self, so clone for the attempt.
        if let Ok(next) = content.clone().with_token(start..end, token) {
            content = next;
        }
    }
    content
}

pub fn sync_tokens(state: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    let text = state.read(cx).value();
    if !text.contains("{{") {
        crate::ui::var_input::refresh(state, window, cx);
        return;
    }
    let existing: Vec<std::ops::Range<usize>> = state
        .read(cx)
        .tokens()
        .iter()
        .map(|span| span.range())
        .collect();
    for (start, end, name) in super::env::all_variable_spans(&text).into_iter().rev() {
        if existing
            .iter()
            .any(|range| range.start == start && range.end == end)
        {
            continue;
        }
        let token = InlineToken::new(name.clone(), text[start..end].to_string()).with_label(name);
        state.update(cx, |state, cx| {
            let _ = state.replace_range_with_token(start..end, token, window, cx);
        });
    }
    crate::ui::var_input::refresh(state, window, cx);
}
