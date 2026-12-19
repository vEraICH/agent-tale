//! Series: tales meant to be read in order, named by their `series:` field.
//!
//! A series is every tale in the graph (drafts left out) whose `series` makes the same slug
//! (the heading-id rule). Its parts are in order: by `seriesOrder`, then date, then slug; a part
//! with no `seriesOrder` comes after the numbered ones, by date then slug. Two parts with the
//! same `seriesOrder` are still ordered, and reported as a [`SeriesTie`].

use std::collections::BTreeMap;

use crate::graph::Graph;
use crate::id::heading_id;
use crate::tale::Tale;

/// One series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    /// As its first part writes it.
    pub name: String,
    /// The name made into an id: `building-a-journal`.
    pub slug: String,
    /// The parts' slugs, in reading order.
    pub parts: Vec<String>,
}

/// Two parts of one series with the same `seriesOrder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesTie {
    pub series: String,
    pub order: u32,
    /// The files of the two parts, in the order they were put.
    pub first: String,
    pub second: String,
}

impl SeriesTie {
    /// One line for a build's report.
    pub fn describe(&self) -> String {
        format!(
            "{} and {} are both part {} of the series \"{}\"; they are ordered by date, then slug",
            self.first, self.second, self.order, self.series
        )
    }
}

/// Every series of a journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeriesSet {
    series: Vec<Series>,
    ties: Vec<SeriesTie>,
}

/// A tale's place in its series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesPart<'a> {
    pub series: &'a Series,
    /// 0 for the first part.
    pub index: usize,
}

impl SeriesPart<'_> {
    /// The part before, if any.
    pub fn previous(&self) -> Option<&str> {
        self.index
            .checked_sub(1)
            .and_then(|i| self.series.parts.get(i))
            .map(String::as_str)
    }

    /// The part after, if any.
    pub fn next(&self) -> Option<&str> {
        self.series.parts.get(self.index + 1).map(String::as_str)
    }
}

impl SeriesSet {
    /// The series of these tales: only tales in the graph, read from their own file, and not
    /// drafts. Series are sorted by slug.
    pub fn collect(tales: &[Tale], graph: &Graph) -> Self {
        struct Part<'a> {
            tale: &'a Tale,
            name: &'a str,
            order: Option<u32>,
            millis: i64,
        }
        let mut groups: BTreeMap<String, Vec<Part>> = BTreeMap::new();
        for tale in tales {
            let Ok(fm) = &tale.frontmatter else { continue };
            let Some(name) = &fm.series else { continue };
            let in_graph = graph
                .node(&tale.slug)
                .is_some_and(|n| n.file_path == tale.file);
            if fm.draft || !in_graph {
                continue;
            }
            groups.entry(heading_id(name)).or_default().push(Part {
                tale,
                name,
                order: fm.series_order,
                millis: fm.date.as_millisecond(),
            });
        }

        let mut set = Self::default();
        for (slug, mut parts) in groups {
            // Numbered parts first (by number), then the rest; each by date, then slug.
            parts.sort_by(|a, b| {
                (a.order.is_none(), a.order, a.millis, &a.tale.slug).cmp(&(
                    b.order.is_none(),
                    b.order,
                    b.millis,
                    &b.tale.slug,
                ))
            });
            for pair in parts.windows(2) {
                if let (Some(a), Some(b)) = (pair[0].order, pair[1].order)
                    && a == b
                {
                    set.ties.push(SeriesTie {
                        series: pair[0].name.to_owned(),
                        order: a,
                        first: pair[0].tale.file.clone(),
                        second: pair[1].tale.file.clone(),
                    });
                }
            }
            set.series.push(Series {
                name: parts[0].name.to_owned(),
                slug,
                parts: parts.iter().map(|p| p.tale.slug.clone()).collect(),
            });
        }
        set
    }

    /// Every series, by slug.
    pub fn all(&self) -> &[Series] {
        &self.series
    }

    /// Parts that share a `seriesOrder`, to report.
    pub fn ties(&self) -> &[SeriesTie] {
        &self.ties
    }

    /// The series a tale is a part of, and where.
    pub fn part_of(&self, slug: &str) -> Option<SeriesPart<'_>> {
        self.series.iter().find_map(|series| {
            series
                .parts
                .iter()
                .position(|p| p == slug)
                .map(|index| SeriesPart { series, index })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tale::parse_tale;

    fn tale(slug: &str, frontmatter: &str) -> Tale {
        parse_tale(
            &format!("{slug}.md"),
            &format!("---\ntitle: {slug}\n{frontmatter}\n---\n"),
        )
    }

    fn collect(tales: &[Tale]) -> SeriesSet {
        SeriesSet::collect(tales, &Graph::from_tales(tales, "posts"))
    }

    fn parts(set: &SeriesSet) -> Vec<(String, String, Vec<String>)> {
        set.all()
            .iter()
            .map(|s| (s.name.clone(), s.slug.clone(), s.parts.clone()))
            .collect()
    }

    #[test]
    fn parts_go_by_series_order() {
        let tales = [
            tale(
                "c",
                "date: 2026-01-01\nseries: Building a Journal\nseriesOrder: 3",
            ),
            tale(
                "a",
                "date: 2026-03-01\nseries: Building a Journal\nseriesOrder: 1",
            ),
            tale(
                "b",
                "date: 2026-02-01\nseries: Building a Journal\nseriesOrder: 2",
            ),
            tale("alone", "date: 2026-01-01"),
        ];
        let set = collect(&tales);
        assert_eq!(
            parts(&set),
            [(
                "Building a Journal".to_owned(),
                "building-a-journal".to_owned(),
                vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]
            )]
        );
        assert!(set.ties().is_empty());
        let b = set.part_of("b").unwrap_or_else(|| panic!("b is a part"));
        assert_eq!((b.index, b.previous(), b.next()), (1, Some("a"), Some("c")));
        let a = set.part_of("a").unwrap_or_else(|| panic!("a is a part"));
        assert_eq!((a.previous(), a.next()), (None, Some("b")));
        let c = set.part_of("c").unwrap_or_else(|| panic!("c is a part"));
        assert_eq!((c.previous(), c.next()), (Some("b"), None));
        assert!(set.part_of("alone").is_none());
    }

    #[test]
    fn parts_with_no_order_come_after_by_date_then_slug() {
        let tales = [
            tale("late", "date: 2026-05-01\nseries: S"),
            tale("one", "date: 2026-09-01\nseries: S\nseriesOrder: 1"),
            tale("early-b", "date: 2026-02-01\nseries: S"),
            tale("early-a", "date: 2026-02-01\nseries: S"),
        ];
        assert_eq!(
            collect(&tales).all()[0].parts,
            ["one", "early-a", "early-b", "late"]
        );
    }

    #[test]
    fn the_same_order_twice_is_ordered_by_date_then_slug_and_reported() {
        let tales = [
            tale("y", "date: 2026-02-01\nseries: S\nseriesOrder: 2"),
            tale("x", "date: 2026-02-01\nseries: S\nseriesOrder: 2"),
            tale("w", "date: 2026-01-01\nseries: S\nseriesOrder: 2"),
        ];
        let set = collect(&tales);
        assert_eq!(set.all()[0].parts, ["w", "x", "y"]);
        let ties: Vec<_> = set.ties().iter().map(SeriesTie::describe).collect();
        assert_eq!(
            ties,
            [
                "w.md and x.md are both part 2 of the series \"S\"; they are ordered by date, then slug",
                "x.md and y.md are both part 2 of the series \"S\"; they are ordered by date, then slug",
            ]
        );
    }

    #[test]
    fn a_draft_or_a_failed_tale_is_not_a_part() {
        let tales = [
            tale("shown", "date: 2026-01-01\nseries: S\nseriesOrder: 1"),
            tale(
                "draft",
                "date: 2026-01-02\nseries: S\nseriesOrder: 2\ndraft: true",
            ),
            tale("failed", "series: S\nseriesOrder: 3"),
        ];
        assert_eq!(collect(&tales).all()[0].parts, ["shown"]);
    }

    #[test]
    fn names_that_make_the_same_slug_are_one_series() {
        let tales = [
            tale(
                "a",
                "date: 2026-01-01\nseries: Building a Journal\nseriesOrder: 1",
            ),
            tale(
                "b",
                "date: 2026-01-02\nseries: 'building a journal!'\nseriesOrder: 2",
            ),
        ];
        let set = collect(&tales);
        assert_eq!(set.all().len(), 1);
        assert_eq!(set.all()[0].name, "Building a Journal");
    }
}
