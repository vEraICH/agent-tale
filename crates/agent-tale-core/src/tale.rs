//! Reading one tale, and finding the tales in a folder. The file-level part of
//! `packages/core/src/graph/builder.ts`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use markdown::ParseOptions;
use markdown::mdast::Node;
use sha2::{Digest, Sha256};

use crate::frontmatter::{self, Frontmatter, FrontmatterError};
use crate::matter;
use crate::reading_time::{ReadingTime, WORDS_PER_MINUTE, calculate_reading_time, count_words};
use crate::wikilinks::{Segment, WikilinkData, split_text};

/// Everything the core learns from one file.
#[derive(Debug, Clone, PartialEq)]
pub struct Tale {
    /// The file name without its extension.
    pub slug: String,
    /// The path from the content folder, with `/` between folders.
    pub file: String,
    /// The first 16 hex characters of SHA-256 over the whole file.
    pub content_hash: String,
    pub frontmatter: Result<Frontmatter, FrontmatterError>,
    /// What the body holds. `None` when the frontmatter could not be read, so the body was not
    /// read either.
    pub body: Option<Body>,
}

/// What the body of a tale holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    /// Every readable `[[wikilink]]`, in document order.
    pub wikilinks: Vec<WikilinkData>,
    pub reading_time: ReadingTime,
}

/// Read a tale from its text. `file` is its path from the content folder, with `/`.
pub fn parse_tale(file: &str, raw: &str) -> Tale {
    let split = matter::split(raw);
    let (frontmatter, body) = match split.data {
        Err(message) => (Err(FrontmatterError::Unreadable(message)), None),
        Ok(data) => (frontmatter::validate(&data), read_body(split.content)),
    };
    Tale {
        slug: slug_from_path(file),
        file: file.to_owned(),
        content_hash: content_hash(raw),
        frontmatter,
        body,
    }
}

/// The file name without its extension: `posts/my-tale.md` is `my-tale`.
pub fn slug_from_path(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    // Node's `extname`: from the last dot, unless the name starts with it (or is `..`).
    match name.rfind('.') {
        Some(dot) if dot > 0 && name != ".." => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}

fn content_hash(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Parse the body as plain CommonMark, as `remark-parse` did, and walk it once: wikilinks from
/// the text, and the text for the word count.
fn read_body(content: &str) -> Option<Body> {
    // `to_mdast` can only fail when MDX is on, and it is off.
    let tree = markdown::to_mdast(content, &ParseOptions::default()).ok()?;
    let mut wikilinks = Vec::new();
    let mut text = String::new();
    walk(&tree, &mut wikilinks, &mut text);
    Some(Body {
        wikilinks,
        reading_time: calculate_reading_time(count_words(&text), WORDS_PER_MINUTE),
    })
}

/// The wikilinks step, then `mdast-util-to-string`: every literal value (HTML included) and
/// image alt text, joined with nothing between them. A link counts as its display text.
fn walk(node: &Node, wikilinks: &mut Vec<WikilinkData>, text: &mut String) {
    match node {
        Node::Text(t) => {
            for segment in split_text(&t.value) {
                match segment {
                    Segment::Text(s) => text.push_str(s),
                    Segment::Link(link) => {
                        text.push_str(&link.display_text);
                        wikilinks.push(link);
                    }
                }
            }
        }
        Node::Html(x) => text.push_str(&x.value),
        Node::InlineCode(x) => text.push_str(&x.value),
        Node::Code(x) => text.push_str(&x.value),
        Node::Image(x) => text.push_str(&x.alt),
        Node::ImageReference(x) => text.push_str(&x.alt),
        _ => {
            for child in node.children().into_iter().flatten() {
                walk(child, wikilinks, text);
            }
        }
    }
}

/// Every `.md` and `.mdx` file under `dir`: depth first, each folder's names in byte order.
/// A folder or file that can't be looked at is skipped, as the Node core did.
pub fn find_tales(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk_dir(dir, &mut found);
    found
}

fn walk_dir(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    for path in paths {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk_dir(&path, found);
        } else if is_tale_file(&path) {
            found.push(path);
        }
    }
}

fn is_tale_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("mdx"))
}

/// Read every tale under `dir`, in the order [`find_tales`] gives.
pub fn read_tales(dir: &Path) -> io::Result<Vec<Tale>> {
    find_tales(dir)
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path)?;
            let raw = String::from_utf8_lossy(&bytes);
            Ok(parse_tale(&relative_file(dir, &path), &raw))
        })
        .collect()
}

fn relative_file(dir: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(dir).unwrap_or(path);
    let parts: Vec<_> = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    // slugFromPath, builder.test.ts
    #[test]
    fn slug_is_the_file_name_without_extension() {
        assert_eq!(slug_from_path("/path/to/my-post.md"), "my-post");
        assert_eq!(slug_from_path("post.mdx"), "post");
        assert_eq!(slug_from_path("/deep/nested/file.md"), "file");
        assert_eq!(slug_from_path("a.b.md"), "a.b");
    }

    fn body(md: &str) -> Body {
        read_body(md).unwrap_or_else(|| unreachable!("CommonMark always parses"))
    }

    fn slugs(md: &str) -> Vec<String> {
        body(md).wikilinks.into_iter().map(|l| l.slug).collect()
    }

    // remarkWikilinks, wikilinks.test.ts
    #[test]
    fn links_in_text() {
        assert_eq!(slugs("Check out [[my-post]] for details."), ["my-post"]);
        assert_eq!(slugs("See [[alpha]] and [[beta|B]]"), ["alpha", "beta"]);
    }

    #[test]
    fn no_links_in_fenced_code() {
        assert_eq!(
            slugs("Before\n\n```\n[[not-a-link]]\n```\n\nAfter [[real-link]]."),
            ["real-link"]
        );
    }

    #[test]
    fn no_links_in_inline_code() {
        assert_eq!(
            slugs("Use `[[not-a-link]]` syntax to link. See [[real-link]]."),
            ["real-link"]
        );
    }

    #[test]
    fn no_links_in_html() {
        // A block of HTML is all HTML. Inline, only the tags are: the text between them is text.
        assert_eq!(
            slugs("<div>[[in-html]]</div>\n\nText <span>[[between-tags]]</span> [[real]]"),
            ["between-tags", "real"]
        );
    }

    #[test]
    fn no_link_from_a_markdown_link() {
        assert!(slugs("Just a normal paragraph with [regular](link).").is_empty());
    }

    // remarkReadingTime, reading-time.test.ts
    #[test]
    fn reading_time_of_a_short_post() {
        let rt = body("Hello world, this is a test.").reading_time;
        assert_eq!((rt.minutes, rt.text.as_str()), (1, "1 min read"));
        assert!(rt.words > 0);
    }

    #[test]
    fn reading_time_of_a_longer_post() {
        let words: Vec<String> = (0..500).map(|i| format!("word{i}")).collect();
        let rt = body(&words.join(" ")).reading_time;
        assert_eq!((rt.minutes, rt.words), (3, 500));
    }

    #[test]
    fn reading_time_ignores_markdown_syntax() {
        // `HeadingBold` is one word: the heading and the paragraph join (oddity 9).
        let rt = body("# Heading\n\n**Bold text** and *italic* with [links](url).").reading_time;
        assert_eq!((rt.minutes, rt.words), (1, 6));
    }

    // Oddity 9, kept on purpose: paragraphs join with no space, and HTML comments count.
    #[test]
    fn reading_time_miscounts_like_the_node_core() {
        assert_eq!(body("One two.\n\nThree four.").reading_time.words, 3);
        assert_eq!(body("<!-- a comment -->\n\nWord").reading_time.words, 4);
        assert_eq!(
            body("").reading_time,
            calculate_reading_time(0, WORDS_PER_MINUTE)
        );
    }

    #[test]
    fn a_link_counts_as_its_display_text() {
        assert_eq!(body("See [[a|three more words]] now").reading_time.words, 5);
    }

    #[test]
    fn hash_is_16_hex_characters_of_the_whole_file() {
        let tale = parse_tale("a.md", "---\ntitle: A\ndate: 2026-01-01\n---\nBody\n");
        assert_eq!(tale.content_hash.len(), 16);
        assert!(
            tale.content_hash
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }
}
