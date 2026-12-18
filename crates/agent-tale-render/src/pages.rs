//! Pages: the tale page, and the files that go with it.

use std::collections::BTreeMap;

use agent_tale_core::{Frontmatter, Graph, GraphNode, Tale};
use minijinja::Value;
use minijinja::context;

use crate::assets::ASSETS;
use crate::readout::{Readout, day_month_year};
use crate::site::Site;
use crate::templates::{Error, Templates};
use crate::{Options, render};

/// A file of the built site: its path from the site's root (with `/`), and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// How many related tales "Keep reading" shows.
const KEEP_READING: usize = 3;

/// A tale's page needs an index ("In this tale") from this many sections.
const INDEX_FROM: usize = 3;

/// How many topics stand above the title. The tags at the end show them all.
const TOPICS_ON_TOP: usize = 3;

/// A tale's address: `/tales/<slug>/`.
pub fn tale_href(slug: &str) -> String {
    format!("/tales/{slug}/")
}

/// A topic's address: `/topics/<tag>/`, the tag made into an id by the heading rule.
pub fn topic_href(tag: &str) -> String {
    format!("/topics/{}/", crate::heading_id(tag))
}

/// A tale that gets a page: in the graph, frontmatter good, not a draft.
struct Published<'a> {
    tale: &'a Tale,
    fm: &'a Frontmatter,
}

/// Every page for these tales, their markdown copies and the assets:
///
/// - `tales/<slug>/index.html`, the tale page, for every tale in the graph that is not a draft;
/// - `tales/<slug>.md`, the tale's file as written;
/// - `assets/…`, the stylesheet, scripts, font and icons.
pub fn build_tale_pages(
    tales: &[Tale],
    graph: &Graph,
    site: &Site,
    templates: &Templates,
) -> Result<Vec<OutputFile>, Error> {
    let published = published(tales, graph);
    let readout = readout_rows(site.build.as_deref(), &count(&published, graph));
    let href = |slug: &str| published.contains_key(slug).then(|| tale_href(slug));

    let mut files = Vec::new();
    for p in published.values() {
        let slug = p.tale.slug.as_str();
        let html = tale_page(p, &published, graph, site, &readout, templates, &href)?;
        files.push(OutputFile {
            path: format!("tales/{slug}/index.html"),
            bytes: html.into_bytes(),
        });
        files.push(OutputFile {
            path: format!("tales/{slug}.md"),
            bytes: p.tale.raw.clone().into_bytes(),
        });
    }
    files.extend(ASSETS.iter().map(|(path, bytes)| OutputFile {
        path: (*path).to_owned(),
        bytes: bytes.to_vec(),
    }));
    Ok(files)
}

/// The tales that get a page, by slug.
fn published<'a>(tales: &'a [Tale], graph: &'a Graph) -> BTreeMap<&'a str, Published<'a>> {
    tales
        .iter()
        .filter_map(|tale| {
            let fm = tale.frontmatter.as_ref().ok().filter(|fm| !fm.draft)?;
            // The node read from this file: a later file with the same slug has none.
            graph
                .node(&tale.slug)
                .filter(|n| n.file_path == tale.file)?;
            Some((tale.slug.as_str(), Published { tale, fm }))
        })
        .collect()
}

/// The lab readout over the published tales.
fn count(published: &BTreeMap<&str, Published>, graph: &Graph) -> Readout {
    let tales: Vec<_> = published
        .values()
        .map(|p| (p.tale.slug.as_str(), p.fm.date))
        .collect();
    let links: Vec<_> = graph
        .edges()
        .iter()
        .map(|e| (e.source.as_str(), e.target.as_str()))
        .collect();
    Readout::count(&tales, &links)
}

/// The readout's rows, with the build label first when there is one.
fn readout_rows(build: Option<&str>, readout: &Readout) -> Vec<Value> {
    let row = |name: &str, value: String| context! { name => name, value => value };
    let mut rows = Vec::new();
    if let Some(build) = build {
        rows.push(row("Build", build.to_owned()));
    }
    rows.push(row("Tales", readout.tales.to_string()));
    rows.push(row("Links between them", readout.links.to_string()));
    if let Some(last) = readout.last_tale {
        rows.push(row("Last tale", day_month_year(last)));
    }
    rows
}

/// Who wrote it, from the frontmatter: with `agent`, the agent's name and "agent"; else the
/// `author` as written; with neither, nobody (no author is invented).
fn byline(fm: &Frontmatter) -> Option<(String, Option<&'static str>)> {
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => Some((agent.clone(), Some("agent"))),
        (None, Some(author)) => Some((author.clone(), None)),
        (None, None) => None,
    }
}

fn byline_text(fm: &Frontmatter) -> Option<String> {
    byline(fm).map(|(name, species)| match species {
        Some(species) => format!("{name}, {species}"),
        None => name,
    })
}

/// `9 Apr 2026 · Tim, agent`, and the reading time when asked.
fn meta_line(p: &Published, with_reading: bool) -> String {
    let mut parts = vec![day_month_year(p.fm.date)];
    parts.extend(byline_text(p.fm));
    if with_reading && let Some(body) = &p.tale.body {
        parts.push(body.reading_time.text.clone());
    }
    parts.join(" · ")
}

fn tale_row(p: &Published, with_reading: bool) -> Value {
    context! {
        href => tale_href(&p.tale.slug),
        title => p.fm.title.clone(),
        meta => meta_line(p, with_reading),
        description => p.fm.description.clone(),
    }
}

fn site_value(site: &Site, path: &str) -> Value {
    let menu: Vec<Value> = site
        .menu
        .iter()
        .map(|item| {
            let current = item.href != "/" && path.starts_with(&item.href);
            context! { label => item.label.clone(), href => item.href.clone(), current => current }
        })
        .collect();
    let groups: Vec<Value> = site
        .footer_groups
        .iter()
        .map(|g| {
            let links: Vec<Value> = g
                .links
                .iter()
                .map(|l| context! { label => l.label.clone(), href => l.href.clone() })
                .collect();
            context! { label => g.label.clone(), links => links }
        })
        .collect();
    context! {
        title => site.title.clone(),
        url => site.url.clone(),
        language => site.language.clone(),
        menu => menu,
        groups => groups,
        licence => site.licence.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn tale_page(
    p: &Published,
    published: &BTreeMap<&str, Published>,
    graph: &Graph,
    site: &Site,
    readout: &[Value],
    templates: &Templates,
    href: &dyn Fn(&str) -> Option<String>,
) -> Result<String, Error> {
    let slug = p.tale.slug.as_str();
    let path = tale_href(slug);
    let body = p
        .tale
        .body
        .as_ref()
        .ok_or_else(|| Error(format!("{}: its markdown could not be read", p.tale.file)))?;
    let rendered = render(body, href, &Options::default());

    let sections: Vec<_> = rendered.headings.iter().filter(|h| h.level == 2).collect();
    let toc: Vec<Value> = if sections.len() >= INDEX_FROM {
        sections
            .iter()
            .enumerate()
            .map(|(i, h)| {
                context! { number => format!("{:02}", i + 1), id => h.id.clone(), text => h.text.clone() }
            })
            .collect()
    } else {
        Vec::new()
    };

    let tag = |t: &String| context! { label => t.clone(), href => topic_href(t) };
    let topics: Vec<Value> = p.fm.tags.iter().take(TOPICS_ON_TOP).map(tag).collect();
    let tags: Vec<Value> = p.fm.tags.iter().map(tag).collect();

    let rows = |nodes: Vec<&GraphNode>| -> Vec<Value> {
        nodes
            .into_iter()
            .filter_map(|n| published.get(n.slug.as_str()))
            .map(|q| tale_row(q, false))
            .collect()
    };
    let keep_reading: Vec<Value> = graph
        .related(slug, 2)
        .into_iter()
        .filter_map(|n| published.get(n.slug.as_str()))
        .take(KEEP_READING)
        .map(|q| tale_row(q, true))
        .collect();

    let byline = byline(p.fm).map(|(name, species)| context! { name => name, species => species });

    let ctx = context! {
        site => site_value(site, &path),
        readout => readout.to_vec(),
        footer_variant => "full",
        page => context! {
            title => format!("{} — {}", p.fm.title, site.title),
            description => p.fm.description.clone(),
            canonical => format!("{}{}", site.url, path),
        },
        tale => context! {
            slug => slug,
            title => p.fm.title.clone(),
            description => p.fm.description.clone(),
            date => day_month_year(p.fm.date),
            iso_date => p.fm.date.to_string(),
            byline => byline,
            reading => body.reading_time.text.clone(),
            topics => topics,
            tags => tags,
            cover => Value::from(None::<String>),
            body => Value::from_safe_string(rendered.html),
            markdown => format!("/tales/{slug}.md"),
            toc => toc,
            linked_from => rows(graph.backlinks(slug)),
            links_to => rows(graph.outlinks(slug)),
            keep_reading => keep_reading,
        },
    };
    Ok(templates.env.get_template("tale.html")?.render(ctx)?)
}
