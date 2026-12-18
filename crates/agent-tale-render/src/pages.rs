//! Pages: the data for each tale page, written with the theme's `tale.html`, and the files that
//! go with it. The engine gives data; every word a reader sees is the theme's.

use std::collections::BTreeMap;

use std::collections::BTreeSet;

use agent_tale_core::{
    Author, Authors, Body, Frontmatter, Graph, GraphNode, SeriesSet, Tale, Topic, TopicSet,
};
use markdown::mdast::{Node, Root};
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
/// - `tale`: `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`, `author`,
///   `tags` (`label`, `href`), `model` (what the tale was written on, from its own frontmatter),
///   `series` (`name`, `slug`, `href`, `part`, `count`, and the `previous` and `next` parts, each
///   a tale as listed below with its `part` number), `neighbours` (every tale it links to or is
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
pub fn build_pages(
    tales: &[Tale],
    graph: &Graph,
    authors: &Authors,
    site: &Site,
    theme: &Theme,
) -> Result<Built, Error> {
    let published = published(tales, graph);
    let readout = readout_value(site, &count(&published, graph));
    let href = |slug: &str| published.contains_key(slug).then(|| tale_href(slug));
    let series = SeriesSet::collect(tales, graph);
    let topics = TopicSet::collect(tales, graph);
    let ctx = Context {
        published: &published,
        graph,
        authors,
        series: &series,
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
            bytes: p.tale.raw.clone().into_bytes(),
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
    files.extend(theme.assets.iter().map(|(path, bytes)| OutputFile {
        path: path.clone(),
        bytes: bytes.clone(),
    }));
    Ok(built)
}

/// What every page of one build shares.
struct Context<'a> {
    published: &'a BTreeMap<&'a str, Published<'a>>,
    graph: &'a Graph,
    authors: &'a Authors,
    series: &'a SeriesSet,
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

fn readout_value(site: &Site, readout: &Readout) -> Value {
    context! {
        tales => readout.tales,
        links => readout.links,
        last_tale => maybe(readout.last_tale.map(|d| d.to_string())),
        build => maybe(site.build.clone()),
    }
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
    let lead =
        first_paragraph(&author.body).map(|body| render(&body, ctx.href, &Options::default()).html);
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

/// A tale as other pages list it.
fn summary(p: &Published, ctx: &Context) -> Value {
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
        author => author_value(p.fm, ctx),
        series => series_short(slug, ctx),
    }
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
        site => site_value(ctx.site, TALES_HREF),
        readout => ctx.readout.clone(),
        page => context! {
            path => path.clone(),
            canonical => format!("{}{}", ctx.site.url, path),
        },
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
    Ok(theme.env.get_template("list.html")?.render(page)?)
}

/// `/topics/`: every topic, by letter.
fn topics_page(ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let page = context! {
        site => site_value(ctx.site, TALES_HREF),
        readout => ctx.readout.clone(),
        page => context! {
            path => TOPICS_HREF,
            canonical => format!("{}{}", ctx.site.url, TOPICS_HREF),
        },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        topics => context! { href => TOPICS_HREF, ..topics_value(ctx) },
    };
    Ok(theme.env.get_template("topics.html")?.render(page)?)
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

fn tale_page(p: &Published, ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let Context {
        published,
        graph,
        site,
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

    let ctx = context! {
        site => site_value(site, &path),
        readout => (*readout).clone(),
        page => context! {
            path => path.clone(),
            canonical => format!("{}{}", site.url, path),
            description => maybe(p.fm.description.clone()),
        },
        tale => context! {
            tags => tags,
            model => maybe(p.fm.model.clone()),
            series => series_value(slug, ctx),
            neighbours => neighbours_value(slug, ctx),
            body => Value::from_safe_string(rendered.html),
            markdown => format!("/tales/{slug}.md"),
            sections => sections,
            linked_from => list(graph.backlinks(slug)),
            links_to => list(graph.outlinks(slug)),
            related => list(graph.related(slug, 2)),
            ..summary(p, ctx)
        },
    };
    Ok(theme.env.get_template("tale.html")?.render(ctx)?)
}
