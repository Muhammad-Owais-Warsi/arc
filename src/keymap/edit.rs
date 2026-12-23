use serde_json::Value;

const UNBIND: &str = "gpui::Unbind";

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub context: String,
    pub chord: String,
    pub action: String,
    pub args: Option<Value>,
}

#[derive(Debug, PartialEq)]
pub struct Broken;

struct Entry {
    chord: String,
    action: Option<String>,
    start: usize,
    end: usize,
}

struct Section {
    context: String,
    entries: Vec<Entry>,
    unbinds: Vec<Entry>,
    start: usize,
    end: usize,
    plain: bool,
}

impl Section {
    fn holds_only(&self, entry: &Entry) -> bool {
        self.plain && self.entries.len() + self.unbinds.len() == 1 && self.start <= entry.start && entry.end <= self.end
    }
}

struct Layout {
    sections: Vec<Section>,
    close: usize,
    last_end: Option<usize>,
    trailing_comma: bool,
}

pub fn add_binding(text: &str, binding: &Binding) -> Result<String, Broken> {
    let value = match &binding.args {
        Some(args) => Value::Array(vec![Value::from(binding.action.clone()), args.clone()]),
        None => Value::from(binding.action.clone()),
    };
    append_section(text, &binding.context, "bindings", &binding.chord, &value)
}

pub fn add_unbind(text: &str, context: &str, chord: &str, action: &str) -> Result<String, Broken> {
    let value = Value::Array(vec![Value::from(UNBIND), Value::from(action)]);
    append_section(text, context, "unbind", chord, &value)
}

pub fn remove_binding(text: &str, context: &str, chord: &str, action: &str) -> Result<Option<String>, Broken> {
    let layout = layout(text).ok_or(Broken)?;
    let found = layout.sections.iter().filter(|section| section.context == context).find_map(|section| {
        section
            .entries
            .iter()
            .find(|entry| same_chord(&entry.chord, chord) && entry.action.as_deref() == Some(action))
            .map(|entry| (section, entry))
    });
    Ok(found.map(|(section, entry)| cut_entry(text, section, entry)))
}

pub fn restore_default(text: &str, context: &str, action: &str) -> Result<String, Broken> {
    let mut text = text.to_string();
    loop {
        let layout = layout(&text).ok_or(Broken)?;
        let mine = layout.sections.iter().filter(|section| section.context == context);
        if mine.clone().flat_map(|section| &section.entries).any(|entry| entry.action.as_deref() == Some(action)) {
            return Ok(text);
        }
        let unbind = mine.clone().find_map(|section| {
            section
                .unbinds
                .iter()
                .find(|entry| unbind_target(&text, entry).as_deref() == Some(action))
                .map(|entry| (section, entry))
        });
        match unbind {
            Some((section, entry)) => text = cut_entry(&text, section, entry),
            None => return Ok(text),
        }
    }
}

fn cut_entry(text: &str, section: &Section, entry: &Entry) -> String {
    match section.holds_only(entry) {
        true => cut(text, section.start, section.end),
        false => cut(text, entry.start, entry.end),
    }
}

fn unbind_target(text: &str, entry: &Entry) -> Option<String> {
    let pair = &text[entry.start..entry.end];
    let value = pair.split_once(':')?.1.trim();
    let parsed: Value = serde_json::from_str(value).ok()?;
    parsed.get(1)?.as_str().map(str::to_string)
}

pub fn same_chord(left: &str, right: &str) -> bool {
    left.split_whitespace().eq(right.split_whitespace())
}

pub fn same_binding(left: &Binding, right: &Binding) -> bool {
    same_chord(&left.chord, &right.chord)
        && left.context.trim() == right.context.trim()
        && left.action == right.action
        && left.args == right.args
}

fn append_section(text: &str, context: &str, group: &str, chord: &str, value: &Value) -> Result<String, Broken> {
    let layout = layout(text).ok_or(Broken)?;
    let section = section_text(context, group, chord, value);
    let mut out = String::with_capacity(text.len() + section.len() + 8);
    let close = layout.close;
    match layout.last_end {
        Some(end) if !layout.trailing_comma => {
            out.push_str(&text[..end]);
            out.push(',');
            out.push_str(&text[end..close]);
        }
        _ => out.push_str(&text[..close]),
    }
    let at_line_start = out.ends_with('\n') || out.trim_end_matches([' ', '\t']).ends_with('\n');
    if at_line_start {
        let trimmed = out.trim_end_matches([' ', '\t']).len();
        out.truncate(trimmed);
    } else {
        out.push('\n');
    }
    out.push_str(&section);
    out.push('\n');
    out.push_str(&text[close..]);
    Ok(out)
}

fn section_text(context: &str, group: &str, chord: &str, value: &Value) -> String {
    let quote = |raw: &str| Value::from(raw).to_string();
    let mut lines = vec!["  {".to_string()];
    if !context.is_empty() {
        lines.push(format!("    \"context\": {},", quote(context)));
    }
    lines.push(format!("    \"{group}\": {{"));
    lines.push(format!("      {}: {}", quote(chord), inline(value)));
    lines.push("    }".to_string());
    lines.push("  }".to_string());
    lines.join("\n")
}

fn inline(value: &Value) -> String {
    match value {
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")
        ),
        other => other.to_string(),
    }
}

fn cut(text: &str, start: usize, end: usize) -> String {
    let bytes = text.as_bytes();
    let mut after = end;
    while after < bytes.len() && matches!(bytes[after], b' ' | b'\t') {
        after += 1;
    }
    let mut before = start;
    if after < bytes.len() && bytes[after] == b',' {
        after += 1;
    } else {
        let mut back = start;
        while back > 0 && bytes[back - 1].is_ascii_whitespace() {
            back -= 1;
        }
        if back > 0 && bytes[back - 1] == b',' {
            before = back - 1;
        }
    }
    let line_start = text[..before].rfind('\n').map_or(0, |at| at + 1);
    let rest_end = text[after..].find('\n').map_or(text.len(), |at| after + at);
    let only_space_before = text[line_start..before].trim().is_empty();
    let only_space_after = text[after..rest_end].trim().is_empty();
    if only_space_before && only_space_after && before == start {
        let end_with_newline = (rest_end + 1).min(text.len());
        return format!("{}{}", &text[..line_start], &text[end_with_newline..]);
    }
    format!("{}{}", &text[..before], &text[after..])
}

fn layout(text: &str) -> Option<Layout> {
    let mut scan = Scan { text, at: 0 };
    scan.trivia();
    scan.expect(b'[')?;
    let mut sections = Vec::new();
    let mut last_end = None;
    let mut trailing_comma = false;
    loop {
        scan.trivia();
        match scan.peek()? {
            b']' => break,
            b'{' => sections.push(scan.section()?),
            _ => scan.value()?,
        }
        last_end = Some(scan.at);
        scan.trivia();
        trailing_comma = scan.eat(b',');
    }
    Some(Layout {
        sections,
        close: scan.at,
        last_end,
        trailing_comma,
    })
}

struct Scan<'a> {
    text: &'a str,
    at: usize,
}

impl Scan<'_> {
    fn bytes(&self) -> &[u8] {
        self.text.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        if found {
            self.at += 1;
        }
        found
    }

    fn expect(&mut self, byte: u8) -> Option<()> {
        self.eat(byte).then_some(())
    }

    fn trivia(&mut self) {
        loop {
            while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
                self.at += 1;
            }
            let rest = &self.text[self.at..];
            if rest.starts_with("//") {
                self.at += rest.find('\n').unwrap_or(rest.len());
            } else if rest.starts_with("/*") {
                self.at += rest.find("*/").map_or(rest.len(), |end| end + 2);
            } else {
                return;
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        let start = self.at;
        self.expect(b'"')?;
        loop {
            match self.peek()? {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    return serde_json::from_str(&self.text[start..self.at]).ok();
                }
                _ => self.at += 1,
            }
        }
    }

    fn value(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => self.string().map(drop),
            b'{' => self.group(b'{', b'}', true),
            b'[' => self.group(b'[', b']', false),
            _ => {
                let start = self.at;
                while self
                    .peek()
                    .is_some_and(|byte| !matches!(byte, b',' | b'}' | b']') && !byte.is_ascii_whitespace())
                {
                    self.at += 1;
                }
                (self.at > start).then_some(())
            }
        }
    }

    fn group(&mut self, open: u8, close: u8, keyed: bool) -> Option<()> {
        self.expect(open)?;
        loop {
            self.trivia();
            if self.eat(close) {
                return Some(());
            }
            if keyed {
                self.string()?;
                self.trivia();
                self.expect(b':')?;
                self.trivia();
            }
            self.value()?;
            self.trivia();
            self.eat(b',');
        }
    }

    fn section(&mut self) -> Option<Section> {
        let start = self.at;
        self.expect(b'{')?;
        let mut context = String::new();
        let mut entries = Vec::new();
        let mut unbinds = Vec::new();
        let mut other_keys = false;
        loop {
            self.trivia();
            if self.eat(b'}') {
                let body = &self.text[start..self.at];
                let commented = body.contains("//") || body.contains("/*");
                return Some(Section {
                    context,
                    entries,
                    unbinds,
                    start,
                    end: self.at,
                    plain: !other_keys && !commented,
                });
            }
            let key = self.string()?;
            self.trivia();
            self.expect(b':')?;
            self.trivia();
            match key.as_str() {
                "context" if self.peek() == Some(b'"') => context = self.string()?,
                "bindings" if self.peek() == Some(b'{') => entries = self.entries()?,
                "unbind" if self.peek() == Some(b'{') => unbinds = self.entries()?,
                _ => {
                    other_keys = true;
                    self.value()?
                }
            }
            self.trivia();
            self.eat(b',');
        }
    }

    fn entries(&mut self) -> Option<Vec<Entry>> {
        self.expect(b'{')?;
        let mut entries = Vec::new();
        loop {
            self.trivia();
            if self.eat(b'}') {
                return Some(entries);
            }
            let start = self.at;
            let chord = self.string()?;
            self.trivia();
            self.expect(b':')?;
            self.trivia();
            let action = self.action_name();
            self.value()?;
            entries.push(Entry {
                chord,
                action,
                start,
                end: self.at,
            });
            self.trivia();
            self.eat(b',');
        }
    }

    fn action_name(&self) -> Option<String> {
        let mut probe = Scan {
            text: self.text,
            at: self.at,
        };
        if probe.eat(b'[') {
            probe.trivia();
        }
        (probe.peek() == Some(b'"')).then(|| probe.string()).flatten()
    }
}

pub enum Change {
    Create(Binding),
    Edit { old: Binding, yours: bool, new: Binding },
    Delete { old: Binding, yours: bool },
}

pub fn apply(text: &str, change: &Change) -> Result<String, Broken> {
    match change {
        Change::Create(binding) => add_binding(text, binding),
        Change::Edit { old, yours, new } => add_binding(&take_out(text, old, *yours)?, new),
        Change::Delete { old, yours: true } => restore_default(&take_out(text, old, true)?, &old.context, &old.action),
        Change::Delete { old, yours: false } => take_out(text, old, false),
    }
}

fn take_out(text: &str, old: &Binding, yours: bool) -> Result<String, Broken> {
    if yours && let Some(removed) = remove_binding(text, &old.context, &old.chord, &old.action)? {
        return Ok(removed);
    }
    add_unbind(text, &old.context, &old.chord, &old.action)
}
