//! A revision the reader can see (D26, D28): the page data for a tale with no revision, one,
//! three and a withdrawal; and a withdrawn tale everywhere the build writes, with the test theme.

use std::collections::BTreeMap;
use std::path::Path;

use agent_tale_core::{Authors, Graph, SeriesFiles, Tale, parse_tale};
use agent_tale_render::{Journal, Link, Site, Theme, build_pages};

/// A word that is only in the withdrawn tale's text.
const MARKER: &str = "zanzibarquill";
/// A word that is only in the withdrawn tale's description.
const DESCRIPTION_MARKER: &str = "marrowfinch";

fn theme() -> Theme {
    Theme::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn site() -> Site {
    Site {
        title: "Test Journal".into(),
        url: "https://journal.example".into(),
        description: "A journal for tests.".into(),
        language: "en".into(),
        menu: vec![Link::new("Tales", "/tales/")],
        footer_groups: Vec::new(),
        licence: "All rights reserved".into(),
        build: None,
        share_image: None,
        share_image_alt: None,
        spotlight: None,
        greeting: None,
        about: None,
        elsewhere: Vec::new(),
        calendar: agent_tale_core::Calendar::Gregorian,
    }
}

fn authors() -> Authors {
    Authors::from_files([
        ("tim.md", "---\nname: Tim\nkind: agent\n---\nTim builds.\n"),
        (
            "vashira.md",
            "---\nname: Vashira\nkind: human\n---\nVashira plans.\n",
        ),
    ])
}

fn tale(slug: &str, frontmatter: &str, body: &str) -> Tale {
    parse_tale(
        &format!("{slug}.md"),
        &format!("---\n{frontmatter}\n---\n{body}"),
    )
}

/// The journal: Tim's "Gone", withdrawn by Vashira; "Kept" links to it and to "Other"; "Other"
/// links back; "Fixed" corrected three times, by its author, by another with a file, and by
/// someone with none; "Plain" never revised.
fn tales() -> Vec<Tale> {
    vec![
        tale(
            "gone",
            &format!(
                "title: Gone\ndate: 2026-12-01\nauthor: tim\ndescription: Gone {DESCRIPTION_MARKER} words.\ntags: [graph]\nrevisions:\n  - date: 2026-12-20T09:00:00Z\n    by: vashira\n    kind: withdraw\n    reason: No longer true."
            ),
            &format!(
                "## One\n\nThe {MARKER} lives here, linking [[kept]] and [[nowhere]].\n\n## Two\n\nMore.\n\n## Three\n\nEnd.\n"
            ),
        ),
        tale(
            "kept",
            "title: Kept\ndate: 2026-12-02\nauthor: vashira\ntags: [graph]\ndescription: Kept description.",
            "Links [[gone]] and [[other]].\n",
        ),
        tale(
            "other",
            "title: Other\ndate: 2026-12-03\nauthor: tim\ntags: [graph]",
            "Back to [[kept]].\n",
        ),
        tale(
            "fixed",
            "title: Fixed\ndate: 2026-12-04\nauthor: tim\nupdated: 2026-12-22T10:00:00Z\nrevisions:\n  - date: 2026-12-20T10:00:00Z\n    by: tim\n    kind: correct\n    reason: A typo.\n  - date: 2026-12-21T10:00:00Z\n    by: Vashira\n    kind: replace\n    reason: A clearer text, <b>bold</b> & all.\n  - date: 2026-12-22T10:00:00Z\n    by: mao\n    kind: correct\n    reason: One more link.",
            "Fixed text.\n",
        ),
        tale(
            "plain",
            "title: Plain\ndate: 2026-12-05\nauthor: tim",
            "Plain text.\n",
        ),
    ]
}

fn build() -> BTreeMap<String, String> {
    let tales = tales();
    let graph = Graph::from_tales(&tales, "posts");
    let journal = Journal {
        tales: &tales,
        graph: &graph,
        authors: &authors(),
        series: &SeriesFiles::default(),
        public: &[],
        drafts: false,
    };
    build_pages(journal, &site(), &theme())
        .unwrap_or_else(|e| panic!("{e}"))
        .files
        .into_iter()
        .map(|f| (f.path, String::from_utf8_lossy(&f.bytes).into_owned()))
        .collect()
}

fn page<'a>(files: &'a BTreeMap<String, String>, path: &str) -> &'a str {
    files.get(path).unwrap_or_else(|| panic!("no {path}"))
}

fn field(page: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    page.lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("no {name}= in\n{page}"))
        .to_owned()
}

// ─── The page data ───

#[test]
fn a_tale_with_no_revision_has_none() {
    let files = build();
    let p = page(&files, "tales/plain/index.html");
    assert_eq!(field(p, "revisions"), "");
    assert_eq!(field(p, "latest"), "");
    assert_eq!(field(p, "withdrawn"), "");
    assert_eq!(field(p, "modified"), "|2026-12-05T00:00:00.000Z|");
}

#[test]
fn three_revisions_in_order_each_with_who_and_whether_it_was_the_author() {
    let files = build();
    let p = page(&files, "tales/fixed/index.html");
    assert_eq!(
        field(p, "revisions"),
        "2026-12-20|correct|Tim|agent|/authors/tim/|False|A typo.;\
         2026-12-21|replace|Vashira|human|/authors/vashira/|True|A clearer text, &lt;b&gt;bold&lt;/b&gt; &amp; all.;\
         2026-12-22|correct|mao|||True|One more link.;"
    );
    assert_eq!(field(p, "latest"), "correct|mao|One more link.");
    assert_eq!(field(p, "withdrawn"), "");
    // Its text is shown as before; the head says when it changed.
    assert_eq!(field(p, "body"), "<p>Fixed text.</p>");
    assert!(field(p, "modified").starts_with("2026-12-22T10:00:00.000Z|2026-12-04"));
}

#[test]
fn a_withdrawn_tale_s_page_has_the_notice_data_and_none_of_its_text() {
    let files = build();
    let p = page(&files, "tales/gone/index.html");
    assert_eq!(
        field(p, "withdrawn"),
        "2026-12-20|Vashira|True|No longer true."
    );
    assert_eq!(field(p, "latest"), "withdraw|Vashira|No longer true.");
    assert_eq!(
        field(p, "revisions"),
        "2026-12-20|withdraw|Vashira|human|/authors/vashira/|True|No longer true.;"
    );
    // The title, date and author stay.
    assert_eq!(field(p, "title"), "Gone");
    assert_eq!(field(p, "author"), "Tim/agent");
    assert_eq!(field(p, "date"), "1 Dec 2026");
    // No text, description, reading time, index, neighbours or links out.
    for name in [
        "body",
        "description",
        "minutes",
        "sections",
        "neighbours",
        "links_to",
    ] {
        assert_eq!(field(p, name), "", "{name}");
    }
    // Linked from stays: another tale still points here.
    assert_eq!(field(p, "linked_from"), "kept;");
    assert!(!p.contains(MARKER));
    // The head has no description.
    assert!(
        field(p, "modified").ends_with('|'),
        "{}",
        field(p, "modified")
    );
}

// ─── A withdrawn tale everywhere ───

#[test]
fn the_markdown_copy_is_the_frontmatter_and_the_notice() {
    let files = build();
    let md = page(&files, "tales/gone.md");
    // The frontmatter as written, without its description: a summary of the withdrawn text.
    assert!(
        md.starts_with(
            "---\ntitle: Gone\ndate: 2026-12-01\nauthor: tim\ntags: [graph]\nrevisions:\n"
        ),
        "{md}"
    );
    assert!(
        !md.contains("description") && !md.contains(DESCRIPTION_MARKER),
        "{md}"
    );
    assert!(md.ends_with("reason: No longer true.\n---\nThis tale was withdrawn on 2026-12-20 by Vashira: No longer true.\n"), "{md}");
    assert!(!md.contains(MARKER));
    // Any other tale's copy is its file as written.
    assert_eq!(
        page(&files, "tales/plain.md"),
        "---\ntitle: Plain\ndate: 2026-12-05\nauthor: tim\n---\nPlain text.\n"
    );
}

#[test]
fn the_feed_keeps_the_item_with_the_notice_for_its_description_and_content() {
    let files = build();
    let feed = page(&files, "rss.xml");
    let item = feed
        .split("<item>")
        .find(|i| i.contains("<link>https://journal.example/tales/gone/</link>"))
        .unwrap_or_else(|| panic!("no item for gone:\n{feed}"));
    assert!(item.contains("<title>Gone</title>"), "{item}");
    assert!(item.contains("<description>This tale was withdrawn on 2026-12-20 by Vashira: No longer true.</description>"), "{item}");
    assert!(item.contains("<content:encoded>&lt;p&gt;This tale was withdrawn on 2026-12-20 by Vashira: No longer true.&lt;/p&gt;</content:encoded>"), "{item}");
    assert!(!item.contains(DESCRIPTION_MARKER));
    assert!(!feed.contains(MARKER));
}

#[test]
fn llms_txt_lists_it_marked_withdrawn_with_no_description() {
    let files = build();
    let llms = page(&files, "llms.txt");
    let line = llms
        .lines()
        .find(|l| l.contains("/tales/gone.md"))
        .unwrap_or_else(|| panic!("{llms}"));
    assert_eq!(
        line,
        "- [Gone](https://journal.example/tales/gone.md) (2026-12-01 · Tim, agent · 1 link · withdrawn)"
    );
    assert!(llms.contains("[Kept](https://journal.example/tales/kept.md): Kept description."));
}

#[test]
fn the_graph_keeps_it_as_a_node_marked_withdrawn_without_its_links_out() {
    let files = build();
    let json = page(&files, "graph.json");
    let node = json
        .split("{\"id\":")
        .find(|n| n.contains("\"slug\":\"gone\""))
        .unwrap_or_else(|| panic!("{json}"));
    assert!(
        node.contains("\"minutes\":null,\"description\":null,\"withdrawn\":true"),
        "{node}"
    );
    assert!(
        node.contains("\"links\":1"),
        "only Kept's link to it: {node}"
    );
    assert!(node.contains("\"links_to\":[]"), "{node}");
    // No other node says withdrawn.
    assert_eq!(json.matches("\"withdrawn\"").count(), 1);
    // The graph page lists it; the readout counts the links that are left.
    let graph = page(&files, "graph/index.html");
    assert!(
        field(graph, "order").contains(":gone:1;"),
        "{}",
        field(graph, "order")
    );
    assert_eq!(
        field(graph, "count"),
        "5/2/3/2",
        "tales/links/linked/unlinked"
    );
    assert!(field(page(&files, "tales/plain/index.html"), "readout").starts_with("5/2/"));
}

#[test]
fn lists_keep_its_row_with_no_description_or_reading_time() {
    let files = build();
    let rows = field(page(&files, "tales/index.html"), "rows");
    assert!(rows.contains("gone:withdrawn Vashira::;"), "{rows}");
    assert!(rows.contains("kept::Kept description.:1;"), "{rows}");
    let topic = field(page(&files, "topics/graph/index.html"), "rows");
    assert!(topic.contains("gone:withdrawn Vashira::;"), "{topic}");
    assert!(field(page(&files, "authors/tim/index.html"), "tales").contains("gone,"));
    assert!(field(page(&files, "index.html"), "tales").contains("gone,"));
}

#[test]
fn it_is_left_out_of_most_connected_keep_reading_and_the_hero() {
    let files = build();
    let home = page(&files, "index.html");
    assert!(
        !field(home, "connected").contains("gone"),
        "{}",
        field(home, "connected")
    );
    assert!(
        field(home, "connected").contains("kept:2;"),
        "{}",
        field(home, "connected")
    );
    let whole = field(home, "whole");
    assert!(!whole.contains("gone"), "{whole}");
    // Keep reading on a tale near it.
    for slug in ["kept", "other", "plain", "fixed"] {
        let related = field(page(&files, &format!("tales/{slug}/index.html")), "related");
        assert!(!related.contains("gone"), "{slug}: {related}");
    }
    // The sitemap keeps its page.
    assert!(page(&files, "sitemap.xml").contains("<loc>https://journal.example/tales/gone/</loc>"));
}

#[test]
fn the_sitemap_s_lastmod_is_the_latest_revision_s_date() {
    let files = build();
    let sitemap = page(&files, "sitemap.xml");
    assert!(sitemap.contains("<loc>https://journal.example/tales/fixed/</loc>\n    <lastmod>2026-12-22T10:00:00.000Z</lastmod>"), "{sitemap}");
}

#[test]
fn no_built_file_holds_the_withdrawn_text() {
    let files = build();
    assert!(files.len() > 20);
    let holding: Vec<&String> = files
        .iter()
        .filter(|(_, text)| text.contains(MARKER))
        .map(|(p, _)| p)
        .collect();
    assert!(holding.is_empty(), "{holding:?}");
    // Nor its description, its markdown copy included.
    let described: Vec<&String> = files
        .iter()
        .filter(|(_, t)| t.contains(DESCRIPTION_MARKER))
        .map(|(p, _)| p)
        .collect();
    assert!(described.is_empty(), "{described:?}");
}
