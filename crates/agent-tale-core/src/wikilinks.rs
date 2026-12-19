//! `[[wikilinks]]` in the text of a tale. Port of `packages/core/src/content/wikilinks.ts`.
//!
//! The Node core found links with two regular expressions:
//!
//! ```text
//! WIKILINK_RE = /(?<!!)\[\[([^\]]+?)\]\]/g
//! INNER_RE    = /^(?:([a-zA-Z][\w-]*):)?([^#|]+?)(?:#([^|]+?))?(?:\|(.+))?$/
//! ```
//!
//! Both are matched here by hand, with the same results. `\w` is ASCII only, `.` stops at a line
//! terminator, and `trim` is JavaScript's.

use serde::Serialize;

use crate::js::{is_js_line_terminator, js_trim};

/// One `[[wikilink]]` found in a tale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WikilinkData {
    /// The link as written, e.g. `[[posts:my-slug#intro|Click here]]`.
    pub raw: String,
    /// The tale it points to.
    pub slug: String,
    /// The text shown for it: the alias, or else the slug.
    pub display_text: String,
    /// The prefix before `:`, e.g. `posts`.
    pub collection: Option<String>,
    /// The part after `#`.
    pub heading: Option<String>,
}

/// A piece of a text node: plain text, or a link that took the place of its `[[...]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment<'a> {
    Text(&'a str),
    Link(WikilinkData),
}

/// Split a text node the way the remark plugin did. A `[[...]]` the inner pattern can't read
/// stays text, as written. Only text nodes hold wikilinks: the core and the renderer both split
/// them with this, so a page shows exactly the links the graph has.
pub fn split_text(value: &str) -> Vec<Segment<'_>> {
    let bytes = value.as_bytes();
    let mut segments = Vec::new();
    let mut last = 0;
    let mut at = 0;
    while let Some(offset) = value[at..].find("[[") {
        let start = at + offset;
        let Some(end) = match_at(bytes, start) else {
            at = start + 1;
            continue;
        };
        if start > last {
            segments.push(Segment::Text(&value[last..start]));
        }
        let raw = &value[start..end];
        let inner = &value[start + 2..end - 2];
        match parse_wikilink(raw, inner) {
            Some(link) => segments.push(Segment::Link(link)),
            None => segments.push(Segment::Text(raw)),
        }
        last = end;
        at = end;
    }
    if last < value.len() {
        segments.push(Segment::Text(&value[last..]));
    }
    segments
}

/// `WIKILINK_RE` at `start`, where `[[` begins: the end of the match, if there is one.
///
/// `[^\]]+?\]\]` can only end at the first `]`, so there is nothing to backtrack into.
fn match_at(bytes: &[u8], start: usize) -> Option<usize> {
    if start > 0 && bytes[start - 1] == b'!' {
        return None;
    }
    let inner_start = start + 2;
    let close = inner_start + bytes[inner_start..].iter().position(|&b| b == b']')?;
    let closes_twice = bytes.get(close + 1) == Some(&b']');
    (close > inner_start && closes_twice).then_some(close + 2)
}

/// Parse the inside of a `[[wikilink]]`. `None` when `INNER_RE` would not match it.
pub fn parse_wikilink(raw: &str, inner: &str) -> Option<WikilinkData> {
    let s = js_trim(inner);
    let parts = prefix_end(s)
        .and_then(|after_colon| match_rest(s, after_colon).map(|rest| (Some(after_colon), rest)))
        .or_else(|| match_rest(s, 0).map(|rest| (None, rest)))?;
    let (after_colon, rest) = parts;

    let slug = js_trim(&s[rest.slug.0..rest.slug.1]).to_owned();
    Some(WikilinkData {
        raw: raw.to_owned(),
        display_text: rest
            .display
            .map_or_else(|| slug.clone(), |(a, b)| js_trim(&s[a..b]).to_owned()),
        collection: after_colon.map(|end| s[..end - 1].to_owned()),
        heading: rest.heading.map(|(a, b)| js_trim(&s[a..b]).to_owned()),
        slug,
    })
}

/// `([a-zA-Z][\w-]*):` at the start of `s`: the index just after the colon.
fn prefix_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    if !bytes.first()?.is_ascii_alphabetic() {
        return None;
    }
    let run = bytes[1..]
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        .count();
    (bytes.get(1 + run) == Some(&b':')).then_some(run + 2)
}

/// Where the groups of a successful match lie, as byte ranges in the trimmed inner text.
struct Rest {
    slug: (usize, usize),
    heading: Option<(usize, usize)>,
    display: Option<(usize, usize)>,
}

/// `([^#|]+?)(?:#([^|]+?))?(?:\|(.+))?$` from `from` to the end of `s`.
///
/// The lazy groups can only stop where the next part may start, so each has one possible length:
/// the slug runs to the first `#` or `|`, the heading to the first `|`.
fn match_rest(s: &str, from: usize) -> Option<Rest> {
    let end = s.len();
    let slug_end = s[from..].find(['#', '|']).map_or(end, |i| from + i);
    if slug_end == from {
        return None;
    }
    let mut at = slug_end;
    let mut heading = None;
    if s[at..].starts_with('#') {
        let heading_end = s[at + 1..].find('|').map_or(end, |i| at + 1 + i);
        if heading_end == at + 1 {
            return None;
        }
        heading = Some((at + 1, heading_end));
        at = heading_end;
    }
    if at == end {
        return Some(Rest {
            slug: (from, slug_end),
            heading,
            display: None,
        });
    }
    // Here `s[at]` is `|`: anything else was taken by the slug or the heading.
    let display = &s[at + 1..];
    if display.is_empty() || display.contains(is_js_line_terminator) {
        return None;
    }
    Some(Rest {
        slug: (from, slug_end),
        heading,
        display: Some((at + 1, end)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(text: &str) -> Vec<WikilinkData> {
        split_text(text)
            .into_iter()
            .filter_map(|s| match s {
                Segment::Link(l) => Some(l),
                Segment::Text(_) => None,
            })
            .collect()
    }

    fn link(
        raw: &str,
        slug: &str,
        display: &str,
        collection: Option<&str>,
        heading: Option<&str>,
    ) -> WikilinkData {
        WikilinkData {
            raw: raw.into(),
            slug: slug.into(),
            display_text: display.into(),
            collection: collection.map(Into::into),
            heading: heading.map(Into::into),
        }
    }

    // parseWikilink, wikilinks.test.ts
    #[test]
    fn parses_basic_slug() {
        assert_eq!(
            parse_wikilink("[[my-post]]", "my-post"),
            Some(link("[[my-post]]", "my-post", "my-post", None, None))
        );
    }

    #[test]
    fn parses_slug_with_display_text() {
        let raw = "[[my-post|Click here]]";
        assert_eq!(
            parse_wikilink(raw, "my-post|Click here"),
            Some(link(raw, "my-post", "Click here", None, None))
        );
    }

    #[test]
    fn parses_collection_and_slug() {
        let raw = "[[posts:my-post]]";
        assert_eq!(
            parse_wikilink(raw, "posts:my-post"),
            Some(link(raw, "my-post", "my-post", Some("posts"), None))
        );
    }

    #[test]
    fn parses_slug_and_heading() {
        let raw = "[[my-post#intro]]";
        assert_eq!(
            parse_wikilink(raw, "my-post#intro"),
            Some(link(raw, "my-post", "my-post", None, Some("intro")))
        );
    }

    #[test]
    fn parses_the_full_combo() {
        let raw = "[[docs:api-ref#auth|Auth Docs]]";
        assert_eq!(
            parse_wikilink(raw, "docs:api-ref#auth|Auth Docs"),
            Some(link(
                raw,
                "api-ref",
                "Auth Docs",
                Some("docs"),
                Some("auth")
            ))
        );
    }

    #[test]
    fn trims_whitespace_in_parts() {
        let raw = "[[  my-post | nice text  ]]";
        assert_eq!(
            parse_wikilink(raw, "  my-post | nice text  "),
            Some(link(raw, "my-post", "nice text", None, None))
        );
    }

    // Where INNER_RE backtracks out of the prefix, or does not match at all.
    #[test]
    fn a_prefix_with_nothing_after_it_is_a_slug() {
        assert_eq!(
            parse_wikilink("[[posts:]]", "posts:"),
            Some(link("[[posts:]]", "posts:", "posts:", None, None))
        );
    }

    #[test]
    fn refuses_what_inner_re_refuses() {
        assert_eq!(parse_wikilink("[[#a]]", "#a"), None);
        assert_eq!(parse_wikilink("[[a#]]", "a#"), None);
        assert_eq!(parse_wikilink("[[a|]]", "a|"), None);
        assert_eq!(parse_wikilink("[[a|b\nc]]", "a|b\nc"), None);
        assert_eq!(parse_wikilink("[[ ]]", " "), None);
    }

    #[test]
    fn a_heading_may_hold_a_hash() {
        let got = parse_wikilink("[[a#b#c]]", "a#b#c").map(|l| l.heading);
        assert_eq!(got, Some(Some("b#c".into())));
    }

    // remarkWikilinks, wikilinks.test.ts: the text side of it.
    #[test]
    fn finds_links_in_document_order() {
        let slugs: Vec<_> = links("See [[post-a]], [[post-b]]. Also ([[post-c]]) and [[post-d]]!")
            .into_iter()
            .map(|l| l.slug)
            .collect();
        assert_eq!(slugs, ["post-a", "post-b", "post-c", "post-d"]);
    }

    #[test]
    fn finds_links_at_start_and_end() {
        let slugs: Vec<_> = links("[[start-link]] middle text [[end-link]]")
            .into_iter()
            .map(|l| l.slug)
            .collect();
        assert_eq!(slugs, ["start-link", "end-link"]);
    }

    #[test]
    fn skips_transclusion() {
        let slugs: Vec<_> = links("Embed ![[embedded]] but link [[linked]].")
            .into_iter()
            .map(|l| l.slug)
            .collect();
        assert_eq!(slugs, ["linked"]);
    }

    #[test]
    fn an_empty_link_is_text() {
        let slugs: Vec<_> = links("Empty [[]] should not crash. Real [[post-a]] works.")
            .into_iter()
            .map(|l| l.slug)
            .collect();
        assert_eq!(slugs, ["post-a"]);
    }

    #[test]
    fn a_third_bracket_joins_the_inner_text() {
        assert_eq!(
            links("[[[a]]")
                .into_iter()
                .map(|l| l.slug)
                .collect::<Vec<_>>(),
            ["[a"]
        );
        assert_eq!(
            links("![[[a]]")
                .into_iter()
                .map(|l| l.slug)
                .collect::<Vec<_>>(),
            ["a"]
        );
    }

    #[test]
    fn an_unreadable_link_stays_as_text() {
        assert_eq!(
            split_text("x [[a|]] y"),
            vec![
                Segment::Text("x "),
                Segment::Text("[[a|]]"),
                Segment::Text(" y")
            ]
        );
    }
}
