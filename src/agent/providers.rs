const MARKER: char = '●';
const ESCAPE: char = '\u{1b}';

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Change {
    pub connected: Vec<String>,
    pub disconnected: Vec<String>,
}

impl Change {
    pub fn between(before: &[String], after: &[String]) -> Self {
        Self {
            connected: missing_from(before, after),
            disconnected: missing_from(after, before),
        }
    }
}

pub fn parse(listing: &str) -> Vec<String> {
    without_colors(listing)
        .lines()
        .filter_map(|line| line.trim().strip_prefix(MARKER))
        .filter_map(|entry| entry.trim().rsplit_once(' '))
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

fn missing_from(known: &[String], names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !known.contains(name))
        .cloned()
        .collect()
}

fn without_colors(text: &str) -> String {
    let mut pieces = text.split(ESCAPE);
    let first = pieces.next().unwrap_or_default().to_string();
    pieces.fold(first, |plain, piece| {
        let rest = piece
            .find(|letter: char| letter.is_ascii_alphabetic())
            .map_or("", |end| &piece[end + 1..]);
        plain + rest
    })
}
