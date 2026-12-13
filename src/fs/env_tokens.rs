use gpui_kit::component::input::{InlineToken, InputContent};

use super::env::variable_spans;

/// Build an `InputContent` where every known `{{var}}` carries an `InlineToken`.
/// Unknown `{{...}}` stays plain text (signals unresolved).
/// `id` = var name, `text` = `{{name}}` (so `value()`/save/interpolate keep
/// working), `label` = var name (what the pill displays).
pub fn tokenize(text: &str) -> InputContent {
    let mut content = InputContent::new(text.to_string());
    for (start, end, name) in variable_spans(text) {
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
