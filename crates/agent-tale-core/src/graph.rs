//! The graph: tales are nodes, wikilinks are edges. Port of `packages/core/src/graph/builder.ts`.
//!
//! Kept as the Node core had it, oddities included (see `reference/README.md`):
//!
//! - Two tales with one slug make one node: it keeps the place of the first, and the data of the
//!   last (JavaScript's `Map.set`).
//! - A tale whose frontmatter breaks the rules is still a node, with no date, no description, no
//!   tags and no agent, titled by its raw `title` or else its slug. Its links are still edges.
//! - Two links to one tale are two edges, counted twice in every degree.
//! - Each broken link is its own error, even to the same missing tale.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::date::Date;
use crate::frontmatter::{FrontmatterError, TaleType};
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
    /// `None` when the frontmatter broke the rules. The Node core used the time of the build.
    pub date: Option<Date>,
    pub tags: Vec<String>,
    pub agent: Option<String>,
    #[serde(rename = "type")]
    pub kind: TaleType,
    pub in_degree: usize,
    pub out_degree: usize,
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
    /// The frontmatter broke the rules. The tale is still a node.
    Frontmatter,
    /// The file could not be read. The tale is not a node.
    Parse,
    /// A wikilink to a tale that does not exist.
    BrokenLink,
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

        for tale in tales {
            let error = |kind, message| BuildError {
                file: tale.file.clone(),
                slug: tale.slug.clone(),
                kind,
                message,
            };
            let mut node = GraphNode {
                slug: tale.slug.clone(),
                title: tale.slug.clone(),
                description: None,
                collection: collection.to_owned(),
                file_path: tale.file.clone(),
                content_hash: tale.content_hash.clone(),
                date: None,
                tags: Vec::new(),
                agent: None,
                kind: TaleType::Post,
                in_degree: 0,
                out_degree: 0,
            };
            match &tale.frontmatter {
                Ok(fm) => {
                    node.title.clone_from(&fm.title);
                    node.description.clone_from(&fm.description);
                    node.date = Some(fm.date);
                    node.tags.clone_from(&fm.tags);
                    node.agent.clone_from(&fm.agent);
                    node.kind = fm.kind;
                }
                Err(FrontmatterError::Unreadable(message)) => {
                    errors.push(error(
                        ErrorKind::Parse,
                        format!("Failed to parse frontmatter: {message}"),
                    ));
                    continue;
                }
                Err(FrontmatterError::Invalid { title, issues }) => {
                    let described: Vec<String> = issues.iter().map(|i| i.describe()).collect();
                    errors.push(error(ErrorKind::Frontmatter, described.join("; ")));
                    if let Some(title) = title {
                        node.title.clone_from(title);
                    }
                }
            }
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
            node.out_degree = links.len();
            match by_slug.get(&tale.slug) {
                Some(&i) => nodes[i] = node,
                None => {
                    by_slug.insert(tale.slug.clone(), nodes.len());
                    nodes.push(node);
                }
            }
            edges.extend(links.iter().map(|link| GraphEdge {
                source: tale.slug.clone(),
                target: link.slug.clone(),
                link_type: LinkType::Wikilink,
                context: link.raw.clone(),
            }));
        }

        for edge in &edges {
            if let Some(&i) = by_slug.get(&edge.target) {
                nodes[i].in_degree += 1;
            }
        }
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

    /// Every node, in the order its slug was first seen.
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
}
