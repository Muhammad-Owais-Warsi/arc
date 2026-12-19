use std::time::Duration;

pub const STREAM_TYPE: &str = "text/event-stream";
pub const DEFAULT_EVENT: &str = "message";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SseEvent {
    pub id: Option<String>,
    pub event: String,
    pub data: String,
    pub retry: Option<u64>,
    pub at: Duration,
}

#[derive(Default)]
pub struct SseParser {
    bytes: Vec<u8>,
    text: String,
    after_cr: bool,
    id: Option<String>,
    event: Option<String>,
    data: Vec<String>,
    retry: Option<u64>,
}

pub fn is_stream(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|media| media.trim().eq_ignore_ascii_case(STREAM_TYPE))
}

pub fn parse_all(body: &str) -> Vec<SseEvent> {
    let mut parser = SseParser::default();
    let mut events = parser.feed(body.as_bytes(), Duration::ZERO);
    events.extend(parser.feed(b"\n\n", Duration::ZERO));
    events
}

impl SseParser {
    pub fn feed(&mut self, chunk: &[u8], at: Duration) -> Vec<SseEvent> {
        self.bytes.extend_from_slice(chunk);
        self.decode();
        let mut events = Vec::new();
        while let Some(line) = self.next_line() {
            if let Some(event) = self.take_line(&line, at) {
                events.push(event);
            }
        }
        events
    }

    fn decode(&mut self) {
        match std::str::from_utf8(&self.bytes) {
            Ok(text) => {
                self.text.push_str(text);
                self.bytes.clear();
            }
            Err(err) => {
                let (valid, rest) = self.bytes.split_at(err.valid_up_to());
                self.text.push_str(&String::from_utf8_lossy(valid));
                let rest = rest.to_vec();
                match err.error_len() {
                    Some(bad) => {
                        self.text.push('\u{fffd}');
                        self.bytes = rest[bad..].to_vec();
                        self.decode();
                    }
                    None => self.bytes = rest,
                }
            }
        }
    }

    fn next_line(&mut self) -> Option<String> {
        if self.after_cr && self.text.starts_with('\n') {
            self.text.remove(0);
        }
        self.after_cr = false;
        let end = self.text.find(['\n', '\r'])?;
        let line = self.text[..end].to_string();
        let ending = self.text.as_bytes()[end];
        let mut consumed = end + 1;
        if ending == b'\r' {
            match self.text.as_bytes().get(end + 1) {
                Some(b'\n') => consumed += 1,
                Some(_) => {}
                None => self.after_cr = true,
            }
        }
        self.text.drain(..consumed);
        Some(line)
    }

    fn take_line(&mut self, line: &str, at: Duration) -> Option<SseEvent> {
        if line.is_empty() {
            return self.dispatch(at);
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "data" => self.data.push(value.to_string()),
            "event" => self.event = Some(value.to_string()),
            "id" if !value.contains('\0') => self.id = Some(value.to_string()),
            "retry" => self.retry = value.parse().ok().or(self.retry),
            _ => {}
        }
        None
    }

    fn dispatch(&mut self, at: Duration) -> Option<SseEvent> {
        let event = self.event.take();
        if self.data.is_empty() {
            return None;
        }
        Some(SseEvent {
            id: self.id.clone(),
            event: event
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| DEFAULT_EVENT.to_string()),
            data: std::mem::take(&mut self.data).join("\n"),
            retry: self.retry,
            at,
        })
    }
}
