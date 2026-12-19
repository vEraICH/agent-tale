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

/// A tale's frontmatter as written (everything before its body, fences included), without one
/// top-level key: the key's line and the lines that continue its value go, and every other line
/// stays as it is. The result is checked by reading it again: it must hold every other key with
/// the same value, and the same body after it. When it does not (a frontmatter written in a
/// shape the lines cannot be cut from, such as `{title: A, description: B}`), the frontmatter is
/// written again from its values, without that key; and if even that cannot be read back, there
/// is no frontmatter at all. Either way the key's value is not in the result.
pub fn frontmatter_without(raw: &str, key: &str) -> String {
    let split = split(raw);
    let before = &raw[..raw.len() - split.content.len()];
    let Ok(YamlOwned::Mapping(mut expected)) = split.data else {
        return before.to_owned();
    };
    let removed = YamlOwned::Value(ScalarOwned::String(key.to_owned()));
    if expected.remove(&removed).is_none() {
        return before.to_owned();
    }
    let reads_as_expected = |front: &str| {
        let again = format!("{front}{}", split.content);
        let read = self::split(&again);
        read.content == split.content
            && matches!(&read.data, Ok(YamlOwned::Mapping(m)) if *m == expected)
    };

    let cut = cut_key(before, key);
    if reads_as_expected(&cut) {
        return cut;
    }
    let ending = if before.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut written = String::new();
    let mapping = YamlOwned::Mapping(expected.clone());
    let emitted = saphyr::YamlEmitter::new(&mut written)
        .dump(&saphyr::Yaml::from(&mapping))
        .is_ok();
    let written = format!("{}{ending}---{ending}", written.replace('\n', ending));
    if emitted && reads_as_expected(&written) {
        return written;
    }
    String::new()
}

/// `before` without the top-level line that starts `key:` and the indented lines after it.
/// Blank lines inside its value go with it; blank lines after it stay.
fn cut_key(before: &str, key: &str) -> String {
    let starts_key = |line: &str| {
        [key.to_owned(), format!("\"{key}\""), format!("'{key}'")]
            .iter()
            .any(|k| {
                line.strip_prefix(k.as_str())
                    .and_then(|rest| rest.trim_start_matches([' ', '\t']).strip_prefix(':'))
                    .is_some_and(|rest| {
                        rest.is_empty() || rest.starts_with([' ', '\t', '\r', '\n'])
                    })
            })
    };
    let lines: Vec<&str> = before.split_inclusive('\n').collect();
    let mut out = String::with_capacity(before.len());
    let mut i = 0;
    while i < lines.len() {
        if i == 0 || !starts_key(lines[i]) {
            out.push_str(lines[i]);
            i += 1;
            continue;
        }
        i += 1;
        let mut end = i;
        let mut j = i;
        while j < lines.len() {
            let line = lines[j];
            if line.trim().is_empty() {
                j += 1;
            } else if line.starts_with([' ', '\t']) {
                j += 1;
                end = j;
            } else {
                break;
            }
        }
        i = end;
    }
    out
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
    fn a_key_is_cut_from_the_frontmatter_and_every_other_line_stays() {
        let cut = |raw: &str| frontmatter_without(raw, "description");
        assert_eq!(
            cut("---\ntitle: A\ndescription: Gone.\ntags: [x]\n---\nBody\n"),
            "---\ntitle: A\ntags: [x]\n---\n"
        );
        // A value on many lines, with a blank line inside it, goes whole; the blank after stays.
        assert_eq!(
            cut(
                "---\ntitle: A\ndescription: |\n  one\n\n  two\n\n# kept\ndate: 2026-12-19\n---\nB\n"
            ),
            "---\ntitle: A\n\n# kept\ndate: 2026-12-19\n---\n"
        );
        assert_eq!(
            cut("---\r\ntitle: A\r\n\"description\" : >-\r\n  folded\r\n  text\r\n---\r\nB"),
            "---\r\ntitle: A\r\n---\r\n"
        );
        // A key that only starts with the name, and a nested one, are not it.
        let kept = "---\ntitle: A\ndescriptions: x\nmeta:\n  description: y\n---\n";
        assert_eq!(cut(kept), kept);
        assert_eq!(cut("---\ntitle: A\n---\nB"), "---\ntitle: A\n---\n");
        assert_eq!(cut("No frontmatter."), "");
    }

    #[test]
    fn a_frontmatter_the_lines_cannot_be_cut_from_is_written_again_without_the_key() {
        let raw = "---\n{title: A, description: Gone words, tags: [x]}\n---\nBody\n";
        let cut = frontmatter_without(raw, "description");
        assert!(!cut.contains("Gone"), "{cut}");
        let again = format!("{cut}Body\n");
        let data = split(&again).data.unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(
            data.as_mapping_get("title").and_then(YamlOwned::as_str),
            Some("A")
        );
        assert!(data.as_mapping_get("tags").is_some());
        assert!(data.as_mapping_get("description").is_none());
        assert_eq!(split(&again).content, "Body\n");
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
