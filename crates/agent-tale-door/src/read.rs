//! Reading a journal through the door. Drafts are left out unless asked for, and a withdrawn
//! tale's body is never returned: only that it is withdrawn, when, by whom and why.

use std::collections::BTreeSet;

use agent_tale_core::journal::Contents;
use agent_tale_core::{
    Answers, Date, Frontmatter, Revision, Segment, Tale, body_of, heading_id, split_text,
};

use crate::{Code, Refusal};

/// The author as a page shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorShown {
    pub name: String,
    /// `human` or `agent`, when known.
    pub kind: Option<&'static str>,
    /// The author's slug, when they have a file.
    pub slug: Option<String>,
}

/// A tale as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaleSummary {
    pub slug: String,
    pub title: String,
    pub date: Date,
    pub author: Option<AuthorShown>,
    pub description: Option<String>,
    pub topics: Vec<String>,
    /// Tales it links to or is linked from, each once.
    pub links: usize,
    pub draft: bool,
    /// The revision that withdrew it, if it is withdrawn.
    pub withdrawn: Option<Revision>,
}

/// One tale, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaleRead {
    pub summary: TaleSummary,
    pub updated: Option<Date>,
    pub series: Option<(String, Option<u32>)>,
    pub model: Option<String>,
    pub answers: Answers,
    /// The tale's cover and its words, when it has one: a picture in the journal's `public/`.
    /// `None` when the tale is withdrawn, as its pages show none.
    pub cover: Option<(String, String)>,
    /// The text after the frontmatter, unchanged. `None` when the tale is withdrawn.
    pub body: Option<String>,
    pub revisions: Vec<Revision>,
    pub links_to: Vec<TaleRef>,
    pub linked_from: Vec<TaleRef>,
}

/// Another tale, named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaleRef {
    pub slug: String,
    pub title: String,
}

/// A tale's links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Links {
    pub links_to: Vec<TaleRef>,
    pub linked_from: Vec<TaleRef>,
    pub related: Vec<TaleRef>,
}

/// A tale found by a search, with its score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub tale: TaleSummary,
    pub score: u32,
}

/// A tale a text could link to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub slug: String,
    pub title: String,
    /// The wikilink to write: `[[slug|Title]]`.
    pub wikilink: String,
}

/// An author.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorSummary {
    pub slug: String,
    pub name: String,
    pub kind: &'static str,
    pub role: Option<String>,
    /// Their published tales.
    pub tales: usize,
}

/// What to list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListFilter {
    /// An author's slug or name.
    pub author: Option<String>,
    /// A topic (tag), by name or slug.
    pub topic: Option<String>,
    /// A series, by name or slug.
    pub series: Option<String>,
    pub limit: Option<usize>,
    /// Include drafts.
    pub drafts: bool,
}

/// The tales that can be read: valid, in the graph, and not drafts (unless asked for). Newest
/// first, then by slug.
fn visible(contents: &Contents, drafts: bool) -> Vec<(&Tale, &Frontmatter)> {
    let mut tales: Vec<(&Tale, &Frontmatter)> = contents
        .tales
        .iter()
        .filter_map(|t| {
            let fm = t.frontmatter.as_ref().ok()?;
            contents
                .graph
                .node(&t.slug)
                .filter(|n| n.file_path == t.file)?;
            (drafts || !fm.draft).then_some((t, fm))
        })
        .collect();
    tales.sort_by(|(a, fa), (b, fb)| {
        fb.date
            .as_millisecond()
            .cmp(&fa.date.as_millisecond())
            .then_with(|| a.slug.cmp(&b.slug))
    });
    tales
}

fn shown(fm: &Frontmatter, contents: &Contents) -> Option<AuthorShown> {
    if let Some(a) = fm.author.as_deref().and_then(|n| contents.authors.find(n)) {
        return Some(AuthorShown {
            name: a.name.clone(),
            kind: Some(a.kind.as_str()),
            slug: Some(a.slug.clone()),
        });
    }
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => Some(AuthorShown {
            name: agent.clone(),
            kind: Some("agent"),
            slug: None,
        }),
        (None, Some(author)) => Some(AuthorShown {
            name: author.clone(),
            kind: None,
            slug: None,
        }),
        (None, None) => None,
    }
}

/// The tales `slug` links to or is linked from, among `shown`, each once.
fn neighbours(contents: &Contents, slug: &str, shown: &BTreeSet<&str>) -> usize {
    let g = &contents.graph;
    g.outlinks(slug)
        .into_iter()
        .chain(g.backlinks(slug))
        .map(|n| n.slug.as_str())
        .filter(|s| *s != slug && shown.contains(s))
        .collect::<BTreeSet<_>>()
        .len()
}

fn summary(
    t: &Tale,
    fm: &Frontmatter,
    contents: &Contents,
    shown_set: &BTreeSet<&str>,
) -> TaleSummary {
    TaleSummary {
        slug: t.slug.clone(),
        title: fm.title.clone(),
        date: fm.date,
        author: shown(fm, contents),
        // A withdrawn tale is listed, with no description (D28).
        description: fm.description.clone().filter(|_| fm.withdrawn().is_none()),
        topics: fm.tags.clone(),
        links: neighbours(contents, &t.slug, shown_set),
        draft: fm.draft,
        withdrawn: fm.withdrawn().cloned(),
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || heading_id(a) == heading_id(b)
}

pub(crate) fn list(contents: &Contents, filter: &ListFilter) -> Vec<TaleSummary> {
    let tales = visible(contents, filter.drafts);
    let shown_set: BTreeSet<&str> = tales.iter().map(|(t, _)| t.slug.as_str()).collect();
    let author_slug = filter.author.as_deref().map(|a| {
        contents
            .authors
            .find(a)
            .map_or_else(|| a.to_owned(), |x| x.slug.clone())
    });
    tales
        .iter()
        .filter(|(_, fm)| match &author_slug {
            None => true,
            Some(wanted) => {
                let theirs = shown(fm, contents);
                theirs.is_some_and(|s| {
                    s.slug.as_deref().is_some_and(|slug| same(slug, wanted))
                        || same(&s.name, wanted)
                })
            }
        })
        .filter(|(_, fm)| {
            filter
                .topic
                .as_deref()
                .is_none_or(|topic| fm.tags.iter().any(|t| same(t, topic)))
        })
        .filter(|(_, fm)| {
            filter
                .series
                .as_deref()
                .is_none_or(|series| fm.series.as_deref().is_some_and(|s| same(s, series)))
        })
        .take(filter.limit.unwrap_or(usize::MAX))
        .map(|(t, fm)| summary(t, fm, contents, &shown_set))
        .collect()
}

fn refs(nodes: Vec<&agent_tale_core::GraphNode>, shown: &BTreeSet<&str>) -> Vec<TaleRef> {
    let mut seen = BTreeSet::new();
    nodes
        .into_iter()
        .filter(|n| shown.contains(n.slug.as_str()) && seen.insert(n.slug.clone()))
        .map(|n| TaleRef {
            slug: n.slug.clone(),
            title: n.title.clone(),
        })
        .collect()
}

fn find<'a>(
    contents: &'a Contents,
    slug: &str,
    drafts: bool,
) -> Result<(&'a Tale, &'a Frontmatter), Refusal> {
    visible(contents, drafts)
        .into_iter()
        .find(|(t, _)| t.slug == slug)
        .ok_or_else(|| {
            Refusal::new(
                Code::NoSuchTale,
                format!("there is no tale with the slug {slug:?}"),
            )
        })
}

pub(crate) fn tale(contents: &Contents, slug: &str, drafts: bool) -> Result<TaleRead, Refusal> {
    let (t, fm) = find(contents, slug, drafts)?;
    let tales = visible(contents, drafts);
    let shown_set: BTreeSet<&str> = tales.iter().map(|(t, _)| t.slug.as_str()).collect();
    let withdrawn = fm.withdrawn().is_some();
    Ok(TaleRead {
        summary: summary(t, fm, contents, &shown_set),
        updated: fm.updated,
        series: fm.series.clone().map(|s| (s, fm.series_order)),
        model: fm.model.clone(),
        answers: fm.answers,
        cover: fm
            .cover
            .clone()
            .filter(|_| !withdrawn)
            .map(|c| (c, fm.cover_alt.clone().unwrap_or_default())),
        body: (!withdrawn).then(|| body_of(&t.raw).to_owned()),
        revisions: fm.revisions.clone(),
        links_to: refs(contents.graph.outlinks(slug), &shown_set),
        linked_from: refs(contents.graph.backlinks(slug), &shown_set),
    })
}

pub(crate) fn links(contents: &Contents, slug: &str) -> Result<Links, Refusal> {
    find(contents, slug, false)?;
    let tales = visible(contents, false);
    let shown_set: BTreeSet<&str> = tales.iter().map(|(t, _)| t.slug.as_str()).collect();
    Ok(Links {
        links_to: refs(contents.graph.outlinks(slug), &shown_set),
        linked_from: refs(contents.graph.backlinks(slug), &shown_set),
        related: refs(contents.graph.related(slug, 2), &shown_set),
    })
}

/// Each word of the query scores a tale: 3 in its title, else 2 in its description or a tag,
/// else 1 in its body. Best first, then newest, then by slug. A withdrawn tale is found by its
/// title and tags only: its description and its text are not searched, nor returned (D28).
pub(crate) fn search(contents: &Contents, query: &str, limit: usize) -> Vec<SearchHit> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let tales = visible(contents, false);
    let shown_set: BTreeSet<&str> = tales.iter().map(|(t, _)| t.slug.as_str()).collect();
    let mut hits: Vec<SearchHit> = tales
        .iter()
        .filter_map(|(t, fm)| {
            let withdrawn = fm.withdrawn().is_some();
            let title = fm.title.to_lowercase();
            let description = if withdrawn {
                String::new()
            } else {
                fm.description.as_deref().unwrap_or_default().to_lowercase()
            };
            let tags: Vec<String> = fm.tags.iter().map(|t| t.to_lowercase()).collect();
            let body = if withdrawn {
                String::new()
            } else {
                body_of(&t.raw).to_lowercase()
            };
            let score: u32 = terms
                .iter()
                .map(|term| {
                    if title.contains(term) {
                        3
                    } else if description.contains(term) || tags.iter().any(|t| t.contains(term)) {
                        2
                    } else if body.contains(term) {
                        1
                    } else {
                        0
                    }
                })
                .sum();
            (score > 0).then(|| SearchHit {
                tale: summary(t, fm, contents, &shown_set),
                score,
            })
        })
        .collect();
    // `visible` is newest first, and the sort is stable: ties stay newest first, then by slug.
    hits.sort_by_key(|h| std::cmp::Reverse(h.score));
    hits.truncate(limit);
    hits
}

/// Tales whose title (four characters or more) appears in `text`, that it does not link yet:
/// the longest titles first, up to ten. Withdrawn tales are not suggested.
pub(crate) fn suggest(contents: &Contents, text: &str) -> Vec<Suggestion> {
    let lower = text.to_lowercase();
    let linked: BTreeSet<String> = split_text(text)
        .into_iter()
        .filter_map(|s| match s {
            Segment::Link(link) => Some(link.slug.to_lowercase()),
            Segment::Text(_) => None,
        })
        .collect();
    let mut found: Vec<Suggestion> = visible(contents, false)
        .into_iter()
        .filter(|(_, fm)| fm.withdrawn().is_none())
        .filter(|(t, fm)| {
            let title = fm.title.to_lowercase();
            title.chars().count() >= 4
                && !linked.contains(&t.slug.to_lowercase())
                && lower.contains(&title)
        })
        .map(|(t, fm)| Suggestion {
            slug: t.slug.clone(),
            title: fm.title.clone(),
            wikilink: format!("[[{}|{}]]", t.slug, fm.title),
        })
        .collect();
    found.sort_by(|a, b| {
        b.title
            .chars()
            .count()
            .cmp(&a.title.chars().count())
            .then_with(|| a.slug.cmp(&b.slug))
    });
    found.truncate(10);
    found
}

pub(crate) fn authors(contents: &Contents) -> Vec<AuthorSummary> {
    let tales = visible(contents, false);
    contents
        .authors
        .all()
        .iter()
        .map(|a| AuthorSummary {
            slug: a.slug.clone(),
            name: a.name.clone(),
            kind: a.kind.as_str(),
            role: a.role.clone(),
            tales: tales
                .iter()
                .filter(|(_, fm)| {
                    fm.author
                        .as_deref()
                        .and_then(|n| contents.authors.find(n))
                        .is_some_and(|x| x.slug == a.slug)
                })
                .count(),
        })
        .collect()
}
