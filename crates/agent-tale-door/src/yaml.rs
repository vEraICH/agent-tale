//! Writing YAML values for a tale's frontmatter: every text value double-quoted and escaped, so a
//! title cannot end its line, start a key, or be read as another type.

use std::fmt::Write as _;

/// A double-quoted YAML scalar, for any text.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // YAML reads these as line breaks, and a byte order mark inside a value as noise.
            '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{FEFF}' => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A flow list of quoted texts: `["a", "b"]`.
pub(crate) fn list(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|i| quoted(i)).collect();
    format!("[{}]", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_text_stays_one_value() {
        assert_eq!(quoted("plain"), "\"plain\"");
        assert_eq!(
            quoted("a \"b\" \\ c\nd: e\u{2028}\u{1}"),
            "\"a \\\"b\\\" \\\\ c\\nd: e\\u2028\\u0001\""
        );
        assert_eq!(quoted("ไทย: yes"), "\"ไทย: yes\"");
        assert_eq!(list(&["a".into(), "b, c".into()]), "[\"a\", \"b, c\"]");
    }
}
