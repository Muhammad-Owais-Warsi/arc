#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub key: String,
    pub value: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Pairs(Vec<Pair>),
    Text(String),
    List(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub content: Content,
}

pub struct Bru {
    pub blocks: Vec<Block>,
}

const DICTIONARY_BODIES: [&str; 5] = [
    "body:form-urlencoded",
    "body:multipart-form",
    "body:file",
    "body:grpc",
    "body:ws",
];
const MULTILINE: &str = "'''";

impl Bru {
    pub fn parse(text: &str) -> Bru {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let lines: Vec<&str> = text.split('\n').collect();
        let mut blocks = Vec::new();
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at].trim_end();
            at += 1;
            let Some((name, opener)) = heading(line) else {
                continue;
            };
            let closer = if opener == '[' { "]" } else { "}" };
            let end = (at..lines.len())
                .find(|&index| lines[index].trim_end() == closer)
                .unwrap_or(lines.len());
            let inside = &lines[at..end];
            at = end + 1;
            let content = match opener {
                '[' => Content::List(list(inside)),
                _ if is_text(&name) => Content::Text(text_block(inside)),
                _ => Content::Pairs(pairs(inside)),
            };
            blocks.push(Block { name, content });
        }
        Bru { blocks }
    }

    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }

    pub fn pairs(&self, name: &str) -> &[Pair] {
        match self.block(name).map(|block| &block.content) {
            Some(Content::Pairs(pairs)) => pairs,
            _ => &[],
        }
    }

    pub fn value(&self, block: &str, key: &str) -> Option<&str> {
        self.pairs(block)
            .iter()
            .find(|pair| pair.key == key)
            .map(|pair| pair.value.as_str())
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.block(name).map(|block| &block.content) {
            Some(Content::Text(text)) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn list(&self, name: &str) -> &[String] {
        match self.block(name).map(|block| &block.content) {
            Some(Content::List(items)) => items,
            _ => &[],
        }
    }

    pub fn count(&self, name: &str) -> usize {
        self.blocks.iter().filter(|block| block.name == name).count()
    }
}

fn heading(line: &str) -> Option<(String, char)> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let opener = line.chars().last().filter(|c| *c == '{' || *c == '[')?;
    let name = line[..line.len() - 1].trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    Some((name.to_string(), opener))
}

fn is_text(name: &str) -> bool {
    let body = name == "body" || name.starts_with("body:");
    let script = name.starts_with("script:");
    (body && !DICTIONARY_BODIES.contains(&name))
        || script
        || matches!(name, "tests" | "docs" | "example")
}

fn text_block(lines: &[&str]) -> String {
    let outdented: Vec<&str> = lines
        .iter()
        .map(|line| line.strip_prefix("  ").unwrap_or(line.trim_start()))
        .collect();
    outdented.join("\n").trim_matches('\n').to_string()
}

fn list(lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn pairs(lines: &[&str]) -> Vec<Pair> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at].trim();
        at += 1;
        if line.is_empty() {
            continue;
        }
        if is_annotation(line) {
            if line.contains(&format!("({MULTILINE}")) && !line.ends_with(&format!("{MULTILINE})")) {
                at = (at..lines.len())
                    .find(|&index| lines[index].trim_end().ends_with(&format!("{MULTILINE})")))
                    .map_or(lines.len(), |index| index + 1);
            }
            continue;
        }
        let Some((key, active, rest)) = key(line) else {
            continue;
        };
        let rest = rest.trim();
        let value = if rest == MULTILINE {
            let end = (at..lines.len())
                .find(|&index| lines[index].trim().starts_with(MULTILINE))
                .unwrap_or(lines.len());
            let value = multiline(&lines[at..end]);
            at = end + 1;
            value
        } else if rest == "[" {
            let end = (at..lines.len())
                .find(|&index| lines[index].trim() == "]")
                .unwrap_or(lines.len());
            let items = list(&lines[at..end]).join(", ");
            at = end + 1;
            items
        } else {
            rest.to_string()
        };
        found.push(Pair { key, value, active });
    }
    found
}

fn is_annotation(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('@') else {
        return false;
    };
    let name_end = rest.find(|c: char| c == '(' || c.is_whitespace() || c == ':').unwrap_or(rest.len());
    let after = &rest[name_end..];
    if !after.starts_with('(') {
        return !after.trim_start().starts_with(':');
    }
    match after.rfind(')') {
        Some(close) => !after[close + 1..].trim_start().starts_with(':'),
        None => true,
    }
}

fn key(line: &str) -> Option<(String, bool, &str)> {
    let (active, line) = match line.strip_prefix('~') {
        Some(rest) => (false, rest),
        None => (true, line),
    };
    if let Some(quoted) = line.strip_prefix('"') {
        let mut key = String::new();
        let mut chars = quoted.char_indices();
        while let Some((index, c)) = chars.next() {
            match c {
                '\\' => {
                    if let Some((_, escaped)) = chars.next() {
                        key.push(escaped);
                    }
                }
                '"' => {
                    let rest = quoted[index + 1..].trim_start().strip_prefix(':')?;
                    return Some((key, active, rest));
                }
                _ => key.push(c),
            }
        }
        return None;
    }
    let (key, rest) = line.split_once(':')?;
    let key = key.trim();
    (!key.is_empty()).then(|| (key.to_string(), active, rest))
}

fn multiline(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|line| line.get(4..).unwrap_or(line.trim_start()))
        .collect::<Vec<_>>()
        .join("\n")
}
