//! Splitting the frontmatter from the body, as gray-matter 4.0.3 does it (`parseMatter` in its
//! `index.js`), quirks included:
//!
//! - a leading byte order mark is dropped first;
//! - `----` at the top is not a fence, and the whole file is body;
//! - text after the opening `---` on the same line names the language;
//! - the block closes at the first `\n---`, even when more follows on that line;
//! - with no closing fence, everything after the opening one is frontmatter and the body is empty;
//! - a block of only `#` comments and whitespace counts as no frontmatter;
//! - after the closing fence, one `\r` and then one `\n` are dropped.
//!
//! The YAML is read with saphyr (YAML 1.2), where gray-matter used js-yaml 3. For the values tales
//! use they agree; the differences are listed in `crate::frontmatter`.

use saphyr::{LoadableYamlNode, ScalarOwned, YamlOwned};

use crate::js::{is_js_line_terminator, is_js_whitespace, js_trim};

/// A tale split in two.
pub(crate) struct Split<'a> {
    /// The frontmatter: an empty mapping when there is none.
    pub data: Result<YamlOwned, String>,
    /// The body, which goes on to the markdown parser.
    pub content: &'a str,
}

pub(crate) fn split(raw: &str) -> Split<'_> {
    let none = |content| Split {
        data: Ok(empty_mapping()),
        content,
    };
    let s = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    if !s.starts_with("---") || s[3..].starts_with('-') {
        return none(s);
    }
    let mut rest = &s[3..];
    let len_before_language = rest.len();

    let language_line = match rest.find('\n') {
        Some(i) if rest[..i].ends_with('\r') => &rest[..i - 1],
        Some(i) => &rest[..i],
        // gray-matter takes `str.slice(0, -1)` here: all but the last character.
        None => rest.char_indices().last().map_or("", |(i, _)| &rest[..i]),
    };
    let language = js_trim(language_line);
    if !language.is_empty() {
        rest = &rest[language_line.len()..];
    }

    let (block, content) = match rest.find("\n---") {
        Some(i) => {
            let after = &rest[i + 4..];
            let after = after.strip_prefix('\r').unwrap_or(after);
            (&rest[..i], after.strip_prefix('\n').unwrap_or(after))
        }
        None => (&rest[..len_before_language.min(rest.len())], ""),
    };

    if js_trim(&without_comment_lines(block)).is_empty() {
        return none(content);
    }
    let data = if language.is_empty()
        || matches!(language.to_ascii_lowercase().as_str(), "yaml" | "yml")
    {
        load_yaml(block)
    } else {
        Err(format!(
            "frontmatter in \"{language}\" is not read; write it in YAML"
        ))
    };
    Split { data, content }
}

fn empty_mapping() -> YamlOwned {
    YamlOwned::Mapping(saphyr::MappingOwned::new())
}

/// One YAML document. No document at all reads as null, as js-yaml's `undefined` did for Zod.
fn load_yaml(text: &str) -> Result<YamlOwned, String> {
    let mut docs = YamlOwned::load_from_str(text).map_err(|e| e.to_string())?;
    match docs.len() {
        0 => Ok(YamlOwned::Value(ScalarOwned::Null)),
        1 => Ok(docs.remove(0)),
        _ => Err("the frontmatter holds more than one YAML document".to_owned()),
    }
}

/// `block.replace(/^\s*#[^\n]+/gm, '')`: lines that are only a comment go, with any blank lines
/// before them.
fn without_comment_lines(block: &str) -> String {
    let mut out = String::with_capacity(block.len());
    let mut at = 0;
    let mut line_start = true;
    while at < block.len() {
        if line_start {
            let after_space = at
                + block[at..]
                    .find(|c| !is_js_whitespace(c))
                    .unwrap_or(block.len() - at);
            let rest = &block[after_space..];
            if rest.starts_with('#') && rest[1..].chars().next().is_some_and(|c| c != '\n') {
                at = after_space + rest.find('\n').unwrap_or(rest.len());
                line_start = false;
                continue;
            }
        }
        let c = block[at..].chars().next().unwrap_or_default();
        out.push(c);
        at += c.len_utf8();
        line_start = is_js_line_terminator(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(raw: &str) -> &str {
        split(raw).content
    }

    fn title(raw: &str) -> Option<String> {
        split(raw)
            .data
            .ok()?
            .as_mapping_get("title")?
            .as_str()
            .map(str::to_owned)
    }

    #[test]
    fn splits_at_the_fences() {
        assert_eq!(body("---\ntitle: A\n---\nBody\n"), "Body\n");
        assert_eq!(title("---\ntitle: A\n---\nBody\n").as_deref(), Some("A"));
    }

    #[test]
    fn crlf_fences() {
        assert_eq!(body("---\r\ntitle: A\r\n---\r\nBody\r\n"), "Body\r\n");
        assert_eq!(
            title("---\r\ntitle: A\r\n---\r\nBody\r\n").as_deref(),
            Some("A")
        );
    }

    #[test]
    fn no_fence_means_all_body() {
        assert_eq!(body("Body"), "Body");
        assert_eq!(body("----\ntitle: A\n---\n"), "----\ntitle: A\n---\n");
        assert_eq!(body("\u{FEFF}Body"), "Body");
    }

    #[test]
    fn no_closing_fence_means_no_body() {
        assert_eq!(body("---\ntitle: A\nBody"), "");
        assert_eq!(title("---\ntitle: A\n").as_deref(), Some("A"));
    }

    #[test]
    fn the_close_need_not_end_its_line() {
        assert_eq!(body("---\ntitle: A\n---more\nBody"), "more\nBody");
    }

    #[test]
    fn a_block_of_comments_is_no_frontmatter() {
        let s = split("---\n# only a comment\n\n---\nBody");
        assert_eq!(s.content, "Body");
        assert!(
            s.data
                .is_ok_and(|d| d.as_mapping().is_some_and(|m| m.is_empty()))
        );
    }

    #[test]
    fn a_language_after_the_fence() {
        assert_eq!(title("---yaml\ntitle: A\n---\n").as_deref(), Some("A"));
        assert!(split("---json\n{\"title\": \"A\"}\n---\n").data.is_err());
    }

    #[test]
    fn two_documents_are_refused() {
        // A `---` line would close the block, so the second document follows a `...` end marker.
        assert!(split("---\na: 1\n...\nb: 2\n---\n").data.is_err());
    }

    #[test]
    fn comment_lines_are_removed_like_the_regex() {
        assert_eq!(
            without_comment_lines("# a\nb: 1\n  # c\n#\n"),
            "\nb: 1\n\n#\n"
        );
        assert_eq!(without_comment_lines("\n\n# a"), "");
    }
}
