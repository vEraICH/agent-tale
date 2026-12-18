//! The few JavaScript string rules the Node core relied on without saying so.
//!
//! Rust's `str::trim` and `char::is_whitespace` use Unicode's White_Space property. JavaScript's
//! `trim()` and `\s` use their own list: it adds U+FEFF and leaves out U+0085. And JavaScript
//! measures a string in UTF-16 units, not in characters or bytes.

/// Whitespace as JavaScript's `\s` and `String.prototype.trim` see it.
pub(crate) fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// JavaScript's `String.prototype.trim`.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// JavaScript's `string.length`: UTF-16 code units. An emoji counts two.
pub(crate) fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A line terminator, which JavaScript's `.` does not match.
pub(crate) fn is_js_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_follows_javascript_not_rust() {
        assert_eq!(js_trim("\u{FEFF} a \u{FEFF}"), "a");
        assert_eq!(js_trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert_eq!(js_trim("\u{3000}a\u{A0}"), "a");
    }

    #[test]
    fn length_counts_utf16_units() {
        assert_eq!(utf16_len("abc"), 3);
        assert_eq!(utf16_len("🌱"), 2);
        assert_eq!(utf16_len("สวัสดี"), 6);
    }
}
