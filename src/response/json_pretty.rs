const INDENT: usize = 2;

#[derive(PartialEq)]
enum Key {
    None,
    Wanted,
    Read,
}

pub fn pretty(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / 2);
    let mut open: Vec<u8> = Vec::new();
    let mut after_value = false;
    let mut key = Key::None;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' => at += 1,
            b'"' => {
                if after_value {
                    return None;
                }
                let end = string_end(bytes, at)?;
                out.extend_from_slice(&bytes[at..end]);
                at = end;
                after_value = true;
                key = if key == Key::Wanted { Key::Read } else { Key::None };
            }
            b'{' | b'[' => {
                if after_value || key == Key::Wanted {
                    return None;
                }
                let close = if byte == b'{' { b'}' } else { b']' };
                out.push(byte);
                match next_significant(bytes, at + 1) {
                    Some(next) if bytes[next] == close => {
                        out.push(close);
                        at = next + 1;
                        after_value = true;
                    }
                    _ => {
                        open.push(close);
                        new_line(&mut out, open.len());
                        at += 1;
                        key = if close == b'}' { Key::Wanted } else { Key::None };
                    }
                }
            }
            b'}' | b']' => {
                if !after_value || key == Key::Read || open.pop() != Some(byte) {
                    return None;
                }
                new_line(&mut out, open.len());
                out.push(byte);
                at += 1;
            }
            b',' => {
                if !after_value || key == Key::Read || open.is_empty() {
                    return None;
                }
                out.push(b',');
                new_line(&mut out, open.len());
                at += 1;
                after_value = false;
                key = if open.last() == Some(&b'}') { Key::Wanted } else { Key::None };
            }
            b':' => {
                if key != Key::Read {
                    return None;
                }
                key = Key::None;
                out.extend_from_slice(b": ");
                at += 1;
                after_value = false;
            }
            b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                if after_value || key == Key::Wanted {
                    return None;
                }
                let end = scalar_end(bytes, at);
                out.extend_from_slice(&bytes[at..end]);
                at = end;
                after_value = true;
            }
            _ => return None,
        }
    }
    if !open.is_empty() || !after_value {
        return None;
    }
    String::from_utf8(out).ok()
}

pub fn has_long_lines(text: &str, longest: usize) -> bool {
    text.split('\n').any(|line| line.len() > longest)
}

fn new_line(out: &mut Vec<u8>, depth: usize) {
    out.push(b'\n');
    out.resize(out.len() + depth * INDENT, b' ');
}

fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return Some(at + 1),
            b'\n' => return None,
            _ => at += 1,
        }
    }
    None
}

fn scalar_end(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .iter()
        .position(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b',' | b':' | b']' | b'}' | b'[' | b'{' | b'"'))
        .map_or(bytes.len(), |offset| start + offset)
}

fn next_significant(bytes: &[u8], from: usize) -> Option<usize> {
    bytes[from..]
        .iter()
        .position(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        .map(|offset| from + offset)
}
