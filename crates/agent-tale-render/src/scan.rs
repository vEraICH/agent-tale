//! A small HTML scanner: the tags of a page, with their attributes, as a browser would find
//! them. It is not a parser (no tree, no error recovery beyond what the checks need) and it
//! adds no dependency. Two things use it: the header writer, which looks for `<head>`, and the
//! checks of a built page.
//!
//! What it follows of the HTML standard's tokenizer, so it sees what a browser sees:
//!
//! - comments (`<!-- -->`, also ended by `--!>`, and the empty `<!-->`), and the bogus
//!   comments (`<!x>`, `<?x>`, `</ x>`), which hide what is inside them;
//! - the elements whose content is text, not tags: `script`, `style`, `xmp`, `iframe`,
//!   `noembed`, `noframes`, `noscript` (as with scripts on) and `plaintext`, and `title` and
//!   `textarea` (whose character references are read) — but not inside `<svg>` or `<math>`,
//!   where these are ordinary elements, until an HTML element breaks out of them;
//! - attribute values quoted with `"` or `'`, or bare; names lowercased; character references
//!   in values read (numeric ones, and the few named ones that can spell an address).
//!
//! What it does not follow is listed where the checks are reported (the pull request for
//! rust-15): mainly the script content states, which only change where a script ends.

/// One attribute: its name, lowercased, and its value with its character references read (empty
/// when it has none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attr {
    pub name: String,
    pub value: String,
}

/// What the scanner finds, with where it starts and ends in the page (bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    /// `<name …>`. `text` is what an element whose content is text holds (a script's code), from
    /// after its start tag to before its end tag.
    Start {
        name: String,
        attrs: Vec<Attr>,
        at: usize,
        end: usize,
        text: Option<(usize, usize)>,
    },
    End {
        name: String,
        at: usize,
    },
    Text {
        at: usize,
        end: usize,
    },
    /// A comment, a doctype, or a bogus comment.
    Other {
        at: usize,
    },
}

impl Attr {
    /// The first attribute of this name, as a browser keeps it.
    pub fn find<'a>(attrs: &'a [Attr], name: &str) -> Option<&'a str> {
        attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str())
    }
}

/// Elements whose content is text up to their end tag.
const RAW: [&str; 10] = [
    "script",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "title",
    "textarea",
    "plaintext",
];

/// HTML elements that end `<svg>` or `<math>` when they start inside one.
const BREAKOUT: [&str; 45] = [
    "b",
    "big",
    "blockquote",
    "body",
    "br",
    "center",
    "code",
    "dd",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "hr",
    "i",
    "img",
    "li",
    "listing",
    "menu",
    "meta",
    "nobr",
    "ol",
    "p",
    "pre",
    "ruby",
    "s",
    "small",
    "span",
    "strong",
    "strike",
    "sub",
    "sup",
    "table",
    "tt",
    "u",
    "ul",
    "var",
    "font",
];

/// Every tag, text run and comment in `html`, in order.
pub(crate) fn scan(html: &str) -> Vec<Token> {
    let bytes = html.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut text_from = 0;
    // How deep inside `<svg>` or `<math>`.
    let mut foreign = 0usize;
    let flush = |tokens: &mut Vec<Token>, from: usize, to: usize| {
        if to > from {
            tokens.push(Token::Text { at: from, end: to });
        }
    };
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied();
        match next {
            Some(b'!') => {
                flush(&mut tokens, text_from, i);
                let end = if html[i..].starts_with("<!--") {
                    comment_end(html, i + 4)
                } else if foreign > 0 && html[i..].starts_with("<![CDATA[") {
                    html[i..].find("]]>").map_or(bytes.len(), |e| i + e + 3)
                } else {
                    gt_end(bytes, i + 2)
                };
                tokens.push(Token::Other { at: i });
                i = end;
                text_from = i;
            }
            Some(b'?') => {
                flush(&mut tokens, text_from, i);
                tokens.push(Token::Other { at: i });
                i = gt_end(bytes, i + 2);
                text_from = i;
            }
            Some(b'/') => {
                let after = bytes.get(i + 2).copied();
                if after.is_some_and(|b| b.is_ascii_alphabetic()) {
                    flush(&mut tokens, text_from, i);
                    let (name, name_end) = tag_name(bytes, i + 2);
                    let end = gt_end(bytes, name_end);
                    if end > bytes.len() || !bytes[..end].ends_with(b">") {
                        // Cut off before its `>`: a browser drops it.
                        i = bytes.len();
                        text_from = i;
                        continue;
                    }
                    if (name == "svg" || name == "math") && foreign > 0 {
                        foreign -= 1;
                    }
                    tokens.push(Token::End { name, at: i });
                    i = end;
                    text_from = i;
                } else if after == Some(b'>') {
                    // `</>` is dropped.
                    flush(&mut tokens, text_from, i);
                    i += 3;
                    text_from = i;
                } else if after.is_some() {
                    flush(&mut tokens, text_from, i);
                    tokens.push(Token::Other { at: i });
                    i = gt_end(bytes, i + 2);
                    text_from = i;
                } else {
                    i += 1;
                }
            }
            Some(b) if b.is_ascii_alphabetic() => {
                flush(&mut tokens, text_from, i);
                let Some((name, attrs, self_closing, end)) = start_tag(html, i + 1) else {
                    // Cut off before its `>`: a browser drops it, and what follows.
                    i = bytes.len();
                    text_from = i;
                    continue;
                };
                if foreign > 0 && BREAKOUT.contains(&name.as_str()) {
                    foreign = 0;
                }
                let mut text = None;
                let mut close = None;
                let mut after = end;
                if (name == "svg" || name == "math") && !self_closing {
                    foreign += 1;
                } else if RAW.contains(&name.as_str())
                    && (foreign == 0 || (name == "script" && !self_closing))
                {
                    // In HTML a `/>` is ignored and the content follows; inside svg a
                    // `<script/>` has none.
                    let (content_end, close_end) = if name == "plaintext" {
                        (bytes.len(), bytes.len())
                    } else {
                        raw_end(html, end, &name)
                    };
                    text = Some((end, content_end));
                    if content_end < close_end {
                        close = Some(content_end);
                    }
                    after = close_end;
                }
                tokens.push(Token::Start {
                    name: name.clone(),
                    attrs,
                    at: i,
                    end,
                    text,
                });
                if let Some(at) = close {
                    tokens.push(Token::End { name, at });
                }
                i = after;
                text_from = i;
            }
            _ => i += 1,
        }
    }
    flush(&mut tokens, text_from, bytes.len());
    tokens
}

/// After a comment that started at `from` (just after `<!--`).
fn comment_end(html: &str, from: usize) -> usize {
    let rest = &html[from..];
    if rest.starts_with('>') {
        return from + 1;
    }
    if rest.starts_with("->") {
        return from + 2;
    }
    let ends = [
        rest.find("-->").map(|e| e + 3),
        rest.find("--!>").map(|e| e + 4),
    ];
    ends.into_iter()
        .flatten()
        .min()
        .map_or(html.len(), |e| from + e)
}

/// Just after the next `>` from `from`, or the end of the page.
fn gt_end(bytes: &[u8], from: usize) -> usize {
    bytes
        .get(from..)
        .and_then(|rest| rest.iter().position(|&b| b == b'>'))
        .map_or(bytes.len(), |p| from + p + 1)
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

/// A tag's name from `from`, lowercased, and where it ends.
fn tag_name(bytes: &[u8], from: usize) -> (String, usize) {
    let mut end = from;
    while end < bytes.len() && !is_space(bytes[end]) && bytes[end] != b'/' && bytes[end] != b'>' {
        end += 1;
    }
    (
        String::from_utf8_lossy(&bytes[from..end]).to_ascii_lowercase(),
        end,
    )
}

/// A start tag from just after its `<`: its name, attributes, whether it ends in `/>`, and
/// where it ends (after `>`). `None` when the page ends inside it.
fn start_tag(html: &str, from: usize) -> Option<(String, Vec<Attr>, bool, usize)> {
    let bytes = html.as_bytes();
    let (name, mut i) = tag_name(bytes, from);
    let mut attrs: Vec<Attr> = Vec::new();
    let mut self_closing = false;
    loop {
        while i < bytes.len() && (is_space(bytes[i]) || bytes[i] == b'/') {
            self_closing = bytes[i] == b'/';
            i += 1;
        }
        match bytes.get(i) {
            None => return None,
            Some(b'>') => return Some((name, attrs, self_closing, i + 1)),
            Some(_) => self_closing = false,
        }
        // The name: a first `=` belongs to it.
        let start = i;
        i += 1;
        while i < bytes.len() && !is_space(bytes[i]) && !matches!(bytes[i], b'/' | b'>' | b'=') {
            i += 1;
        }
        let attr_name = html[start..i].to_ascii_lowercase();
        let mut j = i;
        while j < bytes.len() && is_space(bytes[j]) {
            j += 1;
        }
        let mut value = String::new();
        if bytes.get(j) == Some(&b'=') {
            j += 1;
            while j < bytes.len() && is_space(bytes[j]) {
                j += 1;
            }
            match bytes.get(j) {
                None => return None,
                Some(&q) if q == b'"' || q == b'\'' => {
                    let close = html[j + 1..].find(q as char)? + j + 1;
                    value = decode(&html[j + 1..close]);
                    i = close + 1;
                }
                Some(b'>') => i = j,
                Some(_) => {
                    let mut k = j;
                    while k < bytes.len() && !is_space(bytes[k]) && bytes[k] != b'>' {
                        k += 1;
                    }
                    value = decode(&html[j..k]);
                    i = k;
                }
            }
        }
        attrs.push(Attr {
            name: attr_name,
            value,
        });
    }
}

/// The end of a text element's content (where `</name` starts) and the end of its end tag, from
/// where its content starts. With no end tag, both are the end of the page.
fn raw_end(html: &str, from: usize, name: &str) -> (usize, usize) {
    let bytes = html.as_bytes();
    let lower = html[from..].to_ascii_lowercase();
    let needle = format!("</{name}");
    let mut search = 0;
    while let Some(found) = lower[search..].find(&needle) {
        let at = search + found;
        let after = from + at + needle.len();
        match bytes.get(after) {
            Some(&b) if is_space(b) || b == b'/' || b == b'>' => {
                return (from + at, gt_end(bytes, after));
            }
            None => return (from + at, bytes.len()),
            _ => search = at + needle.len(),
        }
    }
    (bytes.len(), bytes.len())
}

/// The named character references that can spell an address, or hide one: the rest are left as
/// they are written.
const NAMED: [(&str, char); 19] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("colon", ':'),
    ("Tab", '\t'),
    ("NewLine", '\n'),
    ("sol", '/'),
    ("bsol", '\\'),
    ("lpar", '('),
    ("rpar", ')'),
    ("semi", ';'),
    ("period", '.'),
    ("comma", ','),
    ("excl", '!'),
    ("num", '#'),
    ("nbsp", '\u{a0}'),
    ("equals", '='),
];

/// An attribute value with its character references read.
pub(crate) fn decode(value: &str) -> String {
    if !value.contains('&') {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        if let Some((c, used)) = reference(rest) {
            out.push(c);
            rest = &rest[used..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character `text` (starting with `&`) refers to, and how many bytes the reference takes.
fn reference(text: &str) -> Option<(char, usize)> {
    let body = &text[1..];
    if let Some(num) = body.strip_prefix('#') {
        let (hex, digits) = match num.strip_prefix(['x', 'X']) {
            Some(h) => (true, h),
            None => (false, num),
        };
        let len = digits
            .bytes()
            .take_while(|b| {
                if hex {
                    b.is_ascii_hexdigit()
                } else {
                    b.is_ascii_digit()
                }
            })
            .count();
        if len == 0 {
            return None;
        }
        let n = u32::from_str_radix(&digits[..len], if hex { 16 } else { 10 }).unwrap_or(0xFFFD);
        let c = char::from_u32(n).filter(|_| n != 0).unwrap_or('\u{FFFD}');
        let prefix = 1 + 1 + usize::from(hex) + len;
        let used = if text[prefix..].starts_with(';') {
            prefix + 1
        } else {
            prefix
        };
        return Some((c, used));
    }
    NAMED.iter().find_map(|(name, c)| {
        body.strip_prefix(name)
            .filter(|after| after.starts_with(';'))
            .map(|_| (*c, 1 + name.len() + 1))
    })
}

/// The line `at` is on, from 1.
pub(crate) fn line_of(html: &str, at: usize) -> usize {
    html.as_bytes()[..at.min(html.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(html: &str) -> Vec<String> {
        scan(html)
            .into_iter()
            .filter_map(|t| match t {
                Token::Start { name, .. } => Some(name),
                _ => None,
            })
            .collect()
    }

    fn attrs(html: &str) -> Vec<(String, String)> {
        match scan(html).into_iter().next() {
            Some(Token::Start { attrs, .. }) => {
                attrs.into_iter().map(|a| (a.name, a.value)).collect()
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn tags_and_their_attributes() {
        assert_eq!(
            attrs("<A HREF=\"/x\" data-y='1' bare=two checked/>"),
            [
                ("href".into(), "/x".into()),
                ("data-y".into(), "1".into()),
                ("bare".into(), "two".into()),
                ("checked".into(), String::new()),
            ]
        );
        assert_eq!(attrs("<a href = \"/x\">"), [("href".into(), "/x".into())]);
        assert_eq!(attrs("<a/onclick=x>"), [("onclick".into(), "x".into())]);
        assert_eq!(
            attrs("<a href=\"&#106;ava&#x53;cript&colon;x\">"),
            [("href".into(), "javaScript:x".into())]
        );
        assert_eq!(attrs("<a title=\"a &copy; b\">")[0].1, "a &copy; b");
    }

    #[test]
    fn comments_hide_what_is_inside_them() {
        assert_eq!(starts("<!-- <script>x</script> --><p>"), ["p"]);
        assert_eq!(starts("<!-- a --!><p>"), ["p"]);
        assert_eq!(starts("<!--><p>"), ["p"]);
        assert_eq!(starts("<!doctype html><html>"), ["html"]);
        assert_eq!(starts("<?xml x?><p>"), ["p"]);
        assert_eq!(starts("</ x><p>"), ["p"]);
        assert_eq!(starts("a < b <p>"), ["p"]);
    }

    #[test]
    fn a_text_element_holds_text_not_tags() {
        let html = "<title><script>x</script></title><p>";
        assert_eq!(starts(html), ["title", "p"]);
        let html = "<noscript><p title=\"</noscript><script>x</script>\">";
        // As a browser with scripts on reads it: the <p> is text, and the script is real.
        assert_eq!(starts(html), ["noscript", "script"]);
        let html = "<script>if (a</b) {}</SCRIPT ><p>";
        assert_eq!(starts(html), ["script", "p"]);
        match &scan(html)[0] {
            Token::Start {
                text: Some((a, b)), ..
            } => assert_eq!(&html[*a..*b], "if (a</b) {}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn inside_svg_a_title_is_an_ordinary_element() {
        let html = "<svg><title><script>x</script></title></svg><title><b></title>";
        assert_eq!(starts(html), ["svg", "title", "script", "title"]);
        // An HTML element breaks out of svg.
        assert_eq!(
            starts("<svg><p><title><b></b></title>"),
            ["svg", "p", "title"]
        );
    }

    #[test]
    fn an_svg_script_that_closes_itself_has_no_content() {
        assert_eq!(
            starts("<svg><script href=\"/x.js\"/></svg><p>"),
            ["svg", "script", "p"]
        );
        // In HTML the `/` is ignored: what follows is the script's.
        assert_eq!(starts("<script src=\"/x.js\"/><p></script>"), ["script"]);
    }

    #[test]
    fn a_tag_cut_off_by_the_end_of_the_page_is_dropped() {
        assert_eq!(starts("<p><a href=\"x"), ["p"]);
        assert_eq!(starts("<p><a"), ["p"]);
    }

    #[test]
    fn lines_count_from_one() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 2), 2);
        assert_eq!(line_of("a\nb\nc", 4), 3);
    }
}
