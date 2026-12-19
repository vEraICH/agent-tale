//! The graph: tales are nodes, wikilinks are edges. Port of `packages/core/src/graph/builder.ts`.
//!
//! The rules, and where they differ from the Node core (see `reference/README.md`):
//!
//! - A tale whose frontmatter breaks the rules, or can't be read, is not in the graph: no node,
//!   no edges. Its error is reported, and a link to it is a broken link. (Node made a node and
//!   edges for it.) Stopping a build is the caller's job: see [`Graph::any_tale_failed`].
//! - A link from a tale to itself makes no edge and counts in no degree. It is still in the
//!   tale's `wikilinks`. (Node made an edge, so such a tale was never an orphan.)
//! - A node carries its tale's reading time. (Node computed it and threw it away.)
//! - Two files with one slug are an error. The first file read keeps the slug; every later one
//!   is left out of the graph, with a [`ErrorKind::DuplicateSlug`] error naming both files. The
//!   first file keeps the slug even if its own frontmatter fails, so then neither is in the
//!   graph. (Node merged them into one node, silently.)
//! - Several links from one tale to another make one edge, with the first link's text as its
//!   context. A degree counts tales, not links: out-degree is the number of other tales linked
//!   to (existing or not), in-degree the number of tales linking in. Every link is still in the
//!   tale's `wikilinks`. (Node made an edge per link and counted each.)
//! - A broken link is one error per tale and missing target, however often the tale names it.
//!   (Node reported every link.)
//! - A withdrawn tale (its latest revision is a withdrawal) is a node, but its own links make no
//!   edges and no broken-link errors: its text is shown nowhere, so neither are the links in it
//!   (D28). Links to it from other tales stay. (Node had no withdrawal.)

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::date::Date;
use crate::frontmatter::{FrontmatterError, TaleType};
use crate::reading_time::ReadingTime;
use crate::tale::{Tale, read_tales};

/// A tale in the graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub slug: String,
    pub title: String,
    pub description: Option<String>,
    pub collection: String,
    pub file_path: String,
    pub content_hash: String,
    pub date: Date,
    pub tags: Vec<String>,
    pub agent: Option<String>,
    #[serde(rename = "type")]
    pub kind: TaleType,
    pub in_degree: usize,
    pub out_degree: usize,
    /// `None` only if the markdown could not be read (see [`ErrorKind::Parse`]).
    pub reading_time: Option<ReadingTime>,
}

/// A link from one tale to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub source: String,
    /// May name a tale that does not exist: see [`ErrorKind::BrokenLink`].
    pub target: String,
    pub link_type: LinkType,
    /// The link as written.
    pub context: String,
}

/// How an edge was made. Only wikilinks make edges today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkType {
    Wikilink,
}

/// Something wrong with a tale, found while building.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildError {
    pub file: String,
    pub slug: String,
    #[serde(rename = "type")]
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorKind {
    /// The frontmatter broke the rules. The tale is not in the graph.
    Frontmatter,
    /// The frontmatter (or the markdown) could not be read. With unreadable frontmatter the tale
    /// is not in the graph.
    Parse,
    /// A wikilink to a tale that does not exist.
    BrokenLink,
    /// A file whose slug an earlier file already has. It is not in the graph.
    DuplicateSlug,
}

/// Nodes, edges and what went wrong, with indexes for traversal (see `traverse.rs`).
#[derive(Debug, Clone)]
pub struct Graph {
    pub(crate) nodes: Vec<GraphNode>,
    pub(crate) by_slug: HashMap<String, usize>,
    pub(crate) edges: Vec<GraphEdge>,
    pub(crate) errors: Vec<BuildError>,
    /// Slug to the edges that leave it, then the edges that reach it; in edge order.
    pub(crate) outgoing: HashMap<String, Vec<usize>>,
    pub(crate) incoming: HashMap<String, Vec<usize>>,
}

/// Read every tale under `dir` and build their graph, in the collection `posts`.
pub fn build_graph(dir: &Path) -> io::Result<Graph> {
    Ok(Graph::from_tales(&read_tales(dir)?, "posts"))
}

impl Graph {
    /// Build the graph of these tales, in this order.
    pub fn from_tales(tales: &[Tale], collection: &str) -> Self {
        let mut nodes: Vec<GraphNode> = Vec::new();
        let mut by_slug = HashMap::new();
        let mut edges = Vec::new();
        let mut errors = Vec::new();
        // (source, target) of every edge made.
        let mut pairs: HashSet<(String, String)> = HashSet::new();
        // The file that has each slug: the first one read, whether it passes or not.
        let mut owners: HashMap<&str, &str> = HashMap::new();

        for tale in tales {
            let error = |kind, message| BuildError {
                file: tale.file.clone(),
                slug: tale.slug.clone(),
                kind,
                message,
            };
            match owners.entry(&tale.slug) {
                Entry::Occupied(first) => {
                    errors.push(error(
                        ErrorKind::DuplicateSlug,
                        format!(
                            "Duplicate slug \"{}\": {} was read first and keeps it; {} is left out",
                            tale.slug,
                            first.get(),
                            tale.file
                        ),
                    ));
                    continue;
                }
                Entry::Vacant(slot) => {
                    slot.insert(&tale.file);
                }
            }
            let fm = match &tale.frontmatter {
                Ok(fm) => fm,
                Err(FrontmatterError::Unreadable(message)) => {
                    errors.push(error(
                        ErrorKind::Parse,
                        format!("Failed to parse frontmatter: {message}"),
                    ));
                    continue;
                }
                Err(FrontmatterError::Invalid { issues, .. }) => {
                    let described: Vec<String> = issues.iter().map(|i| i.describe()).collect();
                    errors.push(error(ErrorKind::Frontmatter, described.join("; ")));
                    continue;
                }
            };
            let mut node = GraphNode {
                slug: tale.slug.clone(),
                title: fm.title.clone(),
                description: fm.description.clone(),
                collection: collection.to_owned(),
                file_path: tale.file.clone(),
                content_hash: tale.content_hash.clone(),
                date: fm.date,
                tags: fm.tags.clone(),
                agent: fm.agent.clone(),
                kind: fm.kind,
                in_degree: 0,
                out_degree: 0,
                reading_time: tale.body.as_ref().map(|b| b.reading_time.clone()),
            };
            let links = match &tale.body {
                Some(body) => body.wikilinks.as_slice(),
                None => {
                    errors.push(error(
                        ErrorKind::Parse,
                        "Failed to parse markdown".to_owned(),
                    ));
                    &[]
                }
            };
            let withdrawn = fm.withdrawn().is_some();
            let links: Vec<_> = links
                .iter()
                .filter(|l| l.slug != tale.slug && !withdrawn)
                .collect();
            node.out_degree = links
                .iter()
                .map(|l| l.slug.as_str())
                .collect::<HashSet<_>>()
                .len();
            by_slug.insert(tale.slug.clone(), nodes.len());
            nodes.push(node);
            for link in links {
                if pairs.insert((tale.slug.clone(), link.slug.clone())) {
                    edges.push(GraphEdge {
                        source: tale.slug.clone(),
                        target: link.slug.clone(),
                        link_type: LinkType::Wikilink,
                        context: link.raw.clone(),
                    });
                }
            }
        }

        for edge in &edges {
            if let Some(&i) = by_slug.get(&edge.target) {
                nodes[i].in_degree += 1;
            }
        }
        // One edge per (source, target), so one error per tale and missing target.
        for edge in &edges {
            if !by_slug.contains_key(&edge.target) {
                errors.push(BuildError {
                    file: by_slug
                        .get(&edge.source)
                        .map_or_else(|| edge.source.clone(), |&i| nodes[i].file_path.clone()),
                    slug: edge.source.clone(),
                    kind: ErrorKind::BrokenLink,
                    message: format!(
                        "Broken wikilink: [[{}]] — target does not exist",
                        edge.target
                    ),
                });
            }
        }

        let mut outgoing: HashMap<String, Vec<usize>> = HashMap::new();
        let mut incoming: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, edge) in edges.iter().enumerate() {
            outgoing.entry(edge.source.clone()).or_default().push(i);
            incoming.entry(edge.target.clone()).or_default().push(i);
        }
        Self {
            nodes,
            by_slug,
            edges,
            errors,
            outgoing,
            incoming,
        }
    }

    /// Every node, in the order its file was read.
    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    pub fn node(&self, slug: &str) -> Option<&GraphNode> {
        self.by_slug.get(slug).map(|&i| &self.nodes[i])
    }

    /// Every edge, in the order the links were found.
    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }

    /// Problems in the order found: frontmatter and parse errors, file by file, then broken links.
    pub fn errors(&self) -> &[BuildError] {
        &self.errors
    }

    /// The errors of tales that could not be read, broke the rules or repeat a slug: every tale
    /// left out of the graph, and any tale whose markdown could not be read. Broken links are not
    /// among them.
    pub fn failed_tales(&self) -> impl Iterator<Item = &BuildError> {
        self.errors.iter().filter(|e| {
            matches!(
                e.kind,
                ErrorKind::Frontmatter | ErrorKind::Parse | ErrorKind::DuplicateSlug
            )
        })
    }

    /// Did any tale fail? A build should stop if so; the graph holds only the tales that passed.
    pub fn any_tale_failed(&self) -> bool {
        self.failed_tales().next().is_some()
    }
}
