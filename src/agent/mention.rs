use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentionKind {
    Attachment,
    Command,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mention {
    pub kind: MentionKind,
    pub span: Range<usize>,
    pub partial: String,
}

pub fn mention_at(text: &str, caret: usize) -> Option<Mention> {
    let before = text.get(..caret)?;
    if let Some(partial) = before.strip_prefix('/') {
        return (!partial.contains(char::is_whitespace)).then(|| Mention {
            kind: MentionKind::Command,
            span: 0..caret,
            partial: partial.to_string(),
        });
    }
    let start = before.rfind('@')?;
    let opens_word = before[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    let partial = &before[start + 1..];
    (opens_word && !partial.contains('\n')).then(|| Mention {
        kind: MentionKind::Attachment,
        span: start..caret,
        partial: partial.to_string(),
    })
}

pub fn matches(partial: &str, name: &str) -> bool {
    name.to_lowercase().contains(&partial.to_lowercase())
}
