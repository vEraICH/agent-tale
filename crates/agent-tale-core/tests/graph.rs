//! The graph from the shared fixtures. Port of `packages/core/tests/builder.test.ts` and
//! `traverse.test.ts`, which read the same folder.
//!
//! The fixtures: post-a → b, c; post-b → a; post-c → d; post-e → a tale that does not exist;
//! post-f has no links.

use std::path::{Path, PathBuf};

use agent_tale_core::{ErrorKind, Graph, LinkType, build_graph, read_tales};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/content")
}

fn graph() -> Graph {
    build_graph(&fixtures()).unwrap_or_else(|e| panic!("fixtures: {e}"))
}

fn slugs(nodes: &[&agent_tale_core::GraphNode]) -> Vec<String> {
    nodes.iter().map(|n| n.slug.clone()).collect()
}

fn targets(graph: &Graph, source: &str) -> Vec<String> {
    graph
        .edges()
        .iter()
        .filter(|e| e.source == source)
        .map(|e| e.target.clone())
        .collect()
}

fn degrees(graph: &Graph, slug: &str) -> (usize, usize) {
    graph
        .node(slug)
        .map(|n| (n.in_degree, n.out_degree))
        .unwrap_or_else(|| panic!("no node {slug}"))
}

// ─── builder.test.ts ───

#[test]
fn builds_a_graph_from_fixture_files() {
    let slugs: Vec<_> = graph().nodes().iter().map(|n| n.slug.clone()).collect();
    assert_eq!(
        slugs,
        ["post-a", "post-b", "post-c", "post-d", "post-e", "post-f"]
    );
}

#[test]
fn extracts_frontmatter() {
    let g = graph();
    let a = g.node("post-a").unwrap_or_else(|| panic!("no post-a"));
    assert_eq!(
        (a.title.as_str(), a.tags.as_slice(), a.collection.as_str()),
        (
            "Post A",
            &["test".to_owned(), "graph".to_owned()][..],
            "posts"
        )
    );
}

#[test]
fn extracts_wikilink_edges() {
    let g = graph();
    assert_eq!(targets(&g, "post-a"), ["post-b", "post-c"]);
    assert_eq!(targets(&g, "post-b"), ["post-a"]);
    assert_eq!(targets(&g, "post-c"), ["post-d"]);
}

#[test]
fn computes_degrees() {
    let g = graph();
    let expected = [
        ("post-a", (1, 2)),
        ("post-b", (1, 1)),
        ("post-c", (1, 1)),
        ("post-d", (1, 0)),
        ("post-e", (0, 1)),
        ("post-f", (0, 0)),
    ];
    for (slug, deg) in expected {
        assert_eq!(degrees(&g, slug), deg, "{slug}");
    }
}

#[test]
fn detects_broken_wikilinks() {
    let g = graph();
    let broken: Vec<_> = g
        .errors()
        .iter()
        .filter(|e| e.kind == ErrorKind::BrokenLink)
        .collect();
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0].slug, "post-e");
    assert!(broken[0].message.contains("nonexistent-post"));
}

#[test]
fn generates_content_hashes() {
    for node in graph().nodes() {
        assert_eq!(node.content_hash.len(), 16);
        assert!(
            node.content_hash
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        );
    }
}

#[test]
fn every_edge_is_a_wikilink_with_its_raw_text() {
    for edge in graph().edges() {
        assert_eq!(edge.link_type, LinkType::Wikilink);
        assert!(
            edge.context.starts_with("[[") && edge.context.ends_with("]]"),
            "{}",
            edge.context
        );
    }
}

#[test]
fn uses_a_custom_collection_name() {
    let tales = read_tales(&fixtures()).unwrap_or_else(|e| panic!("{e}"));
    for node in Graph::from_tales(&tales, "notes").nodes() {
        assert_eq!(node.collection, "notes");
    }
}

#[test]
fn bidirectional_links() {
    let g = graph();
    assert!(targets(&g, "post-a").contains(&"post-b".to_owned()));
    assert!(targets(&g, "post-b").contains(&"post-a".to_owned()));
}

#[test]
fn agent_is_none_when_absent() {
    assert!(graph().nodes().iter().all(|n| n.agent.is_none()));
}

#[test]
fn a_missing_folder_is_an_empty_graph() {
    let g = build_graph(&fixtures().join("no-such-folder")).unwrap_or_else(|e| panic!("{e}"));
    assert!(g.nodes().is_empty());
}

// ─── traverse.test.ts ───

#[test]
fn backlinks() {
    let g = graph();
    assert_eq!(slugs(&g.backlinks("post-a")), ["post-b"]);
    assert_eq!(slugs(&g.backlinks("post-b")), ["post-a"]);
    assert_eq!(slugs(&g.backlinks("post-d")), ["post-c"]);
    assert!(g.backlinks("post-e").is_empty());
}

#[test]
fn outlinks_leave_out_broken_links() {
    let g = graph();
    assert_eq!(slugs(&g.outlinks("post-a")), ["post-b", "post-c"]);
    assert!(g.outlinks("post-d").is_empty());
    assert!(g.outlinks("post-e").is_empty());
}

#[test]
fn related_by_links_and_tags() {
    let g = graph();
    let related = slugs(&g.related("post-a", 2));
    for slug in ["post-b", "post-c", "post-d"] {
        assert!(related.contains(&slug.to_owned()), "{slug} in {related:?}");
    }
    assert!(!related.contains(&"post-a".to_owned()));
    assert!(related.len() <= 5);
    let at = |s: &str| related.iter().position(|r| r == s);
    // post-c: link 1.0 + two shared tags 0.6; post-b: link 1.0 + one tag 0.3; post-d: two hops, 0.5.
    assert!(at("post-c") < at("post-b"));
    assert!(at("post-b") < at("post-d"));
}

#[test]
fn related_follows_backlinks_too() {
    let g = graph();
    assert_eq!(
        slugs(&g.related("post-d", 2)).first().map(String::as_str),
        Some("post-c")
    );
    assert!(slugs(&g.related("post-b", 2)).contains(&"post-a".to_owned()));
}

#[test]
fn related_is_empty_for_a_true_orphan() {
    assert!(graph().related("post-f", 2).is_empty());
}

#[test]
fn orphans() {
    assert_eq!(slugs(&graph().orphans()), ["post-f"]);
}

#[test]
fn stats() {
    let s = graph().stats();
    assert_eq!(
        (s.node_count, s.edge_count, s.orphan_count, s.clusters),
        (6, 5, 1, 3)
    );
}

// ─── The fixes of rust-02b ───

/// A tale from a file name and its whole text.
fn tale(file: &str, raw: &str) -> agent_tale_core::Tale {
    agent_tale_core::parse_tale(file, raw)
}

/// A tale with good frontmatter and this body.
fn good(slug: &str, body: &str) -> agent_tale_core::Tale {
    tale(
        &format!("{slug}.md"),
        &format!("---\ntitle: {slug}\ndate: 2026-01-01\n---\n{body}"),
    )
}

fn error_kinds(graph: &Graph) -> Vec<(String, ErrorKind)> {
    graph
        .errors()
        .iter()
        .map(|e| (e.slug.clone(), e.kind))
        .collect()
}

// Fix A: a tale with broken frontmatter is not part of the graph.

#[test]
fn a_tale_that_breaks_the_rules_has_no_node_and_no_edges() {
    let tales = [
        tale(
            "bad.md",
            "---\ntitle: Bad\ndate: someday\n---\nSee [[good]].",
        ),
        good("good", "Nothing."),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert!(g.node("bad").is_none());
    assert!(g.edges().is_empty());
    assert_eq!(degrees(&g, "good"), (0, 0));
    assert_eq!(
        error_kinds(&g),
        [("bad".to_owned(), ErrorKind::Frontmatter)]
    );
    assert_eq!(g.errors()[0].file, "bad.md");
}

#[test]
fn a_tale_whose_frontmatter_cannot_be_read_has_no_node_and_no_edges() {
    let tales = [
        tale("bad.md", "---\ntitle: [unclosed\n---\nSee [[good]]."),
        good("good", ""),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert!(g.node("bad").is_none());
    assert!(g.edges().is_empty());
    assert_eq!(error_kinds(&g), [("bad".to_owned(), ErrorKind::Parse)]);
    assert!(
        g.errors()[0]
            .message
            .starts_with("Failed to parse frontmatter: ")
    );
}

#[test]
fn a_link_to_a_tale_left_out_is_a_broken_link() {
    let tales = [
        good("good", "See [[bad]]."),
        tale("bad.md", "---\ndate: 2026-01-01\n---\nNo title."),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert_eq!(
        error_kinds(&g),
        [
            ("bad".to_owned(), ErrorKind::Frontmatter),
            ("good".to_owned(), ErrorKind::BrokenLink),
        ]
    );
    assert_eq!(
        g.errors()[1].message,
        "Broken wikilink: [[bad]] — target does not exist"
    );
    assert_eq!(degrees(&g, "good"), (0, 1));
    assert!(g.outlinks("good").is_empty());
}

#[test]
fn a_caller_can_ask_whether_any_tale_failed() {
    assert!(!graph().any_tale_failed());
    // A broken link alone is not a failed tale.
    let g = Graph::from_tales(&[good("a", "[[missing]]")], "posts");
    assert!(!g.any_tale_failed());

    let tales = [
        good("a", ""),
        tale("b.md", "---\ntitle: B\n---\n"),
        tale("c.md", "---\ntitle: [\n---\n"),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert!(g.any_tale_failed());
    let failed: Vec<_> = g.failed_tales().map(|e| e.slug.as_str()).collect();
    assert_eq!(failed, ["b", "c"]);
    assert_eq!(slugs(&g.nodes().iter().collect::<Vec<_>>()), ["a"]);
}

// Fix B: a self-link makes no edge.

#[test]
fn a_link_to_itself_makes_no_edge_and_no_degree() {
    let tales = [
        good("me", "I am [[me]], and [[me|myself]]. See [[other]]."),
        good("other", ""),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert_eq!(targets(&g, "me"), ["other"]);
    assert_eq!(degrees(&g, "me"), (0, 1));
    assert!(slugs(&g.backlinks("me")).is_empty());
    assert_eq!(slugs(&g.outlinks("me")), ["other"]);
    // The tale's own record keeps every link.
    let raws: Vec<_> = tales[0]
        .body
        .as_ref()
        .map(|b| b.wikilinks.iter().map(|w| w.raw.as_str()).collect())
        .unwrap_or_default();
    assert_eq!(raws, ["[[me]]", "[[me|myself]]", "[[other]]"]);
}

#[test]
fn a_tale_that_links_only_to_itself_is_an_orphan() {
    let tales = [good("me", "Only [[me]]."), good("other", "")];
    let g = Graph::from_tales(&tales, "posts");
    assert!(g.edges().is_empty());
    assert_eq!(degrees(&g, "me"), (0, 0));
    assert_eq!(slugs(&g.orphans()), ["me", "other"]);
    assert!(g.related("me", 2).is_empty());
    assert!(g.errors().is_empty());
    let s = g.stats();
    assert_eq!((s.edge_count, s.orphan_count, s.clusters), (0, 2, 2));
}

// Fix C: one edge per pair of tales.

#[test]
fn several_links_to_one_tale_make_one_edge_with_the_first_as_context() {
    let tales = [
        good(
            "x",
            "[[y|first]], [[y#part]] and [[y]]; [[z]], [[missing]], [[missing]].",
        ),
        good("y", ""),
        good("z", "[[y]] [[y]]"),
    ];
    let g = Graph::from_tales(&tales, "posts");
    let edges: Vec<_> = g
        .edges()
        .iter()
        .map(|e| (e.source.as_str(), e.target.as_str(), e.context.as_str()))
        .collect();
    assert_eq!(
        edges,
        [
            ("x", "y", "[[y|first]]"),
            ("x", "z", "[[z]]"),
            ("x", "missing", "[[missing]]"),
            ("z", "y", "[[y]]"),
        ]
    );
    // Out-degree counts distinct targets, the missing one included; in-degree counts sources.
    assert_eq!(degrees(&g, "x"), (0, 3));
    assert_eq!(degrees(&g, "y"), (2, 0));
    assert_eq!(degrees(&g, "z"), (1, 1));
    assert_eq!(slugs(&g.backlinks("y")), ["x", "z"]);
    assert_eq!(slugs(&g.outlinks("x")), ["y", "z"]);
    assert_eq!(g.stats().edge_count, 4);
    // The tale's own record keeps every mention.
    assert_eq!(tales[0].body.as_ref().map(|b| b.wikilinks.len()), Some(6));
}

// Fix D: a broken link is reported once per tale and missing target.

#[test]
fn a_broken_link_is_one_error_per_tale_and_missing_target() {
    let tales = [
        good("x", "[[gone]] [[gone|again]] [[also-gone]] [[gone#part]]"),
        good("y", "[[gone]]"),
    ];
    let g = Graph::from_tales(&tales, "posts");
    let broken: Vec<_> = g
        .errors()
        .iter()
        .map(|e| (e.kind, e.slug.as_str(), e.file.as_str(), e.message.as_str()))
        .collect();
    assert_eq!(
        broken,
        [
            (
                ErrorKind::BrokenLink,
                "x",
                "x.md",
                "Broken wikilink: [[gone]] — target does not exist"
            ),
            (
                ErrorKind::BrokenLink,
                "x",
                "x.md",
                "Broken wikilink: [[also-gone]] — target does not exist"
            ),
            (
                ErrorKind::BrokenLink,
                "y",
                "y.md",
                "Broken wikilink: [[gone]] — target does not exist"
            ),
        ]
    );
}

// Fix F: reading time is kept on the node.

#[test]
fn a_node_carries_its_reading_time() {
    let tales = [good("x", "One two.\n\nThree [[y|four five]].")];
    let g = Graph::from_tales(&tales, "posts");
    let node = g.node("x").unwrap_or_else(|| panic!("no node x"));
    assert_eq!(
        node.reading_time,
        Some(agent_tale_core::calculate_reading_time(5, 238))
    );
    assert_eq!(
        node.reading_time,
        tales[0].body.as_ref().map(|b| b.reading_time.clone())
    );
    for node in graph().nodes() {
        assert!(
            node.reading_time.as_ref().is_some_and(|r| r.minutes >= 1),
            "{}",
            node.slug
        );
    }
}

// ─── rust-03a, 1b: two files with one slug ───

#[test]
fn a_second_file_with_the_same_slug_is_left_out_with_an_error() {
    let tales = [
        tale(
            "notes/hello.md",
            "---\ntitle: First\ndate: 2026-01-01\n---\n[[y]]",
        ),
        good("y", ""),
        tale(
            "drafts/hello.md",
            "---\ntitle: Second\ndate: 2026-01-01\n---\n[[z]] [[y]]",
        ),
        good("z", ""),
    ];
    let g = Graph::from_tales(&tales, "posts");
    let hello = g.node("hello").unwrap_or_else(|| panic!("no node hello"));
    assert_eq!(
        (hello.title.as_str(), hello.file_path.as_str()),
        ("First", "notes/hello.md")
    );
    // Only the first file's links are edges.
    assert_eq!(targets(&g, "hello"), ["y"]);
    assert_eq!(degrees(&g, "hello"), (0, 1));
    assert_eq!(degrees(&g, "z"), (0, 0));
    assert_eq!(
        slugs(&g.nodes().iter().collect::<Vec<_>>()),
        ["hello", "y", "z"]
    );

    assert_eq!(
        error_kinds(&g),
        [("hello".to_owned(), ErrorKind::DuplicateSlug)]
    );
    let error = &g.errors()[0];
    assert_eq!(error.file, "drafts/hello.md");
    assert_eq!(
        error.message,
        "Duplicate slug \"hello\": notes/hello.md was read first and keeps it; drafts/hello.md is left out"
    );
    assert!(g.any_tale_failed());
    assert_eq!(g.failed_tales().count(), 1);
}

#[test]
fn every_later_file_is_its_own_error() {
    let text = "---\ntitle: X\ndate: 2026-01-01\n---\n";
    let tales = [
        tale("a/x.md", text),
        tale("b/x.md", text),
        tale("c/x.md", text),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert_eq!(g.nodes().len(), 1);
    let files: Vec<_> = g.errors().iter().map(|e| e.file.as_str()).collect();
    assert_eq!(files, ["b/x.md", "c/x.md"]);
    assert!(
        g.errors()
            .iter()
            .all(|e| e.message.contains("a/x.md was read first"))
    );
}

#[test]
fn the_first_file_keeps_the_slug_even_when_it_fails() {
    let tales = [
        tale("a/x.md", "---\ntitle: No date\n---\n"),
        tale("b/x.md", "---\ntitle: Good\ndate: 2026-01-01\n---\n"),
        good("y", "[[x]]"),
    ];
    let g = Graph::from_tales(&tales, "posts");
    assert!(g.node("x").is_none());
    assert_eq!(
        error_kinds(&g),
        [
            ("x".to_owned(), ErrorKind::Frontmatter),
            ("x".to_owned(), ErrorKind::DuplicateSlug),
            ("y".to_owned(), ErrorKind::BrokenLink),
        ]
    );
}

#[test]
fn files_are_read_in_folder_order_so_the_first_is_predictable() {
    // `drafts/` comes before `notes/` in byte order, so drafts/hello.md is read first.
    let dir = std::env::temp_dir().join(format!("agent-tale-dup-{}", std::process::id()));
    let write = |file: &str, title: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir)).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(
            &path,
            format!("---\ntitle: {title}\ndate: 2026-01-01\n---\n"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    };
    write("notes/hello.md", "In notes");
    write("drafts/hello.md", "In drafts");
    let g = build_graph(&dir);
    std::fs::remove_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let g = g.unwrap_or_else(|e| panic!("{e}"));
    let hello = g.node("hello").unwrap_or_else(|| panic!("no node hello"));
    assert_eq!(hello.file_path, "drafts/hello.md");
    assert_eq!(g.errors()[0].file, "notes/hello.md");
}

// ─── A withdrawn tale (D28) ───

#[test]
fn a_withdrawn_tales_links_out_are_dropped_and_links_to_it_stay() {
    let tale = |slug: &str, extra: &str, body: &str| {
        agent_tale_core::parse_tale(
            &format!("{slug}.md"),
            &format!("---\ntitle: {slug}\ndate: 2026-04-01\n{extra}---\n{body}\n"),
        )
    };
    let withdrawn = "revisions:\n  - date: 2026-12-20\n    by: ann\n    kind: withdraw\n    reason: No longer true.\n";
    let corrected =
        "revisions:\n  - date: 2026-12-20\n    by: ann\n    kind: correct\n    reason: A typo.\n";
    let tales = [
        tale("gone", withdrawn, "Links [[kept]] and [[nowhere]]."),
        tale("kept", "", "Links back to [[gone]]."),
        tale("fixed", corrected, "Links [[kept]]."),
    ];
    let graph = Graph::from_tales(&tales, "posts");
    // The withdrawn tale is a node, with no links out and no broken-link error from its text.
    assert!(graph.node("gone").is_some());
    assert!(targets(&graph, "gone").is_empty());
    assert_eq!(degrees(&graph, "gone"), (1, 0));
    assert!(
        !graph
            .errors()
            .iter()
            .any(|e| e.kind == ErrorKind::BrokenLink),
        "{:?}",
        graph.errors()
    );
    // Links to it stay; a corrected tale keeps its links.
    assert_eq!(targets(&graph, "kept"), ["gone"]);
    assert_eq!(targets(&graph, "fixed"), ["kept"]);
    assert_eq!(degrees(&graph, "kept"), (1, 1));
}
