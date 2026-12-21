//! Pages: the data for each tale page, written with the theme's `tale.html`, and the files that
//! go with it. The engine gives data; every word a reader sees is the theme's.

use std::collections::BTreeMap;

use std::collections::BTreeSet;

use agent_tale_core::{
    Author, Authors, Body, Frontmatter, Graph, GraphNode, Revision, SeriesFiles, SeriesSet, Tale,
    Topic, TopicSet,
};
use markdown::mdast::{Node, Root};
use minijinja::Value;
use minijinja::context;

use crate::readout::Readout;
use crate::site::Site;
use crate::theme::{Error, Theme, generated_path};
use crate::{Options, render};

mod graph;
mod machine;

pub use graph::{GRAPH_HREF, GRAPH_JSON_HREF};
pub use machine::FEED_LIMIT;

/// A file of the built site: its path from the site's root (with `/`), and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// What a build made, and what it has to say about the tales.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Built {
    pub files: Vec<OutputFile>,
    /// Not errors: the pages are made anyway. One line each, naming the file.
    pub warnings: Vec<String>,
}

/// An author's address: `/authors/<slug>/`.
pub fn author_href(slug: &str) -> String {
    format!("/authors/{slug}/")
}

/// A series' address: `/series/<slug>/`.
pub fn series_href(slug: &str) -> String {
    format!("/series/{slug}/")
}

/// A tale's address: `/tales/<slug>/`.
pub fn tale_href(slug: &str) -> String {
    format!("/tales/{slug}/")
}

/// The address of the list of all tales.
pub const TALES_HREF: &str = "/tales/";

/// The address of the topics index.
pub const TOPICS_HREF: &str = "/topics/";

/// The address of the page of all authors.
pub const AUTHORS_HREF: &str = "/authors/";

/// The address of the page of all series.
pub const SERIES_HREF: &str = "/series/";

/// The address of the journal's feed (it waits for its own task).
pub const FEED_HREF: &str = "/rss.xml";

/// A topic's address: `/topics/<tag>/`, the tag made into an id by the heading rule.
pub fn topic_href(tag: &str) -> String {
    format!("/topics/{}/", crate::heading_id(tag))
}

/// A tale that gets a page: in the graph, frontmatter good, not a draft.
struct Published<'a> {
    tale: &'a Tale,
    fm: &'a Frontmatter,
}

impl<'a> Published<'a> {
    /// The revision that withdrew it, if it is withdrawn (D28): its page stays, its text is
    /// built nowhere.
    fn withdrawn(&self) -> Option<&'a Revision> {
        self.fm.withdrawn()
    }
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
///   `links`), `licence`, `build`, `description`, `calendar`, `series` (`name`, `slug`,
///   `href`, `count`, `current`), `latest` (the five newest tales, as listed below), and the journal's vocabulary: `spotlight`, `greeting`,
///   `about`, `elsewhere` (see [`site_value`]);
/// - `readout`: `tales`, `links`, `authors`, `first_tale` and `last_tale` (dates), `build`;
/// - `page`: `path`, `canonical`, `description`;
/// - `tale`: `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`, `author`,
///   `tags` (`label`, `href`), `model` (what the tale was written on, from its own frontmatter),
///   `series` (`name`, `slug`, `href`, `part`, `count`, the `previous` and `next` parts, each
///   a tale as listed below with its `part` number, and `parts`, all of them in reading order,
///   the tale itself `current`), `neighbours` (every tale it links to or is
///   linked from, each once: linked-from first, then links-to, each by date then slug; each
///   with `from` and `to` saying which way the links go),
///   `body` (safe HTML), `markdown` (its address),
///   `sections` (the level-2 headings: `id`, `text`), and `linked_from`, `links_to` and
///   `related` (each tale's `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`,
///   `author`).
///
/// An `author` is the tale's `author:` matched to the journal's [`Authors`]: `name`, `kind`
/// (`human` or `agent`), `slug`, `href`, `role`, `model`, `avatar`, `words` (their own words as
/// safe HTML) and `lead` (the first paragraph of them). Unmatched, it is the `name` as written
/// alone, and the build warns. With no `author:` but an `agent:`, it is that `name`, of kind
/// `agent`. With neither, there is none: no author is invented.
///
/// Dates are ISO 8601; the theme's `date` filter writes them.
/// What a journal holds, read: its tales and their graph, its authors, and its series files.
#[derive(Clone, Copy)]
pub struct Journal<'a> {
    pub tales: &'a [Tale],
    pub graph: &'a Graph,
    pub authors: &'a Authors,
    pub series: &'a SeriesFiles,
    /// The journal's own files, by their path in the site (`robots.txt`, `images/a.png`). A file
    /// the engine would write at the same path is left out, and the build says so: the journal's
    /// own file wins. Pages are not covered.
    pub public: &'a [String],
    /// Show draft tales as if published, each marked `draft` in its data (`agent-tale dev`). A
    /// build for the public never does.
    pub drafts: bool,
}

pub fn build_pages(journal: Journal, site: &Site, theme: &Theme) -> Result<Built, Error> {
    let Journal {
        tales,
        graph,
        authors,
        series: series_files,
        public,
        drafts: show_drafts,
    } = journal;
    // With drafts shown, each draft is read as published, and remembered as a draft.
    let mut drafts: BTreeSet<String> = BTreeSet::new();
    let shown: Vec<Tale>;
    let tales: &[Tale] = if show_drafts {
        shown = tales
            .iter()
            .map(|t| {
                let mut t = t.clone();
                if let Ok(fm) = &mut t.frontmatter
                    && fm.draft
                {
                    fm.draft = false;
                    drafts.insert(t.slug.clone());
                }
                t
            })
            .collect();
        &shown
    } else {
        tales
    };
    let has_url = !site.url.trim().is_empty();
    let published = published(tales, graph);
    let readout = readout_value(
        site,
        &count(&published, graph),
        authors_with_tales(&published, authors),
    );
    let href = |slug: &str| published.contains_key(slug).then(|| tale_href(slug));
    let series = SeriesSet::collect(tales, graph);
    let topics = TopicSet::collect(tales, graph);
    let ctx = Context {
        drafts: &drafts,
        has_url,
        feed: has_url || public.iter().any(|p| p == machine::FEED_PATH),
        published: &published,
        graph,
        authors,
        series: &series,
        series_files,
        topics: &topics,
        site,
        readout: &readout,
        href: &href,
    };

    let mut built = Built::default();
    built
        .warnings
        .extend(series.ties().iter().map(|tie| tie.describe()));
    built
        .warnings
        .extend(topics.merges().iter().map(|merge| merge.describe()));
    built.warnings.extend(
        series_files
            .all()
            .iter()
            .filter(|f| !series.all().iter().any(|s| s.slug == f.slug))
            .map(|f| format!("{}: no tale names this series, so it makes no page", f.file)),
    );
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    for p in published.values() {
        if let Some(name) = &p.fm.author
            && authors.find(name).is_none()
        {
            unknown.insert(format!(
                "{}: author \"{name}\" has no file in the authors folder; the name is shown as written, with no author row",
                p.tale.file
            ));
        }
    }
    built.warnings.extend(unknown);
    let files = &mut built.files;
    for p in published.values() {
        let slug = p.tale.slug.as_str();
        let html = tale_page(p, &ctx, theme)?;
        files.push(OutputFile {
            path: format!("tales/{slug}/index.html"),
            bytes: html.into_bytes(),
        });
        files.push(OutputFile {
            path: format!("tales/{slug}.md"),
            bytes: markdown_copy(p, &ctx).into_bytes(),
        });
    }
    let page = |path: String, html: String| OutputFile {
        path,
        bytes: html.into_bytes(),
    };
    files.push(page(
        "tales/index.html".to_owned(),
        list_page(None, &ctx, theme)?,
    ));
    files.push(page(
        "topics/index.html".to_owned(),
        topics_page(&ctx, theme)?,
    ));
    for topic in topics.all() {
        files.push(page(
            format!("topics/{}/index.html", topic.slug),
            list_page(Some(topic), &ctx, theme)?,
        ));
    }
    files.push(page(
        "authors/index.html".to_owned(),
        authors_page(&ctx, theme)?,
    ));
    for author in authors.all() {
        files.push(page(
            format!("authors/{}/index.html", author.slug),
            author_page(author, &ctx, theme)?,
        ));
    }
    files.push(page(
        "series/index.html".to_owned(),
        series_list_page(&ctx, theme)?,
    ));
    for s in series.all() {
        files.push(page(
            format!("series/{}/index.html", s.slug),
            series_page(s, &ctx, theme)?,
        ));
    }
    let view = graph::GraphView::new(&ctx);
    let part = view.part(&ctx);
    files.push(page(
        "index.html".to_owned(),
        graph::home_page(&view, &part, &ctx, theme)?,
    ));
    files.push(page("404.html".to_owned(), not_found_page(&ctx, theme)?));
    files.push(page(
        "graph/index.html".to_owned(),
        graph::graph_page(&view, &ctx, theme)?,
    ));
    files.push(OutputFile {
        path: "graph.json".to_owned(),
        bytes: view.json(&ctx).into_bytes(),
    });
    // The theme's assets: those outside the folders a choice names, and the chosen words' (D44).
    files.extend(theme.published_assets().map(|(path, bytes)| OutputFile {
        path: path.clone(),
        bytes: bytes.clone(),
    }));
    // The theme's generated files, from the graph's ids and numbers only, and `theme`: the
    // theme's own name and words, never a journal's text.
    let data = context! { theme => theme.value(), ..view.generated_value(&part) };
    for name in &theme.generated {
        let text = theme
            .env
            .get_template(&format!("generated/{name}"))?
            .render(&data)?;
        files.push(OutputFile {
            path: generated_path(name)?,
            bytes: text.into_bytes(),
        });
    }

    // What machines read. The feed and the sitemap need the site's address.
    let file = |path: &str, text: String| OutputFile {
        path: path.to_owned(),
        bytes: text.into_bytes(),
    };
    if has_url {
        let sitemap = machine::sitemap(files, &ctx);
        files.push(file(machine::FEED_PATH, machine::feed(&ctx)));
        files.push(file(machine::SITEMAP_PATH, sitemap));
    } else {
        built.warnings.push(
            "the site has no address (url), so the feed, the sitemap, the sitemap line in robots.txt, canonical links and share tags are left out"
                .to_owned(),
        );
    }
    let files = &mut built.files;
    files.push(file(
        machine::LLMS_PATH,
        machine::llms(&ctx, has_url, GRAPH_JSON_HREF),
    ));
    files.push(file(machine::ROBOTS_PATH, machine::robots(&ctx, has_url)));

    // The journal's own file at an address the engine would write wins. Pages are not covered.
    let mut kept = Vec::new();
    built.files.retain(|f| {
        let theirs = !f.path.ends_with(".html") && public.contains(&f.path);
        if theirs {
            kept.push(format!(
                "{}: the journal has its own file at this address, so the engine's is not written",
                f.path
            ));
        }
        !theirs
    });
    built.warnings.extend(kept);
    Ok(built)
}

/// The author as a page shows them: the name, and the kind when it is known. A known author by
/// their file; else the tale's `agent:`, an agent; else its `author:` as written.
fn author_shown(fm: &Frontmatter, ctx: &Context) -> Option<(String, Option<&'static str>)> {
    if let Some(author) = fm.author.as_deref().and_then(|name| ctx.authors.find(name)) {
        return Some((author.name.clone(), Some(author.kind.as_str())));
    }
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => Some((agent.clone(), Some("agent"))),
        (None, Some(author)) => Some((author.clone(), None)),
        (None, None) => None,
    }
}

/// How many published tales this one links to or is linked from, each once, as the graph page
/// counts them.
fn link_count(slug: &str, ctx: &Context) -> usize {
    let mut around: BTreeSet<&str> = BTreeSet::new();
    for n in ctx
        .graph
        .backlinks(slug)
        .into_iter()
        .chain(ctx.graph.outlinks(slug))
    {
        if n.slug != slug && ctx.published.contains_key(n.slug.as_str()) {
            around.insert(n.slug.as_str());
        }
    }
    around.len()
}

/// What a page's head gets as `page`: `path`; with the site's address, `canonical` (a tale's
/// own `canonical:` if it has one) and `share` (`kind` "article" or "website", `title`,
/// `description`, `url`, `site_name`, `card` ("summary", or "summary_large_image" with a
/// share picture), `image` and `image_alt` when the journal has a share picture, and for a tale
/// `published_time` and `author`); `feed`
/// (the feed's address) when there is a feed; and for a tale `description` and `markdown` (its
/// markdown copy). `title` names a page that is not a tale (a topic, an author, a series); the
/// journal's name otherwise.
fn head(ctx: &Context, path: &str, title: Option<&str>, tale: Option<&Published>) -> Value {
    let site = ctx.site;
    let canonical = ctx.has_url.then(|| {
        tale.and_then(|p| p.fm.canonical.clone())
            .unwrap_or_else(|| format!("{}{path}", site.url))
    });
    let description = tale
        .filter(|p| p.withdrawn().is_none())
        .and_then(|p| p.fm.description.clone());
    let image = site
        .share_image
        .as_ref()
        .filter(|_| ctx.has_url)
        .map(|path| format!("{}{path}", site.url));
    let card = if image.is_some() {
        "summary_large_image"
    } else {
        "summary"
    };
    let share = canonical.as_ref().map(|address| {
        let about = description
            .clone()
            .or_else(|| (!site.description.trim().is_empty()).then(|| site.description.clone()));
        match tale {
            Some(p) => context! {
                kind => "article",
                title => p.fm.title.clone(),
                description => maybe(about),
                url => address.clone(),
                site_name => site.title.clone(),
                published_time => p.fm.date.to_string(),
                modified_time => maybe(p.fm.updated.map(|d| d.to_string())),
                author => maybe(author_shown(p.fm, ctx).map(|(name, _)| name)),
                image => maybe(image.clone()),
                image_alt => maybe(site.share_image_alt.clone()),
                card => card,
            },
            None => context! {
                kind => "website",
                title => title.unwrap_or(&site.title).to_owned(),
                description => maybe(about),
                url => address.clone(),
                site_name => site.title.clone(),
                image => maybe(image.clone()),
                image_alt => maybe(site.share_image_alt.clone()),
                card => card,
            },
        }
    });
    context! {
        path => path,
        canonical => maybe(canonical),
        description => maybe(description),
        feed => maybe(ctx.feed.then_some(FEED_HREF)),
        markdown => maybe(tale.map(|p| format!("/tales/{}.md", p.tale.slug))),
        share => maybe(share),
    }
}

/// What every page of one build shares.
struct Context<'a> {
    /// The tales shown although they are drafts (only when drafts are shown).
    drafts: &'a BTreeSet<String>,
    /// Whether the site's address is set: absolute addresses need it.
    has_url: bool,
    /// Whether there is a feed to point to.
    feed: bool,
    published: &'a BTreeMap<&'a str, Published<'a>>,
    graph: &'a Graph,
    authors: &'a Authors,
    series: &'a SeriesSet,
    series_files: &'a SeriesFiles,
    topics: &'a TopicSet,
    site: &'a Site,
    readout: &'a Value,
    href: &'a dyn Fn(&str) -> Option<String>,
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

fn readout_value(site: &Site, readout: &Readout, authors: usize) -> Value {
    context! {
        tales => readout.tales,
        links => readout.links,
        last_tale => maybe(readout.last_tale.map(|d| d.to_string())),
        first_tale => maybe(readout.first_tale.map(|d| d.to_string())),
        authors => authors,
        build => maybe(site.build.clone()),
    }
}

/// How many authors have a published tale: each once, as a page shows them. An author with a
/// file is one author under every name that finds them; one without is their name as written
/// (a tale's `author:`, or else its `agent:`).
fn authors_with_tales(published: &BTreeMap<&str, Published>, authors: &Authors) -> usize {
    published
        .values()
        .filter_map(
            |p| match p.fm.author.as_deref().and_then(|name| authors.find(name)) {
                Some(a) => Some(format!("file:{}", a.slug)),
                None => {
                    p.fm.author
                        .as_ref()
                        .or(p.fm.agent.as_ref())
                        .map(|name| format!("name:{name}"))
                }
            },
        )
        .collect::<BTreeSet<_>>()
        .len()
}

/// How many published tales link to this one: the tales its page lists as `linked_from`.
fn linked_from_count(slug: &str, ctx: &Context) -> usize {
    ctx.graph
        .backlinks(slug)
        .into_iter()
        .filter(|n| ctx.published.contains_key(n.slug.as_str()))
        .count()
}

/// Who wrote it (see [`build_pages`]).
fn author_value(fm: &Frontmatter, ctx: &Context) -> Value {
    if let Some(author) = fm.author.as_deref().and_then(|name| ctx.authors.find(name)) {
        return known_author(author, ctx);
    }
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => context! { name => agent.clone(), kind => "agent" },
        (None, Some(author)) => context! { name => author.clone() },
        (None, None) => Value::UNDEFINED,
    }
}

fn known_author(author: &Author, ctx: &Context) -> Value {
    let words = render(&author.body, ctx.href, &Options::default()).html;
    // The short words: the author's summary, or else the first paragraph of their words.
    let lead = match &author.summary {
        Some(summary) => Some(format!("<p>{}</p>", crate::theme::escape_html(summary))),
        None => first_paragraph(&author.body)
            .map(|body| render(&body, ctx.href, &Options::default()).html),
    };
    context! {
        name => author.name.clone(),
        kind => author.kind.as_str(),
        slug => author.slug.clone(),
        href => author_href(&author.slug),
        role => maybe(author.role.clone()),
        model => maybe(author.model.clone()),
        avatar => maybe(author.avatar.clone()),
        words => Value::from_safe_string(words),
        lead => maybe(lead.map(Value::from_safe_string)),
    }
}

/// The tale's series, if it is a part of one.
fn series_value(slug: &str, ctx: &Context) -> Value {
    let Some(part) = ctx.series.part_of(slug) else {
        return Value::UNDEFINED;
    };
    let neighbour = |slug: Option<&str>, number: usize| {
        maybe(slug.and_then(|s| ctx.published.get(s)).map(|p| {
            context! { part => number, ..summary(p, ctx) }
        }))
    };
    context! {
        name => part.series.name.clone(),
        slug => part.series.slug.clone(),
        href => series_href(&part.series.slug),
        part => part.index + 1,
        count => part.series.parts.len(),
        previous => neighbour(part.previous(), part.index),
        next => neighbour(part.next(), part.index + 2),
        // Every part in reading order, as previous and next are, the tale itself `current`.
        parts => part
            .series
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, s)| ctx.published.get(s.as_str()).map(|p| (i, s, p)))
            .map(|(i, s, p)| context! { part => i + 1, current => s == slug, ..summary(p, ctx) })
            .collect::<Vec<_>>(),
    }
}

/// The tales this one links to or is linked from, each once (see [`build_pages`]).
fn neighbours_value(slug: &str, ctx: &Context) -> Vec<Value> {
    let by_date = |nodes: Vec<&GraphNode>| {
        let mut found: Vec<&Published> = nodes
            .into_iter()
            .filter_map(|n| ctx.published.get(n.slug.as_str()))
            .collect();
        found.sort_by(|a, b| {
            (a.fm.date.as_millisecond(), &a.tale.slug)
                .cmp(&(b.fm.date.as_millisecond(), &b.tale.slug))
        });
        found
    };
    let from = by_date(ctx.graph.backlinks(slug));
    let to = by_date(ctx.graph.outlinks(slug));
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    from.iter()
        .chain(to.iter())
        .filter(|p| seen.insert(p.tale.slug.as_str()))
        .map(|p| {
            let s = p.tale.slug.as_str();
            context! {
                from => from.iter().any(|q| q.tale.slug == s),
                to => to.iter().any(|q| q.tale.slug == s),
                ..summary(p, ctx)
            }
        })
        .collect()
}

/// The body cut to its first paragraph, if it has one.
fn first_paragraph(body: &Body) -> Option<Body> {
    let Node::Root(root) = &body.tree else {
        return None;
    };
    let paragraph = root
        .children
        .iter()
        .find(|n| matches!(n, Node::Paragraph(_)))?;
    Some(Body {
        tree: Node::Root(Root {
            children: vec![paragraph.clone()],
            position: root.position.clone(),
        }),
        ..body.clone()
    })
}

/// A tale as other pages list it: `slug`, `href`, `title`, `description`, `date`, `minutes`,
/// `words`, `author`, `series`, `linked_from_count` (how many tales link to it), `lang` (its own
/// language, when it is not the journal's), `draft`, `withdrawn`, and `cover` (`src`, `alt`)
/// when it has one.
fn summary(p: &Published, ctx: &Context) -> Value {
    let slug = p.tale.slug.as_str();
    let (minutes, words) = p
        .tale
        .body
        .as_ref()
        .map_or((0, 0), |b| (b.reading_time.minutes, b.reading_time.words));
    // A withdrawn tale is listed, with no description and no reading time (D28).
    let withdrawn = p.withdrawn();
    let shown = |v: Value| {
        if withdrawn.is_some() {
            Value::UNDEFINED
        } else {
            v
        }
    };
    context! {
        slug => slug,
        href => tale_href(slug),
        title => p.fm.title.clone(),
        description => shown(maybe(p.fm.description.clone())),
        date => p.fm.date.to_string(),
        minutes => shown(Value::from(minutes)),
        words => shown(Value::from(words)),
        author => author_value(p.fm, ctx),
        series => series_short(slug, ctx),
        linked_from_count => linked_from_count(slug, ctx),
        // The tale's own language, only when it is not the journal's (D36).
        lang => maybe(p.fm.lang.clone().filter(|l| !l.eq_ignore_ascii_case(&ctx.site.language))),
        draft => ctx.drafts.contains(slug),
        withdrawn => maybe(withdrawn.map(|r| revision_value(r, p.fm, ctx))),
        // The tale's cover, for a theme to show: none for a withdrawn tale.
        cover => shown(maybe(p.fm.cover.as_ref().map(|src| context! {
            src => src.clone(),
            alt => p.fm.cover_alt.clone().unwrap_or_default(),
        }))),
    }
}

// ─── Revisions (D26, D28) ───

/// Who made a revision, as an author is shown: `name`, `kind`, `slug` and `href` when they have
/// a file; the `name` as written when they don't.
fn reviser_value(by: &str, ctx: &Context) -> Value {
    match ctx.authors.find(by) {
        Some(a) => context! {
            name => a.name.clone(),
            kind => a.kind.as_str(),
            slug => a.slug.clone(),
            href => author_href(&a.slug),
        },
        None => context! { name => by.to_owned() },
    }
}

/// The name a revision is shown under: the reviser's own, from their file, or as written.
fn reviser_name(by: &str, ctx: &Context) -> String {
    ctx.authors
        .find(by)
        .map_or_else(|| by.to_owned(), |a| a.name.clone())
}

/// Whether the tale's own author made this revision: the same file, or the same name as
/// written. The same test whether they are a person or an agent.
fn by_its_author(by: &str, fm: &Frontmatter, ctx: &Context) -> bool {
    let Some(author) = fm.author.as_deref().or(fm.agent.as_deref()) else {
        return false;
    };
    match (ctx.authors.find(author), ctx.authors.find(by)) {
        (Some(a), Some(b)) => a.slug == b.slug,
        _ => author == by,
    }
}

/// A revision as a page shows it: `date`, `kind` (`correct`, `replace` or `withdraw`), `reason`,
/// `by` (the reviser, see [`reviser_value`]) and `by_other` (made by someone other than the
/// tale's author).
fn revision_value(r: &Revision, fm: &Frontmatter, ctx: &Context) -> Value {
    context! {
        date => r.date.to_string(),
        kind => r.kind.as_str(),
        reason => r.reason.clone(),
        by => reviser_value(&r.by, ctx),
        by_other => !by_its_author(&r.by, fm, ctx),
    }
}

/// The one line that stands for a withdrawn tale's text in what machines read: `This tale was
/// withdrawn on 2026-12-20 by Vashira: No longer true.`
fn withdrawn_notice(r: &Revision, ctx: &Context) -> String {
    let (y, m, d) = r.date.ymd();
    format!(
        "This tale was withdrawn on {y:04}-{m:02}-{d:02} by {}: {}",
        reviser_name(&r.by, ctx),
        r.reason
    )
}

/// `/tales/<slug>.md`: the tale's file as written; for a withdrawn tale, its frontmatter as
/// written without its description, and the notice, not its text.
fn markdown_copy(p: &Published, ctx: &Context) -> String {
    let Some(r) = p.withdrawn() else {
        return p.tale.raw.clone();
    };
    // The description is a summary of the text that was withdrawn, so it goes too.
    let frontmatter = agent_tale_core::frontmatter_without(&p.tale.raw, "description");
    let ending = if frontmatter.ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = frontmatter.to_owned();
    if !out.ends_with('\n') {
        out.push_str(ending);
    }
    out.push_str(&withdrawn_notice(r, ctx));
    out.push_str(ending);
    out
}

/// A tale's series as a list shows it: `name`, `href`, `part`, `count`.
fn series_short(slug: &str, ctx: &Context) -> Value {
    ctx.series.part_of(slug).map_or(Value::UNDEFINED, |part| {
        context! {
            name => part.series.name.clone(),
            href => series_href(&part.series.slug),
            part => part.index + 1,
            count => part.series.parts.len(),
        }
    })
}

// ─── The list pages and the topics index ───

/// Tales, newest first; ties by slug.
fn newest_first<'a>(
    slugs: impl IntoIterator<Item = &'a str>,
    ctx: &'a Context,
) -> Vec<&'a Published<'a>> {
    let mut found: Vec<&Published> = slugs
        .into_iter()
        .filter_map(|s| ctx.published.get(s))
        .collect();
    found.sort_by(|a, b| {
        b.fm.date
            .as_millisecond()
            .cmp(&a.fm.date.as_millisecond())
            .then_with(|| a.tale.slug.cmp(&b.tale.slug))
    });
    found
}

/// Tales grouped by month (`key` `2026-04`, `date` of the group's newest tale, `count`, `tales`),
/// newest first.
fn months_value(tales: &[&Published], ctx: &Context) -> Vec<Value> {
    let mut months: Vec<(String, Vec<&Published>)> = Vec::new();
    for p in tales {
        let (year, month, _) = p.fm.date.ymd();
        let key = format!("{year:04}-{month:02}");
        match months.last_mut() {
            Some((last, group)) if *last == key => group.push(p),
            _ => months.push((key, vec![p])),
        }
    }
    months
        .into_iter()
        .map(|(key, group)| {
            context! {
                key => key,
                date => group[0].fm.date.to_string(),
                count => group.len(),
                tales => group.iter().map(|p| summary(p, ctx)).collect::<Vec<_>>(),
            }
        })
        .collect()
}

fn topic_value(topic: &Topic) -> Value {
    context! {
        name => topic.name.clone(),
        slug => topic.slug.clone(),
        href => topic_href(&topic.name),
        count => topic.tales.len(),
    }
}

/// The letter a topic is filed under: A to Z, or `None` for anything else.
fn letter_of(name: &str) -> Option<char> {
    name.chars()
        .next()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
}

/// Every topic, and the ways to list them: `all` (by name), `row` (two or more tales, most
/// first, ties by name), `count`, `groups` (`letter`, or none for the rest; `id`; `topics`),
/// `letters` (A to Z: `letter`, `id`, `has`) and `others` (whether any name starts with
/// something else).
fn topics_value(ctx: &Context) -> Value {
    let all = ctx.topics.all();
    let by_name = |a: &&Topic, b: &&Topic| {
        (a.name.to_lowercase(), &a.name).cmp(&(b.name.to_lowercase(), &b.name))
    };
    let mut row: Vec<&Topic> = all.iter().filter(|t| t.tales.len() >= 2).collect();
    row.sort_by(|a, b| {
        b.tales
            .len()
            .cmp(&a.tales.len())
            .then_with(|| by_name(a, b))
    });
    let letter_id = |c: Option<char>| match c {
        Some(c) => format!("letter-{}", c.to_ascii_lowercase()),
        None => "letter-other".to_owned(),
    };
    let groups: Vec<Value> = ('A'..='Z')
        .map(Some)
        .chain([None])
        .filter_map(|letter| {
            let topics: Vec<Value> = all
                .iter()
                .filter(|t| letter_of(&t.name) == letter)
                .map(topic_value)
                .collect();
            (!topics.is_empty()).then(|| {
                context! {
                    letter => maybe(letter.map(String::from)),
                    id => letter_id(letter),
                    topics => topics,
                }
            })
        })
        .collect();
    let letters: Vec<Value> = ('A'..='Z')
        .map(|c| {
            context! {
                letter => c.to_string(),
                id => letter_id(Some(c)),
                has => all.iter().any(|t| letter_of(&t.name) == Some(c)),
            }
        })
        .collect();
    context! {
        all => all.iter().map(topic_value).collect::<Vec<_>>(),
        row => row.into_iter().map(topic_value).collect::<Vec<_>>(),
        count => all.len(),
        groups => groups,
        letters => letters,
        others => all.iter().any(|t| letter_of(&t.name).is_none()),
    }
}

/// The side column of the list pages: `series` (`name`, `href`, `parts`, and `author` when
/// every part has the same one), `authors` (each with `tales`, how many published tales name
/// them), `feed`.
fn side_value(ctx: &Context) -> Value {
    let author_of = |p: &Published| {
        p.fm.author
            .as_deref()
            .and_then(|name| ctx.authors.find(name))
            .map(|a| a.slug.clone())
    };
    let series: Vec<Value> = ctx
        .series
        .all()
        .iter()
        .map(|s| {
            let authors: BTreeSet<Option<String>> = s
                .parts
                .iter()
                .filter_map(|slug| ctx.published.get(slug.as_str()))
                .map(&author_of)
                .collect();
            let author = match authors.iter().collect::<Vec<_>>().as_slice() {
                [Some(slug)] => ctx
                    .authors
                    .find(slug)
                    .map_or(Value::UNDEFINED, |a| known_author(a, ctx)),
                _ => Value::UNDEFINED,
            };
            context! {
                name => s.name.clone(),
                slug => s.slug.clone(),
                href => series_href(&s.slug),
                parts => s.parts.len(),
                author => author,
            }
        })
        .collect();
    let authors: Vec<Value> = ctx
        .authors
        .all()
        .iter()
        .map(|a| {
            let tales = ctx
                .published
                .values()
                .filter(|p| author_of(p).as_deref() == Some(a.slug.as_str()))
                .count();
            context! { tales => tales, ..known_author(a, ctx) }
        })
        .collect();
    context! {
        series => series,
        authors => authors,
        feed => FEED_HREF,
    }
}

/// `/tales/`, or one topic's page: the same page with the topic.
fn list_page(topic: Option<&Topic>, ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let (path, tales) = match topic {
        Some(t) => (
            topic_href(&t.name),
            newest_first(t.tales.iter().map(String::as_str), ctx),
        ),
        None => (
            TALES_HREF.to_owned(),
            newest_first(ctx.published.keys().copied(), ctx),
        ),
    };
    let page = context! {
        site => site_value(ctx, TALES_HREF, None),
        readout => ctx.readout.clone(),
        page => head(ctx, &path, topic.map(|t| t.name.as_str()), None),
        list => context! {
            count => tales.len(),
            months => months_value(&tales, ctx),
            tales => tales.iter().map(|p| summary(p, ctx)).collect::<Vec<_>>(),
            topic => topic.map_or(Value::UNDEFINED, topic_value),
        },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        topics => context! { href => TOPICS_HREF, ..topics_value(ctx) },
        side => side_value(ctx),
    };
    theme.page("list.html", page)
}

/// `/topics/`: every topic, by letter.
fn topics_page(ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let page = context! {
        site => site_value(ctx, TALES_HREF, None),
        readout => ctx.readout.clone(),
        page => head(ctx, TOPICS_HREF, None, None),
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        topics => context! { href => TOPICS_HREF, ..topics_value(ctx) },
    };
    theme.page("topics.html", page)
}

/// How many tales `site.latest` holds: a rail shows three, and leaves out the page it is on.
const LATEST: usize = 5;

/// What every page gets as `site`. `path` decides which menu item is current, and `series` which
/// series is: the page's own series, or the series of the tale it shows.
fn site_value(ctx: &Context, path: &str, series: Option<&str>) -> Value {
    let site = ctx.site;
    let all_series: Vec<Value> = series_newest_first(ctx)
        .into_iter()
        .map(|s| {
            context! {
                name => s.name.clone(),
                slug => s.slug.clone(),
                href => series_href(&s.slug),
                count => s.parts.iter().filter(|p| ctx.published.contains_key(p.as_str())).count(),
                current => series == Some(s.slug.as_str()),
            }
        })
        .collect();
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
        description => maybe((!site.description.trim().is_empty()).then(|| site.description.clone())),
        calendar => site.calendar.as_str(),
        series => all_series,
        // The five newest tales, as the list of all tales shows them, for a rail of the latest.
        latest => newest_first(ctx.published.keys().copied(), ctx)
            .into_iter()
            .take(LATEST)
            .map(|p| summary(p, ctx))
            .collect::<Vec<_>>(),
        spotlight => maybe(site.spotlight.as_ref().map(spotlight_value)),
        greeting => maybe(site.greeting.as_ref().map(|g| context! {
            headline => g.headline.clone(),
            line => maybe(g.line.clone()),
        })),
        about => maybe(site.about.as_ref().map(|a| context! {
            title => a.title.clone(),
            text => a.text.clone(),
            paragraphs => a.paragraphs(),
        })),
        elsewhere => site
            .elsewhere
            .iter()
            .map(|p| context! { label => p.label.clone(), name => maybe(p.name.clone()), href => p.to.clone() })
            .collect::<Vec<_>>(),
    }
}

/// The spotlight as a template gets it: `title`, `link` and `more` (each `label`, `href`),
/// `label`, `note`, `lead`, `text`, `picture`, `picture_dark`, `picture_narrow`,
/// `picture_narrow_dark`, `picture_alt`. A field not set is missing.
fn spotlight_value(s: &agent_tale_core::Spotlight) -> Value {
    let link = |l: &agent_tale_core::SettingsLink| context! { label => l.label.clone(), href => l.to.clone() };
    context! {
        title => s.title.clone(),
        link => link(&s.link),
        more => maybe(s.more.as_ref().map(link)),
        label => maybe(s.label.clone()),
        note => maybe(s.note.clone()),
        lead => maybe(s.lead.clone()),
        text => maybe(s.text.clone()),
        picture => maybe(s.picture.clone()),
        picture_dark => maybe(s.picture_dark.clone()),
        picture_narrow => maybe(s.picture_narrow.clone()),
        picture_narrow_dark => maybe(s.picture_narrow_dark.clone()),
        picture_alt => maybe(s.picture_alt.clone()),
    }
}

fn tale_page(p: &Published, ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let Context {
        published,
        graph,
        readout,
        href,
        ..
    } = ctx;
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
            .map(|q| summary(q, ctx))
            .collect()
    };
    // "Keep reading" leaves withdrawn tales out.
    let related: Vec<&GraphNode> = graph
        .related(slug, 2)
        .into_iter()
        .filter(|n| {
            published
                .get(n.slug.as_str())
                .is_some_and(|q| q.withdrawn().is_none())
        })
        .collect();
    let revisions: Vec<Value> =
        p.fm.revisions
            .iter()
            .map(|r| revision_value(r, p.fm, ctx))
            .collect();
    // A withdrawn tale: no text, no index, no neighbours, no links out.
    let withdrawn = p.withdrawn().is_some();
    let unless_withdrawn = |v: Value| if withdrawn { Value::UNDEFINED } else { v };

    let ctx = context! {
        site => site_value(
            ctx,
            &path,
            ctx.series.part_of(slug).map(|part| part.series.slug.as_str()),
        ),
        readout => (*readout).clone(),
        page => head(ctx, &path, None, Some(p)),
        tale => context! {
            tags => tags,
            model => maybe(p.fm.model.clone()),
            series => series_value(slug, ctx),
            neighbours => if withdrawn { Vec::new() } else { neighbours_value(slug, ctx) },
            body => unless_withdrawn(Value::from_safe_string(rendered.html)),
            markdown => format!("/tales/{slug}.md"),
            sections => if withdrawn { Vec::new() } else { sections },
            linked_from => list(graph.backlinks(slug)),
            links_to => if withdrawn { Vec::new() } else { list(graph.outlinks(slug)) },
            related => list(related),
            revisions => revisions.clone(),
            latest_revision => maybe(revisions.last().cloned()),
            ..summary(p, ctx)
        },
    };
    theme.page("tale.html", ctx)
}

// ─── The authors pages and the series pages ───

/// An author's published tales, newest first.
fn tales_by<'a>(author: &Author, ctx: &'a Context) -> Vec<&'a Published<'a>> {
    let slugs = ctx.published.values().filter(|p| {
        p.fm.author
            .as_deref()
            .and_then(|name| ctx.authors.find(name))
            .is_some_and(|a| a.slug == author.slug)
    });
    newest_first(slugs.map(|p| p.tale.slug.as_str()), ctx)
}

/// An author as the authors page lists them: with `tales` (how many), `latest` and `first`
/// (dates, when there are tales).
fn author_row(author: &Author, ctx: &Context) -> Value {
    let tales = tales_by(author, ctx);
    context! {
        tales => tales.len(),
        latest => maybe(tales.first().map(|p| p.fm.date.to_string())),
        first => maybe(tales.last().map(|p| p.fm.date.to_string())),
        ..known_author(author, ctx)
    }
}

fn authors_value(ctx: &Context) -> Value {
    let all = ctx.authors.all();
    let humans = all
        .iter()
        .filter(|a| a.kind == agent_tale_core::AuthorKind::Human)
        .count();
    context! {
        href => AUTHORS_HREF,
        all => all.iter().map(|a| author_row(a, ctx)).collect::<Vec<_>>(),
        count => context! { all => all.len(), human => humans, agent => all.len() - humans },
    }
}

/// Topics with two or more of these tales, most first, ties by name.
fn topics_of(tales: &[&Published], least: usize, ctx: &Context) -> Vec<Value> {
    let slugs: BTreeSet<&str> = tales.iter().map(|p| p.tale.slug.as_str()).collect();
    let mut found: Vec<(&Topic, usize)> = ctx
        .topics
        .all()
        .iter()
        .map(|t| {
            (
                t,
                t.tales
                    .iter()
                    .filter(|s| slugs.contains(s.as_str()))
                    .count(),
            )
        })
        .filter(|(_, n)| *n >= least)
        .collect();
    found.sort_by(|(a, x), (b, y)| {
        y.cmp(x)
            .then_with(|| (a.name.to_lowercase(), &a.name).cmp(&(b.name.to_lowercase(), &b.name)))
    });
    found
        .into_iter()
        .map(|(t, n)| context! { count => n, ..topic_value(t) })
        .collect()
}

/// `/authors/<slug>/`.
fn author_page(author: &Author, ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let tales = tales_by(author, ctx);
    let path = author_href(&author.slug);
    let series: Vec<Value> = ctx
        .series
        .all()
        .iter()
        .filter(|s| {
            s.parts
                .iter()
                .any(|p| tales.iter().any(|t| &t.tale.slug == p))
        })
        .map(|s| series_full(s, ctx))
        .collect();
    let others: Vec<Value> = ctx
        .authors
        .all()
        .iter()
        .filter(|a| a.slug != author.slug)
        .map(|a| author_row(a, ctx))
        .collect();
    let page = context! {
        site => site_value(ctx, AUTHORS_HREF, None),
        readout => ctx.readout.clone(),
        page => head(ctx, &path, Some(&author.name), None),
        author => context! {
            tales => tales.iter().map(|p| summary(p, ctx)).collect::<Vec<_>>(),
            count => tales.len(),
            first => maybe(tales.last().map(|p| p.fm.date.to_string())),
            latest => maybe(tales.first().map(|p| p.fm.date.to_string())),
            topics => topics_of(&tales, 2, ctx),
            series => series,
            others => others,
            ..known_author(author, ctx)
        },
        authors => authors_value(ctx),
        feed => FEED_HREF,
    };
    theme.page("author.html", page)
}

/// Where the not-found page is written: `/404.html`, the file static hosts serve for an address
/// they do not have.
pub const NOT_FOUND_HREF: &str = "/404.html";

/// `/404.html` (the theme's `not-found.html`). Served for any unknown address at any depth, so
/// every address in it must start from the site's root. It has no canonical address and is
/// listed nowhere; `page.noindex` asks search engines to leave it out. It gets the usual `site`
/// (with nothing current in the menu) and `readout`, and the addresses `all_tales`, `home` and
/// `graph`.
fn not_found_page(ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let page = context! {
        site => site_value(ctx, NOT_FOUND_HREF, None),
        readout => ctx.readout.clone(),
        page => context! {
            path => NOT_FOUND_HREF,
            noindex => true,
            feed => maybe(ctx.feed.then_some(FEED_HREF)),
        },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        home => context! { href => "/" },
        graph => context! { href => GRAPH_HREF },
    };
    theme.page("not-found.html", page)
}

/// `/authors/`.
fn authors_page(ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let page = context! {
        site => site_value(ctx, AUTHORS_HREF, None),
        readout => ctx.readout.clone(),
        page => head(ctx, AUTHORS_HREF, None, None),
        authors => authors_value(ctx),
    };
    theme.page("authors.html", page)
}

/// A series with everything a page shows of it: `name`, `slug`, `href`, `description` (from its
/// file), `parts` (each tale with its `part` number), `count`, `authors` (of its parts, each
/// once, in reading order), `first` and `last` (dates), `minutes` (the parts' reading times
/// added up), `start` (part 1's address).
fn series_full(series: &agent_tale_core::Series, ctx: &Context) -> Value {
    let parts: Vec<&Published> = series
        .parts
        .iter()
        .filter_map(|s| ctx.published.get(s.as_str()))
        .collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let authors: Vec<Value> = parts
        .iter()
        .filter_map(|p| p.fm.author.as_deref().and_then(|n| ctx.authors.find(n)))
        .filter(|a| seen.insert(a.slug.clone()))
        .map(|a| known_author(a, ctx))
        .collect();
    let first = parts
        .iter()
        .min_by_key(|p| p.fm.date.as_millisecond())
        .map(|p| p.fm.date.to_string());
    let last = parts
        .iter()
        .max_by_key(|p| p.fm.date.as_millisecond())
        .map(|p| p.fm.date.to_string());
    let minutes: u64 = parts
        .iter()
        .filter(|p| p.withdrawn().is_none())
        .filter_map(|p| p.tale.body.as_ref())
        .map(|b| b.reading_time.minutes)
        .sum();
    context! {
        name => series.name.clone(),
        slug => series.slug.clone(),
        href => series_href(&series.slug),
        description => maybe(ctx.series_files.get(&series.slug).and_then(|f| f.description.clone())),
        parts => parts
            .iter()
            .enumerate()
            .map(|(i, p)| context! { part => i + 1, ..summary(p, ctx) })
            .collect::<Vec<_>>(),
        count => parts.len(),
        authors => authors,
        first => maybe(first),
        last => maybe(last),
        minutes => minutes,
        start => maybe(parts.first().map(|p| tale_href(&p.tale.slug))),
    }
}

/// Every series, its latest part newest first; ties by slug.
fn series_newest_first<'a>(ctx: &'a Context) -> Vec<&'a agent_tale_core::Series> {
    let latest = |s: &agent_tale_core::Series| {
        s.parts
            .iter()
            .filter_map(|p| ctx.published.get(p.as_str()))
            .map(|p| p.fm.date.as_millisecond())
            .max()
            .unwrap_or(i64::MIN)
    };
    let mut all: Vec<&agent_tale_core::Series> = ctx.series.all().iter().collect();
    all.sort_by(|a, b| latest(b).cmp(&latest(a)).then_with(|| a.slug.cmp(&b.slug)));
    all
}

/// `/series/`.
fn series_list_page(ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let all: Vec<Value> = series_newest_first(ctx)
        .into_iter()
        .map(|s| series_full(s, ctx))
        .collect();
    let page = context! {
        site => site_value(ctx, SERIES_HREF, None),
        readout => ctx.readout.clone(),
        page => head(ctx, SERIES_HREF, None, None),
        series => context! { href => SERIES_HREF, count => all.len(), all => all },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        topics => context! { href => TOPICS_HREF },
    };
    theme.page("series-list.html", page)
}

/// `/series/<slug>/`: the series, the topics across its parts, and the newest tales outside it.
fn series_page(
    series: &agent_tale_core::Series,
    ctx: &Context,
    theme: &Theme,
) -> Result<String, Error> {
    let parts: Vec<&Published> = series
        .parts
        .iter()
        .filter_map(|s| ctx.published.get(s.as_str()))
        .collect();
    let outside = newest_first(
        ctx.published
            .keys()
            .copied()
            .filter(|s| !series.parts.iter().any(|p| p == s)),
        ctx,
    );
    let path = series_href(&series.slug);
    let page = context! {
        site => site_value(ctx, SERIES_HREF, Some(&series.slug)),
        readout => ctx.readout.clone(),
        page => head(ctx, &path, Some(&series.name), None),
        series => context! {
            topics => topics_of(&parts, 1, ctx),
            more => outside.iter().map(|p| summary(p, ctx)).collect::<Vec<_>>(),
            ..series_full(series, ctx)
        },
        all_series => context! { href => SERIES_HREF, count => ctx.series.all().len() },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
    };
    theme.page("series.html", page)
}
