
pub fn format_json(text: &str) -> Result<String, String> {
    let mut masked = String::with_capacity(text.len());
    let mut holes: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start..].find("}}") else { break };
        let end = start + len + 2;
        masked.push_str(&rest[..start]);
        masked.push_str(&format!("\"__arc_hole_{}__\"", holes.len()));
        holes.push(&rest[start..end]);
        rest = &rest[end..];
    }
    masked.push_str(rest);
    let masked = strip_trailing_commas(&masked);

    let value: serde_json::Value = serde_json::from_str(&masked)
        .map_err(|err| describe(&masked, err.line(), err.column(), &err.to_string()))?;
    let mut pretty = serde_json::to_string_pretty(&value).map_err(|err| err.to_string())?;
    for (i, hole) in holes.iter().enumerate() {
        pretty = pretty.replace(&format!("\"__arc_hole_{i}__\""), hole);
    }
    Ok(pretty)
}

fn describe(text: &str, line: usize, column: usize, message: &str) -> String {
    let Some(offset) = byte_offset(text, line, column) else {
        return message.to_string();
    };
    let start = floor_char(text, offset.saturating_sub(24));
    let end = ceil_char(text, (offset + 24).min(text.len()));
    let mut out = String::from(message);
    out.push_str("  \u{2014}  ");
    if start > 0 {
        out.push('\u{2026}');
    }
    out.push_str(&text[start..offset]);
    out.push('\u{25b8}');
    out.push_str(&text[offset..end]);
    if end < text.len() {
        out.push('\u{2026}');
    }
    out
}

fn byte_offset(text: &str, line: usize, column: usize) -> Option<usize> {
    if line == 0 || column == 0 {
        return None;
    }
    let mut at_line = 1usize;
    let mut at_col = 1usize;
    for (i, ch) in text.char_indices() {
        if at_line == line && at_col == column {
            return Some(i);
        }
        if ch == '\n' {
            at_line += 1;
            at_col = 1;
        } else {
            at_col += 1;
        }
    }
    (at_line == line && at_col == column).then_some(text.len())
}

fn floor_char(text: &str, mut i: usize) -> usize {
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_char(text: &str, mut i: usize) -> usize {
    while i < text.len() && !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn strip_trailing_commas(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for (i, ch) in text.char_indices() {
        if escaped {
            escaped = false;
            out.push(ch);
            continue;
        }
        match ch {
            '\\' if in_string => {
                escaped = true;
                out.push(ch);
            }
            '"' => {
                in_string = !in_string;
                out.push(ch);
            }
            ',' if !in_string => {
                let next = bytes[i + 1..]
                    .iter()
                    .find(|b| !b.is_ascii_whitespace())
                    .copied();
                if matches!(next, Some(b'}') | Some(b']')) {
                } else {
                    out.push(ch);
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{format_json, strip_trailing_commas};

    #[test]
    fn a_trailing_comma_is_dropped_not_rejected() {
        let out = format_json(r#"{"a":1,}"#).expect("should format");
        assert!(out.contains("\"a\": 1"), "{out}");
    }

    #[test]
    fn a_comma_inside_a_string_is_left_alone() {
        assert_eq!(strip_trailing_commas(r#"{"a":"x,}"}"#), r#"{"a":"x,}"}"#);
    }

    #[test]
    fn a_flat_object_is_indented() {
        let out = format_json(r#"{"a":1,"b":[2,3]}"#).unwrap();
        assert_eq!(out, "{\n  \"a\": 1,\n  \"b\": [\n    2,\n    3\n  ]\n}");
    }

    #[test]
    fn template_placeholders_survive_formatting() {
        let out = format_json(r#"{"id":{{user_id}},"n":"x"}"#).unwrap();
        assert!(out.contains("{{user_id}}"), "placeholder lost: {out}");
        assert!(out.contains('\n'), "not indented: {out}");
    }

    #[test]
    fn broken_json_reports_instead_of_mangling() {
        assert!(format_json(r#"{"a" 1}"#).is_err());
    }

    #[test]
    fn the_error_points_at_the_offending_character() {
        let err = format_json(r#"{    "title:" "foo",  }"#).unwrap_err();
        assert!(err.contains("expected"), "{err}");
        assert!(
            err.contains('\u{25b8}'),
            "no marker in the message: {err}"
        );
        let marked = &err[err.find('\u{25b8}').unwrap() + '\u{25b8}'.len_utf8()..];
        assert!(
            marked.starts_with(r#""foo""#),
            "marker is not on the value that should have been a colon: {err}"
        );
    }
}
