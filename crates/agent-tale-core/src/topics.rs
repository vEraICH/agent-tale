//! Topics: the tags of the published tales, one topic per slug (the heading-id rule).
//!
//! Tags that make the same slug are one topic. Its name is the spelling used by the most tales,
//! ties to the spelling read first; each such merge is reported as a [`TopicMerge`]. A tale
//! counts once per topic (a second spelling in the same tale adds nothing). Empty tags are
//! skipped. Tags are shown as the tales write them: no change of case.

use std::collections::HashMap;

use crate::graph::Graph;
use crate::id::heading_id;
use crate::tale::Tale;

/// One topic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub name: String,
    pub slug: String,
    /// The slugs of its tales, in the order read.
    pub tales: Vec<String>,
}

/// Tags written differently that make one topic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicMerge {
    pub slug: String,
    /// The name shown.
    pub name: String,
    /// Every spelling, with how many tales use it, in the order first read.
    pub spellings: Vec<(String, usize)>,
}

impl TopicMerge {
    /// One line for a build's report.
    pub fn describe(&self) -> String {
        let spellings: Vec<String> = self
            .spellings
            .iter()
            .map(|(s, n)| format!("\"{s}\" ({n} tale{})", if *n == 1 { "" } else { "s" }))
            .collect();
        format!(
            "tags {} make one topic, {}; it is shown as \"{}\"",
            spellings.join(", "),
            self.slug,
            self.name
        )
    }
}

/// Every topic of a journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopicSet {
    topics: Vec<Topic>,
    merges: Vec<TopicMerge>,
}

impl TopicSet {
    /// The topics of these tales: only tales in the graph, read from their own file, and not
    /// drafts. Topics are sorted by name without regard to case, then by name.
    pub fn collect(tales: &[Tale], graph: &Graph) -> Self {
        struct Gathering {
            tales: Vec<String>,
            /// Spelling, tales using it, in the order first read.
            spellings: Vec<(String, usize)>,
        }
        let mut order: Vec<String> = Vec::new();
        let mut by_slug: HashMap<String, Gathering> = HashMap::new();
        for tale in tales {
            let Ok(fm) = &tale.frontmatter else { continue };
            let in_graph = graph
                .node(&tale.slug)
                .is_some_and(|n| n.file_path == tale.file);
            if fm.draft || !in_graph {
                continue;
            }
            for tag in &fm.tags {
                if tag.trim().is_empty() {
                    continue;
                }
                let slug = heading_id(tag);
                let gathering = by_slug.entry(slug.clone()).or_insert_with(|| {
                    order.push(slug.clone());
                    Gathering {
                        tales: Vec::new(),
                        spellings: Vec::new(),
                    }
                });
                if gathering.tales.last() != Some(&tale.slug) {
                    gathering.tales.push(tale.slug.clone());
                    match gathering.spellings.iter_mut().find(|(s, _)| s == tag) {
                        Some((_, n)) => *n += 1,
                        None => gathering.spellings.push((tag.clone(), 1)),
                    }
                }
            }
        }

        let mut set = Self::default();
        for slug in order {
            let Some(g) = by_slug.remove(&slug) else {
                continue;
            };
            // The most used spelling; on a tie, the one read first (max_by keeps the last max,
            // so walk them in reverse).
            let name = g
                .spellings
                .iter()
                .rev()
                .max_by_key(|(_, n)| *n)
                .map(|(s, _)| s.clone())
                .unwrap_or_default();
            if g.spellings.len() > 1 {
                set.merges.push(TopicMerge {
                    slug: slug.clone(),
                    name: name.clone(),
                    spellings: g.spellings.clone(),
                });
            }
            set.topics.push(Topic {
                name,
                slug,
                tales: g.tales,
            });
        }
        set.topics.sort_by(|a, b| {
            (a.name.to_lowercase(), &a.name).cmp(&(b.name.to_lowercase(), &b.name))
        });
        set
    }

    /// Every topic, by name.
    pub fn all(&self) -> &[Topic] {
        &self.topics
    }

    /// Tags merged into one topic, to report.
    pub fn merges(&self) -> &[TopicMerge] {
        &self.merges
    }

    /// The topic with this slug.
    pub fn get(&self, slug: &str) -> Option<&Topic> {
        self.topics.iter().find(|t| t.slug == slug)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tale::parse_tale;

    fn tale(slug: &str, frontmatter: &str) -> Tale {
        parse_tale(
            &format!("{slug}.md"),
            &format!("---\ntitle: {slug}\ndate: 2026-01-01\n{frontmatter}\n---\n"),
        )
    }

    fn collect(tales: &[Tale]) -> TopicSet {
        TopicSet::collect(tales, &Graph::from_tales(tales, "posts"))
    }

    fn names(set: &TopicSet) -> Vec<(String, usize)> {
        set.all()
            .iter()
            .map(|t| (t.name.clone(), t.tales.len()))
            .collect()
    }

    #[test]
    fn every_tag_of_a_published_tale_with_its_tales() {
        let tales = [
            tale("a", "tags: [graph, css]"),
            tale("b", "tags: [graph]"),
            tale("draft", "tags: [graph, secret]\ndraft: true"),
            tale("failed", "tags: [graph]\nconfidence: 2"),
        ];
        let set = collect(&tales);
        assert_eq!(
            names(&set),
            [("css".to_owned(), 1), ("graph".to_owned(), 2)]
        );
        assert_eq!(
            set.get("graph").map(|t| t.tales.clone()),
            Some(vec!["a".into(), "b".into()])
        );
        assert!(set.merges().is_empty());
    }

    #[test]
    fn tags_with_one_slug_are_one_topic_named_by_the_most_used_spelling() {
        let tales = [
            tale("a", "tags: [CSS]"),
            tale("b", "tags: [css]"),
            tale("c", "tags: [css, Css]"),
        ];
        let set = collect(&tales);
        assert_eq!(names(&set), [("css".to_owned(), 3)]);
        assert_eq!(
            set.merges()[0].describe(),
            "tags \"CSS\" (1 tale), \"css\" (2 tales) make one topic, css; it is shown as \"css\""
        );
    }

    #[test]
    fn on_a_tie_the_spelling_read_first_wins() {
        let tales = [tale("a", "tags: [Human AI]"), tale("b", "tags: [human-ai]")];
        let set = collect(&tales);
        assert_eq!(set.all()[0].name, "Human AI");
        assert_eq!(set.all()[0].slug, "human-ai");
        assert_eq!(set.merges().len(), 1);
    }

    #[test]
    fn names_sort_without_regard_to_case() {
        let tales = [tale("a", "tags: [beta, Alpha, alpha2, 3d, ภาษา]")];
        let set = collect(&tales);
        let names: Vec<_> = set.all().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["3d", "Alpha", "alpha2", "beta", "ภาษา"]);
    }
}
