//! Pages: the data for each tale page, written with the theme's `tale.html`, and the files that
//! go with it. The engine gives data; every word a reader sees is the theme's.

use std::collections::BTreeMap;

use agent_tale_core::{Frontmatter, Graph, GraphNode, Tale};
use minijinja::Value;
use minijinja::context;

use crate::readout::Readout;
use crate::site::Site;
use crate::theme::{Error, Theme};
use crate::{Options, render};

/// A file of the built site: its path from the site's root (with `/`), and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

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

/// Every page for these tales, their markdown copies and the theme's assets:
///
/// - `tales/<slug>/index.html`, written with the theme's `tale.html`, for every tale in the
///   graph that is not a draft;
/// - `tales/<slug>.md`, the tale's file as written;
/// - `assets/…`, every asset of the theme.
///
/// What `tale.html` gets:
///
/// - `site`: `title`, `url`, `language`, `menu` (`label`, `href`, `current`), `groups` (`label`,
///   `links`), `licence`, `build`, `extra` (the journal's own values, by name);
/// - `readout`: `tales`, `links`, `last_tale` (a date), `build`;
/// - `page`: `path`, `canonical`, `description`;
/// - `tale`: `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`, `author`
///   (`name`, `kind`), `tags` (`label`, `href`), `body` (safe HTML), `markdown` (its address),
///   `sections` (the level-2 headings: `id`, `text`), and `linked_from`, `links_to` and
///   `related` (each tale's `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`,
///   `author`).
///
/// Dates are ISO 8601; the theme's `date` filter writes them.
pub fn build_tale_pages(
    tales: &[Tale],
    graph: &Graph,
    site: &Site,
    theme: &Theme,
) -> Result<Vec<OutputFile>, Error> {
    let published = published(tales, graph);
    let readout = readout_value(site, &count(&published, graph));
    let href = |slug: &str| published.contains_key(slug).then(|| tale_href(slug));

    let mut files = Vec::new();
    for p in published.values() {
        let slug = p.tale.slug.as_str();
        let html = tale_page(p, &published, graph, site, &readout, theme, &href)?;
        files.push(OutputFile {
            path: format!("tales/{slug}/index.html"),
            bytes: html.into_bytes(),
        });
        files.push(OutputFile {
            path: format!("tales/{slug}.md"),
            bytes: p.tale.raw.clone().into_bytes(),
        });
    }
    files.extend(theme.assets.iter().map(|(path, bytes)| OutputFile {
        path: path.clone(),
        bytes: bytes.clone(),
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

/// The site's numbers over the published tales.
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

/// A value that may be missing: missing is undefined, so a theme prints nothing for it and an
/// `if` on it is false.
fn maybe<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::UNDEFINED, Into::into)
}

fn readout_value(site: &Site, readout: &Readout) -> Value {
    context! {
        tales => readout.tales,
        links => readout.links,
        last_tale => maybe(readout.last_tale.map(|d| d.to_string())),
        build => maybe(site.build.clone()),
    }
}

/// Who wrote it, from the frontmatter: with `agent`, the agent's name, of kind `agent`; else
/// the `author` as written, of no known kind; with neither, nobody (no author is invented).
fn author_value(fm: &Frontmatter) -> Value {
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => context! { name => agent.clone(), kind => "agent" },
        (None, Some(author)) => context! { name => author.clone() },
        (None, None) => Value::UNDEFINED,
    }
}

/// A tale as other pages list it.
fn summary(p: &Published) -> Value {
    let slug = p.tale.slug.as_str();
    let (minutes, words) = p
        .tale
        .body
        .as_ref()
        .map_or((0, 0), |b| (b.reading_time.minutes, b.reading_time.words));
    context! {
        slug => slug,
        href => tale_href(slug),
        title => p.fm.title.clone(),
        description => maybe(p.fm.description.clone()),
        date => p.fm.date.to_string(),
        minutes => minutes,
        words => words,
        author => author_value(p.fm),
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
        build => maybe(site.build.clone()),
        extra => site.extra.clone(),
    }
}

fn tale_page(
    p: &Published,
    published: &BTreeMap<&str, Published>,
    graph: &Graph,
    site: &Site,
    readout: &Value,
    theme: &Theme,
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

    let sections: Vec<Value> = rendered
        .headings
        .iter()
        .filter(|h| h.level == 2)
        .map(|h| context! { id => h.id.clone(), text => h.text.clone() })
        .collect();
    let tags: Vec<Value> =
        p.fm.tags
            .iter()
            .map(|t| context! { label => t.clone(), href => topic_href(t) })
            .collect();
    let list = |nodes: Vec<&GraphNode>| -> Vec<Value> {
        nodes
            .into_iter()
            .filter_map(|n| published.get(n.slug.as_str()))
            .map(summary)
            .collect()
    };

    let ctx = context! {
        site => site_value(site, &path),
        readout => readout.clone(),
        page => context! {
            path => path.clone(),
            canonical => format!("{}{}", site.url, path),
            description => maybe(p.fm.description.clone()),
        },
        tale => context! {
            tags => tags,
            body => Value::from_safe_string(rendered.html),
            markdown => format!("/tales/{slug}.md"),
            sections => sections,
            linked_from => list(graph.backlinks(slug)),
            links_to => list(graph.outlinks(slug)),
            related => list(graph.related(slug, 2)),
            ..summary(p)
        },
    };
    Ok(theme.env.get_template("tale.html")?.render(ctx)?)
}
