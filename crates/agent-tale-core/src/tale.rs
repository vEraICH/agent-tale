//! Reading one tale, and finding the tales in a folder. The file-level part of
//! `packages/core/src/graph/builder.ts`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use markdown::mdast::Node;
use markdown::{Constructs, ParseOptions};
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
    /// The whole file as read, frontmatter included: what a reader gets as the tale's markdown.
    pub raw: String,
    pub frontmatter: Result<Frontmatter, FrontmatterError>,
    /// What the body holds. `None` when the frontmatter could not be read, so the body was not
    /// read either.
    pub body: Option<Body>,
}

/// What the body of a tale holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    /// The markdown after the frontmatter, as written.
    pub markdown: String,
    /// The markdown read once, with [`parse_options`]: the core takes its wikilinks and words
    /// from this tree, and the renderer writes the page from it.
    pub tree: Node,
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
        raw: raw.to_owned(),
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

/// How every tale's body is read, by the core and by the pages alike: CommonMark with the common
/// extras of GitHub (tables, footnotes, strikethrough, task lists, bare web addresses as links).
/// MDX is off, and so is frontmatter: the core splits that off itself. Nothing else in the
/// workspace builds parse options, so a link on a page is exactly a link in the graph.
pub fn parse_options() -> ParseOptions {
    ParseOptions {
        constructs: Constructs {
            frontmatter: false,
            ..Constructs::gfm()
        },
        ..ParseOptions::gfm()
    }
}

/// Read a body (the markdown after the frontmatter) with [`parse_options`], and walk it once:
/// wikilinks from the text, and the text for the word count. `None` only if the markdown can't
/// be read, which can't happen while MDX is off.
pub fn read_body(markdown: &str) -> Option<Body> {
    let tree = markdown::to_mdast(markdown, &parse_options()).ok()?;
    let mut wikilinks = Vec::new();
    let mut text = String::new();
    walk(&tree, &mut wikilinks, &mut text);
    Some(Body {
        markdown: markdown.to_owned(),
        tree,
        wikilinks,
        reading_time: calculate_reading_time(count_words(&text), WORDS_PER_MINUTE),
    })
}

/// The wikilinks step, then the text for the word count: text, inline code, code blocks and image
/// alt text, with a space around every block so that two paragraphs never join into one word,
/// and a space for a forced line break (`Break`), which separates words just as a block does.
/// A link counts as its display text. HTML, block or inline, comments included, is not counted.
/// (Node counted HTML and joined blocks with nothing between them.)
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
        Node::Html(_) => {}
        Node::Break(_) => text.push(' '),
        Node::InlineCode(x) => text.push_str(&x.value),
        Node::Code(x) => {
            text.push(' ');
            text.push_str(&x.value);
            text.push(' ');
        }
        Node::Image(x) => text.push_str(&x.alt),
        Node::ImageReference(x) => text.push_str(&x.alt),
        _ => {
            let block = is_block(node);
            if block {
                text.push(' ');
            }
            for child in node.children().into_iter().flatten() {
                walk(child, wikilinks, text);
            }
            if block {
                text.push(' ');
            }
        }
    }
}

/// Nodes that stand on their own lines, so their words never run into a neighbour's.
fn is_block(node: &Node) -> bool {
    matches!(
        node,
        Node::Root(_)
            | Node::Blockquote(_)
            | Node::FootnoteDefinition(_)
            | Node::List(_)
            | Node::ListItem(_)
            | Node::Heading(_)
            | Node::Paragraph(_)
            | Node::Table(_)
            | Node::TableRow(_)
            | Node::TableCell(_)
            | Node::ThematicBreak(_)
            | Node::Definition(_)
    )
}

/// A tale's body: the text after its frontmatter, unchanged, split the way the core reads it.
pub fn body_of(raw: &str) -> &str {
    crate::matter::split(raw).content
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

/// Whether a file is read as a tale (or an author): by its name, `.md` or `.mdx` in any case.
pub fn is_tale_file(path: &Path) -> bool {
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

pub(crate) fn relative_file(dir: &Path, path: &Path) -> String {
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
        // Heading, Bold, text, and, italic, with, links. (Node said 6: `HeadingBold`, oddity 9.)
        let rt = body("# Heading\n\n**Bold text** and *italic* with [links](url).").reading_time;
        assert_eq!((rt.minutes, rt.words), (1, 7));
    }

    fn words(md: &str) -> u64 {
        body(md).reading_time.words
    }

    // Fix E (rust-02b): blocks are separate, and HTML is not counted.
    #[test]
    fn two_paragraphs_never_join_into_one_word() {
        assert_eq!(words("One two.\n\nThree four."), 4);
        assert_eq!(words("# Heading\nText"), 2);
        assert_eq!(words("- one\n- two\n\n> three\n\nfour"), 4);
        assert_eq!(words("end\n\n```\ncode here\n```\nnext"), 4);
        assert_eq!(words("word\n\n---\n\nword"), 2);
    }

    #[test]
    fn html_is_not_counted() {
        assert_eq!(words("<!-- a comment -->\n\nWord"), 1);
        assert_eq!(words("<div>\nblock html words\n</div>\n\nWord"), 1);
        assert_eq!(words("A <!-- inline comment --> b"), 2);
        // Only the tags are HTML: the text between them is text.
        assert_eq!(words("<span>two words</span>"), 2);
    }

    #[test]
    fn still_counted_inline_code_code_alt_text_and_links() {
        assert_eq!(
            words("Use `cargo test` with ![an alt text](x.png) and [a link](y)."),
            10
        );
        assert_eq!(words("**Bold**and*em* `code`"), 2);
    }

    #[test]
    fn an_empty_body_is_zero_words_and_one_minute() {
        assert_eq!(
            body("").reading_time,
            calculate_reading_time(0, WORDS_PER_MINUTE)
        );
        assert_eq!(body("").reading_time.text, "1 min read");
    }

    // rust-03a, 1a: a forced line break separates words (Node joined them).
    #[test]
    fn a_hard_line_break_separates_two_words() {
        assert_eq!(words("end of line.  \nNext line"), 5);
        assert_eq!(words("end of line.\\\nNext line"), 5);
        assert_eq!(words("**bold**  \n*em*"), 2);
    }

    // rust-03a, 1c: the common extras (GFM) are on.
    #[test]
    fn table_cells_and_rows_are_separate_blocks() {
        assert_eq!(words("| one | two |\n|---|---|\n| three | four |"), 4);
    }

    #[test]
    fn a_footnote_is_its_own_block_and_its_mark_is_no_word() {
        assert_eq!(words("Text[^1] more.\n\n[^1]: A note here."), 5);
    }

    #[test]
    fn a_task_list_checkbox_is_no_word() {
        assert_eq!(words("- [ ] one\n- [x] two"), 2);
    }

    #[test]
    fn strikethrough_and_bare_web_addresses_still_count() {
        assert_eq!(words("~~gone~~ word, see www.example.com now"), 5);
    }

    #[test]
    fn a_bare_web_address_is_a_link_not_text_so_it_holds_no_wikilink() {
        assert_eq!(slugs("see https://example.com/[[x]] and [[y]]"), ["y"]);
    }

    /// Known limit, recorded and not solved: in a table, the `|` of `[[slug|text]]` ends the cell.
    /// In a body row the link is cut in two (`[[target-a` and `Target]]`) and is no wikilink. In
    /// the header row the cells then outnumber the delimiter row's, so it is no table at all, just
    /// a paragraph, and the link survives. Writing `\|` keeps the link in either place.
    #[test]
    fn a_wikilink_with_text_inside_a_table_cell() {
        assert!(slugs("| a | b |\n|---|---|\n| [[target-a|Target]] | d |").is_empty());
        assert_eq!(
            slugs("| [[target-a|Target]] | b |\n|---|---|\n| c | d |"),
            ["target-a"]
        );
        let escaped = body("| a | b |\n|---|---|\n| [[target-a\\|Target]] | d |");
        let links: Vec<_> = escaped
            .wikilinks
            .iter()
            .map(|l| (l.slug.as_str(), l.display_text.as_str()))
            .collect();
        assert_eq!(links, [("target-a", "Target")]);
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
