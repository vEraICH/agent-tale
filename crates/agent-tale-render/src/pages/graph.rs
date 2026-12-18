//! The graph: the data for `/graph/`, the file `/graph.json`, and the data a theme's generated
//! files get.
//!
//! Every published tale is a node, with an id the engine makes: `t0`, `t1`, … by its place in
//! the order "most linked first" (by number of links, then newest, then slug). Every pair of
//! tales joined by a link, either way, is one link (`e0`, `e1`, …), as the readout counts them.
//! The linked tales get a place on the disc from [`lay_out`]; the rest have none (the page's
//! tray).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use agent_tale_core::json::Json;
use agent_tale_core::layout::{Point, lay_out};
use minijinja::Value;
use minijinja::context;

use super::{Context, Published, TALES_HREF, maybe, site_value, summary};
use crate::theme::{Error, Theme};

/// The graph page's address.
pub const GRAPH_HREF: &str = "/graph/";
/// The graph as data, for the page's script and for agents.
pub const GRAPH_JSON_HREF: &str = "/graph.json";

/// The graph of the published tales.
pub(super) struct GraphView<'a> {
    /// Most linked first: a tale's place here is its id's number.
    nodes: Vec<ViewNode<'a>>,
    /// Each pair once, by the lower id and then the higher.
    links: Vec<ViewLink>,
}

struct ViewNode<'a> {
    tale: &'a Published<'a>,
    /// Tales it links to or is linked from, each once.
    links: usize,
    links_to: Vec<usize>,
    linked_from: Vec<usize>,
    /// Both of the above, each once, in id order.
    neighbours: Vec<usize>,
    /// Its place on the disc, if it has a link.
    at: Option<Point>,
}

struct ViewLink {
    /// The tale that links; for a link both ways, the lower id.
    from: usize,
    to: usize,
    both: bool,
}

fn tale_id(i: usize) -> String {
    format!("t{i}")
}

fn link_id(i: usize) -> String {
    format!("e{i}")
}

fn ids(list: &[usize]) -> Vec<String> {
    list.iter().map(|&i| tale_id(i)).collect()
}

impl<'a> GraphView<'a> {
    pub(super) fn new(ctx: &Context<'a>) -> Self {
        let published = ctx.published;
        // Every link between two different published tales, by direction, once.
        let ways: BTreeSet<(&str, &str)> = ctx
            .graph
            .edges()
            .iter()
            .map(|e| (e.source.as_str(), e.target.as_str()))
            .filter(|(s, t)| s != t && published.contains_key(s) && published.contains_key(t))
            .collect();
        let mut around: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for &(s, t) in &ways {
            around.entry(s).or_default().insert(t);
            around.entry(t).or_default().insert(s);
        }
        let count = |slug: &str| around.get(slug).map_or(0, BTreeSet::len);

        let mut order: Vec<&'a Published<'a>> = published.values().collect();
        order.sort_by_cached_key(|p| {
            let slug = p.tale.slug.as_str();
            (
                Reverse(count(slug)),
                Reverse(p.fm.date.as_millisecond()),
                slug.to_owned(),
            )
        });
        let place: BTreeMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(i, p)| (p.tale.slug.as_str(), i))
            .collect();

        let mut nodes: Vec<ViewNode> = order
            .iter()
            .map(|&tale| {
                let slug = tale.tale.slug.as_str();
                let sorted = |it: &mut dyn Iterator<Item = usize>| {
                    let mut v: Vec<usize> = it.collect();
                    v.sort_unstable();
                    v.dedup();
                    v
                };
                let links_to = sorted(
                    &mut ways
                        .iter()
                        .filter(|(s, _)| *s == slug)
                        .map(|(_, t)| place[t]),
                );
                let linked_from = sorted(
                    &mut ways
                        .iter()
                        .filter(|(_, t)| *t == slug)
                        .map(|(s, _)| place[s]),
                );
                let neighbours = sorted(&mut links_to.iter().chain(&linked_from).copied());
                ViewNode {
                    tale,
                    links: neighbours.len(),
                    links_to,
                    linked_from,
                    neighbours,
                    at: None,
                }
            })
            .collect();

        // Each pair once: which ways it goes.
        let mut pairs: BTreeMap<(usize, usize), (bool, bool)> = BTreeMap::new();
        for &(s, t) in &ways {
            let (a, b) = (place[s], place[t]);
            let entry = pairs.entry((a.min(b), a.max(b))).or_default();
            if a < b {
                entry.0 = true;
            } else {
                entry.1 = true;
            }
        }
        let links: Vec<ViewLink> = pairs
            .into_iter()
            .map(|((low, high), (up, down))| match (up, down) {
                (true, true) => ViewLink {
                    from: low,
                    to: high,
                    both: true,
                },
                (true, false) => ViewLink {
                    from: low,
                    to: high,
                    both: false,
                },
                _ => ViewLink {
                    from: high,
                    to: low,
                    both: false,
                },
            })
            .collect();

        // The linked tales come first in the order: they are the ones on the disc.
        let linked = nodes.iter().take_while(|n| n.links > 0).count();
        let edges: Vec<(usize, usize)> = links.iter().map(|l| (l.from, l.to)).collect();
        for (node, at) in nodes.iter_mut().zip(lay_out(linked, &edges)) {
            node.at = Some(at);
        }
        Self { nodes, links }
    }

    /// The link's ends, as numbers: `x1`, `y1` (where it starts) and `x2`, `y2`.
    fn ends(&self, link: &ViewLink) -> (f64, f64, f64, f64) {
        let at = |i: usize| self.nodes[i].at.unwrap_or(Point { x: 0.0, y: 0.0 });
        let (a, b) = (at(link.from), at(link.to));
        (a.x, a.y, b.x, b.y)
    }

    fn link_value(&self, i: usize, link: &ViewLink) -> Value {
        let (x1, y1, x2, y2) = self.ends(link);
        context! {
            id => link_id(i),
            from => tale_id(link.from),
            to => tale_id(link.to),
            both => link.both,
            x1 => x1, y1 => y1, x2 => x2, y2 => y2,
        }
    }

    fn node_value(&self, i: usize, ctx: &Context) -> Value {
        let node = &self.nodes[i];
        context! {
            id => tale_id(i),
            links => node.links,
            linked => node.links > 0,
            x => maybe(node.at.map(|q| q.x)),
            y => maybe(node.at.map(|q| q.y)),
            angle => maybe(node.at.map(Point::angle)),
            links_to => ids(&node.links_to),
            linked_from => ids(&node.linked_from),
            neighbours => ids(&node.neighbours),
            ..summary(node.tale, ctx)
        }
    }

    /// What the graph page gets as `graph` (see [`graph_page`]).
    fn page_value(&self, ctx: &Context) -> Value {
        let nodes: Vec<Value> = (0..self.nodes.len())
            .map(|i| self.node_value(i, ctx))
            .collect();
        let by_id: BTreeMap<String, Value> = nodes
            .iter()
            .enumerate()
            .map(|(i, v)| (tale_id(i), v.clone()))
            .collect();
        let (linked, tray): (Vec<Value>, Vec<Value>) = nodes
            .iter()
            .cloned()
            .partition(|v| v.get_attr("linked").is_ok_and(|l| l.is_true()));
        let links: Vec<Value> = self
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| self.link_value(i, l))
            .collect();
        context! {
            href => GRAPH_HREF,
            json => GRAPH_JSON_HREF,
            pick => maybe(nodes.first().cloned()),
            count => context! {
                tales => nodes.len(),
                links => links.len(),
                linked => linked.len(),
                unlinked => tray.len(),
            },
            nodes => nodes,
            by_id => by_id,
            linked => linked,
            tray => tray,
            links => links,
        }
    }

    /// What a theme's generated files get: ids the engine made, numbers and yes-or-no, and no
    /// text anyone wrote. `graph.nodes`: each tale on the disc, with `id`, `x`, `y`, `angle`,
    /// `links`. `graph.links`: `id`, `from`, `to` (tale ids), `both`, and the ends' `x1`, `y1`,
    /// `x2`, `y2`.
    pub(super) fn generated_value(&self) -> Value {
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                n.at.map(|q| {
                    context! { id => tale_id(i), x => q.x, y => q.y, angle => q.angle(), links => n.links }
                })
            })
            .collect();
        let links: Vec<Value> = self
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| self.link_value(i, l))
            .collect();
        context! { graph => context! { nodes => nodes, links => links } }
    }

    /// `/graph.json`: `pick` (the tale picked first), `nodes` and `links`.
    pub(super) fn json(&self, ctx: &Context) -> String {
        let nodes: Vec<Json> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let p = n.tale;
                let minutes = p.tale.body.as_ref().map_or(0, |b| b.reading_time.minutes);
                Json::object([
                    ("id", Json::from(tale_id(i))),
                    ("slug", Json::from(p.tale.slug.as_str())),
                    ("title", Json::from(p.fm.title.as_str())),
                    ("href", Json::from(super::tale_href(&p.tale.slug))),
                    ("date", Json::from(p.fm.date.to_string())),
                    ("author", author_json(p, ctx)),
                    ("minutes", Json::from(minutes)),
                    ("description", Json::maybe_text(p.fm.description.as_deref())),
                    ("links", Json::from(n.links)),
                    ("neighbours", Json::from(ids(&n.neighbours))),
                    ("links_to", Json::from(ids(&n.links_to))),
                    ("linked_from", Json::from(ids(&n.linked_from))),
                ])
            })
            .collect();
        let links: Vec<Json> = self
            .links
            .iter()
            .map(|l| {
                Json::object([
                    ("from", Json::from(tale_id(l.from))),
                    ("to", Json::from(tale_id(l.to))),
                    ("both", Json::from(l.both)),
                ])
            })
            .collect();
        let pick = if self.nodes.is_empty() {
            Json::Null
        } else {
            Json::from(tale_id(0))
        };
        let mut text = Json::object([
            ("pick", pick),
            ("nodes", Json::List(nodes)),
            ("links", Json::List(links)),
        ])
        .to_string();
        text.push('\n');
        text
    }
}

/// The author as a page shows them: `name`, and `kind` when it is known.
fn author_json(p: &Published, ctx: &Context) -> Json {
    let fm = p.fm;
    if let Some(author) = fm.author.as_deref().and_then(|name| ctx.authors.find(name)) {
        return Json::object([
            ("name", Json::from(author.name.as_str())),
            ("kind", Json::from(author.kind.as_str())),
        ]);
    }
    match (&fm.agent, &fm.author) {
        (Some(agent), _) => Json::object([
            ("name", Json::from(agent.as_str())),
            ("kind", Json::from("agent")),
        ]),
        (None, Some(author)) => Json::object([("name", Json::from(author.as_str()))]),
        (None, None) => Json::Null,
    }
}

/// `/graph/`. The page gets `graph`:
///
/// - `nodes`: every tale, most linked first, as a list shows it, plus `id`, `links` (its number
///   of links), `linked`, `x` and `y` (its place on the disc, the middle 0 and the edge 1; only
///   for a linked tale), `angle` (whole degrees round the middle), and `links_to`, `linked_from`
///   and `neighbours` (tale ids, in id order);
/// - `by_id` (each node by its id), `linked` (the nodes with a link) and `tray` (those without);
/// - `links`: each pair once: `id`, `from`, `to`, `both`, `x1`, `y1`, `x2`, `y2`;
/// - `pick`: the node picked when the page opens, the most linked;
/// - `count`: `tales`, `links`, `linked`, `unlinked`; `href`, `json` (addresses).
pub(super) fn graph_page(view: &GraphView, ctx: &Context, theme: &Theme) -> Result<String, Error> {
    let page = context! {
        site => site_value(ctx.site, GRAPH_HREF),
        readout => ctx.readout.clone(),
        page => context! { path => GRAPH_HREF, canonical => format!("{}{}", ctx.site.url, GRAPH_HREF) },
        graph => view.page_value(ctx),
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
    };
    Ok(theme.env.get_template("graph.html")?.render(page)?)
}
