//! Walking the graph: backlinks, outlinks, related tales, orphans, stats. Port of
//! `packages/core/src/graph/traverse.ts`.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::graph::{Graph, GraphNode};

/// How many related tales [`Graph::related`] returns at most.
pub const RELATED_LIMIT: usize = 5;

/// Counts for the whole graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphStats {
    pub node_count: usize,
    pub edge_count: usize,
    pub orphan_count: usize,
    /// Groups of tales linked to each other, in either direction.
    pub clusters: usize,
}

impl Graph {
    /// Tales that link to `slug`, once per link.
    pub fn backlinks(&self, slug: &str) -> Vec<&GraphNode> {
        self.edges_of(&self.incoming, slug)
            .filter_map(|e| self.node(&e.source))
            .collect()
    }

    /// Tales `slug` links to, once per link. Broken links are left out.
    pub fn outlinks(&self, slug: &str) -> Vec<&GraphNode> {
        self.edges_of(&self.outgoing, slug)
            .filter_map(|e| self.node(&e.target))
            .collect()
    }

    /// Up to five tales near `slug`, best first.
    ///
    /// A tale `depth` links away or nearer scores 1 at one hop and `0.5 / (hop - 1)` beyond,
    /// once, by the first hop that reaches it; links count in both directions. Each tag it shares
    /// with `slug` adds 0.3. Ties keep the order the scores were first given.
    pub fn related(&self, slug: &str, depth: usize) -> Vec<&GraphNode> {
        let mut visited: HashSet<&str> = HashSet::from([slug]);
        let mut scores = Scores::default();

        let mut frontier = vec![slug];
        for hop in 1..=depth {
            if frontier.is_empty() {
                break;
            }
            let weight = if hop == 1 {
                1.0
            } else {
                0.5 / (hop - 1) as f64
            };
            let mut next = Vec::new();
            for current in frontier {
                let reached = self
                    .edges_of(&self.outgoing, current)
                    .map(|e| e.target.as_str())
                    .chain(
                        self.edges_of(&self.incoming, current)
                            .map(|e| e.source.as_str()),
                    );
                for other in reached {
                    if self.by_slug.contains_key(other) && visited.insert(other) {
                        scores.add(other, weight);
                        next.push(other);
                    }
                }
            }
            frontier = next;
        }

        if let Some(source) = self.node(slug).filter(|n| !n.tags.is_empty()) {
            for node in self.nodes.iter().filter(|n| n.slug != slug) {
                let shared = node.tags.iter().filter(|t| source.tags.contains(t)).count();
                if shared > 0 {
                    scores.add(&node.slug, shared as f64 * 0.3);
                }
            }
        }

        let mut ranked = scores.list;
        // Stable, so ties keep their order, as JavaScript's sort does.
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
        ranked
            .into_iter()
            .take(RELATED_LIMIT)
            .filter_map(|(s, _)| self.node(s))
            .collect()
    }

    /// Tales with no links in or out. Links to itself don't count, so a tale that only links to
    /// itself is one.
    pub fn orphans(&self) -> Vec<&GraphNode> {
        self.nodes
            .iter()
            .filter(|n| n.in_degree == 0 && n.out_degree == 0)
            .collect()
    }

    pub fn stats(&self) -> GraphStats {
        let mut visited: HashSet<&str> = HashSet::new();
        let mut clusters = 0;
        for node in &self.nodes {
            if visited.contains(node.slug.as_str()) {
                continue;
            }
            clusters += 1;
            let mut stack = vec![node.slug.as_str()];
            while let Some(current) = stack.pop() {
                if !visited.insert(current) {
                    continue;
                }
                let neighbours = self
                    .edges_of(&self.outgoing, current)
                    .map(|e| e.target.as_str())
                    .chain(
                        self.edges_of(&self.incoming, current)
                            .map(|e| e.source.as_str()),
                    );
                stack.extend(
                    neighbours.filter(|s| self.by_slug.contains_key(*s) && !visited.contains(s)),
                );
            }
        }
        GraphStats {
            node_count: self.nodes.len(),
            edge_count: self.edges.len(),
            orphan_count: self.orphans().len(),
            clusters,
        }
    }

    fn edges_of<'a>(
        &'a self,
        index: &'a HashMap<String, Vec<usize>>,
        slug: &str,
    ) -> impl Iterator<Item = &'a crate::graph::GraphEdge> + 'a {
        index
            .get(slug)
            .into_iter()
            .flatten()
            .map(|&i| &self.edges[i])
    }
}

/// Scores in the order they were first given, as a JavaScript `Map` keeps them.
#[derive(Default)]
struct Scores<'a> {
    list: Vec<(&'a str, f64)>,
    at: HashMap<&'a str, usize>,
}

impl<'a> Scores<'a> {
    fn add(&mut self, slug: &'a str, amount: f64) {
        match self.at.get(slug) {
            Some(&i) => self.list[i].1 += amount,
            None => {
                self.at.insert(slug, self.list.len());
                self.list.push((slug, 0.0 + amount));
            }
        }
    }
}
