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

// ─── Oddities the reference cannot show ───

/// JavaScript's `Map.set`: the first place, the last data. The first file's links stay edges.
#[test]
fn a_slug_seen_twice_keeps_its_first_place_and_its_last_data() {
    let tale = |file: &str, title: &str, body: &str| {
        agent_tale_core::parse_tale(
            file,
            &format!("---\ntitle: {title}\ndate: 2026-01-01\n---\n{body}"),
        )
    };
    let tales = [
        tale("a/x.md", "First", "[[y]]"),
        tale("y.md", "Y", ""),
        tale("b/x.md", "Second", ""),
    ];
    let g = Graph::from_tales(&tales, "posts");
    let order: Vec<_> = g
        .nodes()
        .iter()
        .map(|n| {
            (
                n.slug.as_str(),
                n.title.as_str(),
                n.file_path.as_str(),
                n.out_degree,
            )
        })
        .collect();
    assert_eq!(order, [("x", "Second", "b/x.md", 0), ("y", "Y", "y.md", 0)]);
    assert_eq!(targets(&g, "x"), ["y"]);
    assert_eq!(degrees(&g, "y"), (1, 0));
}
