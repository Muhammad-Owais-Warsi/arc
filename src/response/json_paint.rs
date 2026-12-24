use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Plain,
    String,
    Number,
    Property,
    Boolean,
    Null,
    Punctuation,
}

impl Paint {
    pub fn style_name(self) -> Option<&'static str> {
        match self {
            Paint::Plain => None,
            Paint::String => Some("string"),
            Paint::Number => Some("number"),
            Paint::Property => Some("property"),
            Paint::Boolean => Some("boolean"),
            Paint::Null => Some("constant.builtin"),
            Paint::Punctuation => Some("punctuation"),
        }
    }
}

pub fn paint(text: &str) -> Vec<(Range<usize>, Paint)> {
    let bytes = text.as_bytes();
    let mut runs: Vec<(Range<usize>, Paint)> = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let (end, kind) = token(bytes, at);
        push(&mut runs, at..end, kind);
        at = end;
    }
    runs
}

fn token(bytes: &[u8], at: usize) -> (usize, Paint) {
    match bytes[at] {
        b'"' => {
            let end = string_end(bytes, at);
            let kind = if followed_by_colon(bytes, end) {
                Paint::Property
            } else {
                Paint::String
            };
            (end, kind)
        }
        b'{' | b'}' | b'[' | b']' | b',' | b':' => (at + 1, Paint::Punctuation),
        b'-' | b'0'..=b'9' => (
            run_while(bytes, at + 1, |b| {
                b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')
            }),
            Paint::Number,
        ),
        b'a'..=b'z' => {
            let end = run_while(bytes, at, |b| b.is_ascii_alphanumeric() || b == b'_');
            let kind = match &bytes[at..end] {
                b"true" | b"false" => Paint::Boolean,
                b"null" => Paint::Null,
                _ => Paint::Plain,
            };
            (end, kind)
        }
        _ => (
            run_while(
                bytes,
                at + 1,
                |b| !matches!(b, b'"' | b'{' | b'}' | b'[' | b']' | b',' | b':' | b'-' | b'0'..=b'9' | b'a'..=b'z'),
            ),
            Paint::Plain,
        ),
    }
}

fn string_end(bytes: &[u8], open: usize) -> usize {
    let mut at = open + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            b'\n' => return at,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn followed_by_colon(bytes: &[u8], from: usize) -> bool {
    bytes[from.min(bytes.len())..]
        .iter()
        .find(|b| !matches!(b, b' ' | b'\t'))
        == Some(&b':')
}

fn run_while(bytes: &[u8], from: usize, keep: impl Fn(u8) -> bool) -> usize {
    let mut at = from;
    while at < bytes.len() && keep(bytes[at]) {
        at += 1;
    }
    at
}

fn push(runs: &mut Vec<(Range<usize>, Paint)>, range: Range<usize>, kind: Paint) {
    if let Some((last, last_kind)) = runs.last_mut() {
        if *last_kind == kind && last.end == range.start {
            last.end = range.end;
            return;
        }
    }
    runs.push((range, kind));
}

#[derive(Default)]
pub struct Folds {
    line: usize,
    open: Vec<usize>,
    in_string: bool,
    escaped: bool,
    found: Vec<(usize, usize)>,
}

impl Folds {
    pub fn feed(&mut self, chunk: &str) {
        for &byte in chunk.as_bytes() {
            if byte == b'\n' {
                self.line += 1;
                self.in_string = false;
                self.escaped = false;
                continue;
            }
            if self.in_string {
                match byte {
                    _ if self.escaped => self.escaped = false,
                    b'\\' => self.escaped = true,
                    b'"' => self.in_string = false,
                    _ => {}
                }
                continue;
            }
            match byte {
                b'"' => self.in_string = true,
                b'{' | b'[' => self.open.push(self.line),
                b'}' | b']' => {
                    if let Some(start) = self.open.pop() {
                        if self.line - start >= 2 {
                            self.found.push((start, self.line));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn finish(mut self) -> Vec<(usize, usize)> {
        self.found
            .sort_unstable_by_key(|&(start, end)| (start, std::cmp::Reverse(end)));
        self.found.dedup_by_key(|&mut (start, _)| start);
        self.found
    }
}
