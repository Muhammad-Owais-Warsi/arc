use std::rc::Rc;

use gpui_kit::component::input::{CompletionProvider, Rope, RopeExt};
use gpui_kit::*;
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit,
    Range as LspRange, TextEdit,
};

use crate::fs::var_suggest::{self, Suggestion};

const VALUE_PREVIEW_CHARS: usize = 24;

pub struct VariableCompletions;

impl VariableCompletions {
    pub fn new() -> Rc<Self> {
        Rc::new(Self)
    }
}

fn suggest_at(text: &Rope, offset: usize) -> Option<(Suggestion, String)> {
    let row = text.offset_to_point(offset).row;
    let line_start = text.line_start_offset(row);
    let line = text.slice_line(row).to_string();
    let caret = offset - line_start;
    let open = var_suggest::open_span(&line, caret)?;
    let typed = line[open.start + 2..caret].to_lowercase();
    let mut suggestion = var_suggest::suggest(&line, caret, &crate::fs::variables::names())?;
    suggestion.span.start += line_start;
    suggestion.span.end += line_start;
    Some((suggestion, typed))
}

fn value_preview(name: &str) -> Option<String> {
    let value = crate::fs::variables::lookup(name)?;
    let mut preview: String = value.chars().take(VALUE_PREVIEW_CHARS).collect();
    if preview.len() < value.len() {
        preview.push('…');
    }
    Some(preview)
}

fn completion_item(name: String, typed: &str, range: LspRange) -> CompletionItem {
    let highlighted = if name.to_lowercase().starts_with(typed) {
        typed
    } else {
        ""
    };
    CompletionItem {
        kind: Some(CompletionItemKind::VARIABLE),
        detail: value_preview(&name),
        filter_text: Some(highlighted.to_string()),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit {
            range,
            new_text: format!("{{{{{name}}}}}"),
        })),
        label: name,
        ..Default::default()
    }
}

impl CompletionProvider for VariableCompletions {
    fn is_completion_trigger(&self, _offset: usize, _new_text: &str, _cx: &mut App) -> bool {
        true
    }

    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let items = suggest_at(text, offset)
            .map(|(suggestion, typed)| {
                let range = LspRange {
                    start: text.offset_to_position(suggestion.span.start),
                    end: text.offset_to_position(suggestion.span.end),
                };
                suggestion
                    .matches
                    .into_iter()
                    .map(|name| completion_item(name, &typed, range))
                    .collect()
            })
            .unwrap_or_default();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }
}
