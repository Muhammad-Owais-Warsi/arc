use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub span: Range<usize>,
    pub matches: Vec<String>,
}

pub fn open_span(text: &str, caret: usize) -> Option<Range<usize>> {
    let open = open_brace_before(text, caret)?;
    if text[open + 2..caret].contains(['{', '}']) {
        return None;
    }
    Some(open..caret)
}

pub fn suggest(text: &str, caret: usize, names: &[String]) -> Option<Suggestion> {
    let span = open_span(text, caret)?;
    let open = span.start;
    let partial = &text[open + 2..caret];
    let matches = rank(partial, names);
    if matches.is_empty() {
        return None;
    }
    Some(Suggestion {
        span: open..caret,
        matches,
    })
}

fn open_brace_before(text: &str, caret: usize) -> Option<usize> {
    if caret > text.len() || !text.is_char_boundary(caret) {
        return None;
    }
    let head = text[..caret].as_bytes();
    let mut i = caret;
    while i >= 2 {
        if head[i - 1] == b'}' {
            return None;
        }
        if head[i - 2] == b'{' && head[i - 1] == b'{' {
            return Some(i - 2);
        }
        i -= 1;
    }
    None
}

fn rank(partial: &str, names: &[String]) -> Vec<String> {
    let needle = partial.to_lowercase();
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for name in names {
        let haystack = name.to_lowercase();
        if haystack.starts_with(&needle) {
            prefix.push(name.clone());
        } else if !needle.is_empty() && haystack.contains(&needle) {
            contains.push(name.clone());
        }
    }
    prefix.sort();
    contains.sort();
    prefix.extend(contains);
    prefix
}
