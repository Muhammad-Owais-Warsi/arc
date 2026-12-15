use std::ops::Range;

use serde_json::{Value, json};

use super::attachment::Attachment;

#[derive(Debug, Clone, PartialEq)]
pub struct Mentioned {
    pub span: Range<usize>,
    pub attachment: Attachment,
}

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    Text(&'a str),
    Mention(&'a Attachment),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Message {
    pub text: String,
    pub mentions: Vec<Mentioned>,
}

impl From<&str> for Message {
    fn from(text: &str) -> Self {
        Self {
            text: text.to_string(),
            mentions: Vec::new(),
        }
    }
}

impl Message {
    pub fn new(text: &str, mentions: Vec<Mentioned>) -> Self {
        let trimmed = text.trim();
        let skipped = text.len() - text.trim_start().len();
        let mentions = mentions
            .into_iter()
            .map(|mentioned| Mentioned {
                span: mentioned.span.start - skipped..mentioned.span.end - skipped,
                ..mentioned
            })
            .collect();
        Self {
            text: trimmed.to_string(),
            mentions,
        }
    }

    pub fn show(&mut self, attachment: Attachment) {
        self.mentions.push(Mentioned {
            span: 0..0,
            attachment,
        });
    }

    pub fn recognise(&mut self, known: &[Attachment]) {
        for (start, _) in self.text.match_indices('@') {
            let taken = |mentioned: &Mentioned| mentioned.span.contains(&start);
            if self.mentions.iter().any(taken) {
                continue;
            }
            let found = known
                .iter()
                .map(|attachment| (attachment.mention().len(), attachment))
                .filter(|(length, attachment)| {
                    self.text[start..].starts_with(&attachment.mention())
                        && stands_alone(&self.text, start..start + length)
                })
                .max_by_key(|(length, _)| *length);
            if let Some((length, attachment)) = found {
                self.mentions.push(Mentioned {
                    span: start..start + length,
                    attachment: attachment.clone(),
                });
            }
        }
    }

    pub fn lines(&self) -> Vec<Vec<Piece<'_>>> {
        let mut start = 0;
        self.text
            .split('\n')
            .map(|line| {
                let span = start..start + line.len();
                start = span.end + 1;
                self.pieces(span)
            })
            .collect()
    }

    fn pieces(&self, line: Range<usize>) -> Vec<Piece<'_>> {
        let mut inside: Vec<&Mentioned> = self
            .mentions
            .iter()
            .filter(|mentioned| {
                let span = &mentioned.span;
                !span.is_empty() && line.start <= span.start && span.end <= line.end
            })
            .collect();
        inside.sort_by_key(|mentioned| mentioned.span.start);
        let mut pieces = Vec::new();
        let mut reached = line.start;
        for mentioned in inside {
            pieces.push(Piece::Text(&self.text[reached..mentioned.span.start]));
            pieces.push(Piece::Mention(&mentioned.attachment));
            reached = mentioned.span.end;
        }
        pieces.push(Piece::Text(&self.text[reached..line.end]));
        pieces.retain(|piece| *piece != Piece::Text(""));
        pieces
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn followed_by(mut self, next: Self) -> Self {
        if next.is_empty() {
            return self;
        }
        self.text.push('\n');
        let offset = self.text.len();
        self.text.push_str(&next.text);
        self.mentions
            .extend(next.mentions.into_iter().map(|mentioned| Mentioned {
                span: mentioned.span.start + offset..mentioned.span.end + offset,
                ..mentioned
            }));
        self
    }

    pub fn blocks(&self, mask: impl Fn(&str) -> String) -> Result<Vec<Value>, String> {
        let mut blocks = vec![json!({"type": "text", "text": self.text})];
        for mentioned in &self.mentions {
            blocks.extend(mentioned.attachment.block(&mask)?);
        }
        Ok(blocks)
    }
}

fn stands_alone(text: &str, span: Range<usize>) -> bool {
    let continues = |letter: char| letter.is_alphanumeric() || matches!(letter, '/' | '-' | '_');
    let before = text[..span.start].chars().next_back();
    let after = text[span.end..].chars().next();
    before.is_none_or(char::is_whitespace) && !after.is_some_and(continues)
}
