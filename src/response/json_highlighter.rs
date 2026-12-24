use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter,
    InputHighlighterFactory, Rope,
};
use gpui_kit::*;

use super::json_paint::{Folds, paint};

pub const LANGUAGE: &str = "json";

pub type KnownFolds = Rc<RefCell<Option<(usize, Vec<(usize, usize)>)>>>;

pub fn factory(known: KnownFolds) -> InputHighlighterFactory {
    Rc::new(move |language| {
        (language == LANGUAGE).then(|| {
            Box::new(JsonHighlighter {
                text: Rope::default(),
                known: known.clone(),
            }) as Box<dyn InputHighlighter>
        })
    })
}

pub fn folds_of(text: &str) -> Vec<(usize, usize)> {
    let mut folds = Folds::default();
    folds.feed(text);
    folds.finish()
}

struct JsonHighlighter {
    text: Rope,
    known: KnownFolds,
}

impl InputHighlighter for JsonHighlighter {
    fn language(&self) -> SharedString {
        LANGUAGE.into()
    }

    fn update(
        &mut self,
        _: Option<InputEdit>,
        text: &Rope,
        _: bool,
        _: &mut Window,
        _: &mut Context<EditorState>,
    ) {
        self.text = text.clone();
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let end = range.end.min(self.text.len());
        let start = range.start.min(end);
        let text: String = self.text.slice(start..end).chunks().collect();
        paint(&text)
            .into_iter()
            .map(|(run, kind)| {
                let style = kind
                    .style_name()
                    .and_then(|name| resolver.style(name))
                    .unwrap_or_default();
                (run.start + start..run.end + start, style)
            })
            .collect()
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        let known = self
            .known
            .borrow()
            .as_ref()
            .filter(|(len, _)| *len == text.len())
            .map(|(_, folds)| folds.clone());
        known
            .unwrap_or_else(|| {
                let mut folds = Folds::default();
                for chunk in text.chunks() {
                    folds.feed(chunk);
                }
                folds.finish()
            })
            .into_iter()
            .map(|(start, end)| FoldRange::new(start, end))
            .collect()
    }
}
