
use std::rc::Rc;

use gpui_kit::component::input::{CompletionProvider, Rope};
use gpui_kit::*;
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse,
    CompletionTextEdit, Position, Range as LspRange, TextEdit,
};

const FIXED: &[(&str, &[&str])] = &[
    ("mode", &["dark", "light"]),
    ("sidebar_dock", &["left", "right"]),
    ("save_on_close", &["true", "false"]),
    ("auto_update", &["true", "false"]),
];

const UNQUOTED: &[&str] = &["save_on_close", "auto_update", "size", "buffer_size", "default_width"];

pub struct SettingsCompletions {
    themes: Vec<String>,
    fonts: Vec<String>,
}

impl SettingsCompletions {
    pub fn new(cx: &App) -> Rc<Self> {
        let themes = gpui_kit::component::ThemeRegistry::global(cx)
            .themes()
            .keys()
            .map(|k| k.to_string())
            .collect();
        let fonts = cx.text_system().all_font_names();
        Rc::new(Self { themes, fonts })
    }

    fn values_for(&self, key: &str) -> Vec<String> {
        match key {
            "name" => self.themes.clone(),
            "family" | "buffer_family" => self.fonts.clone(),
            other => FIXED
                .iter()
                .find(|(n, _)| *n == other)
                .map(|(_, v)| v.iter().map(|s| s.to_string()).collect())
                .unwrap_or_default(),
        }
    }

    fn matches(&self, text: &str, offset: usize) -> Option<Matches> {
        let key = key_at(text, offset)?;
        let typed = partial(text, offset);
        let needle = typed.to_ascii_lowercase();
        let start = offset - typed.len();
        let in_quotes = text[..start].ends_with('"');

        let mut values = self.values_for(key);
        values.retain(|v| needle.is_empty() || v.to_ascii_lowercase().starts_with(&needle));
        values.sort_by_key(|v| v.to_ascii_lowercase());

        Some(Matches {
            values,
            start,
            end: offset,
            quote: !in_quotes && !UNQUOTED.contains(&key),
        })
    }
}

struct Matches {
    values: Vec<String>,
    start: usize,
    end: usize,
    quote: bool,
}

fn position_at(text: &str, offset: usize) -> Position {
    let before = &text[..offset];
    let line = before.matches('\n').count() as u32;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let character = text[line_start..offset].encode_utf16().count() as u32;
    Position {
        line,
        character,
    }
}

fn key_at(text: &str, offset: usize) -> Option<&str> {
    let before = text.get(..offset)?;
    let start = before
        .rfind(['\n', ',', '{'])
        .map(|i| i + 1)
        .unwrap_or(0);
    let entry = &before[start..];
    let colon = entry.find(':')?;
    let key = entry[..colon].trim().trim_matches('"').trim();
    (!key.is_empty()).then_some(key)
}

fn partial(text: &str, offset: usize) -> &str {
    let before = &text[..offset];
    let start = before
        .rfind(|c: char| !c.is_alphanumeric() && c != '_' && c != '-' && c != ' ')
        .map(|i| i + 1)
        .unwrap_or(0);
    before[start..].trim_start()
}

impl CompletionProvider for SettingsCompletions {
    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text
            .chars()
            .all(|c| c.is_alphanumeric() || c == '"' || c == '_' || c == '-')
            && !new_text.is_empty()
    }

    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let source = text.to_string();
        let Some(m) = self.matches(&source, offset) else {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        };

        let range = LspRange {
            start: position_at(&source, m.start),
            end: position_at(&source, m.end),
        };
        let items = m
            .values
            .into_iter()
            .map(|value| {
                let new_text = if m.quote {
                    format!("\"{value}\"")
                } else {
                    value.clone()
                };
                CompletionItem {
                    label: value,
                    kind: Some(CompletionItemKind::VALUE),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
                    ..Default::default()
                }
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_read_back_from_the_cursor() {
        let text = "{\n  \"mode\": \"da\"\n}";
        let offset = text.find("da").unwrap() + 2;
        assert_eq!(key_at(text, offset), Some("mode"));
        assert_eq!(partial(text, offset), "da");
    }

    #[test]
    fn a_key_on_its_own_line_does_not_pick_up_the_previous_entry() {
        let text = "{\n  \"name\": \"One Dark\",\n  \"mode\": \"li\"\n}";
        let offset = text.find("li").unwrap() + 2;
        assert_eq!(key_at(text, offset), Some("mode"));
    }

    #[test]
    fn no_colon_means_no_key() {
        assert_eq!(key_at("{\n  \"mo", 7), None);
    }
}
