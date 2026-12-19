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
use std::sync::Arc;

use agent_tale_core::json::Json;
use agent_tale_core::layout::{Point, lay_out};
use minijinja::Value;
use minijinja::context;

use super::{
    AUTHORS_HREF, Context, Published, TALES_HREF, TOPICS_HREF, author_shown, head, maybe,
    newest_first, site_value, summary, topics_value,
};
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
    pub(super) fn generated_value(&self, part: &Arc<GraphPart>) -> Value {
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
        context! {
            graph => context! { nodes => nodes, links => links },
            graph_part => part.function(false),
        }
    }

    /// The linked tales, most linked first, each as the graph page has it (with `links`, its
    /// number of links). For "Most connected", which leaves withdrawn tales out.
    pub(super) fn connected(&self, ctx: &Context) -> Vec<Value> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].links > 0 && self.nodes[i].tale.withdrawn().is_none())
            .map(|i| self.node_value(i, ctx))
            .collect()
    }

    /// An owned copy of the graph without its withdrawn tales, from which a template can ask for
    /// a part of it. The ids stay the whole graph's.
    pub(super) fn part(&self, ctx: &Context) -> Arc<GraphPart> {
        let kept = |i: usize| self.nodes[i].tale.withdrawn().is_none();
        Arc::new(GraphPart {
            nodes: (0..self.nodes.len())
                .filter(|&i| kept(i))
                .map(|i| PartNode {
                    id: i,
                    value: self.node_value(i, ctx),
                    links: self.nodes[i].links,
                    date: self.nodes[i].tale.fm.date.as_millisecond(),
                })
                .collect(),
            links: self
                .links
                .iter()
                .enumerate()
                .filter(|(_, l)| kept(l.from) && kept(l.to))
                .map(|(i, l)| (i, l.from, l.to, l.both))
                .collect(),
        })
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
                // A withdrawn tale stays a node, marked, with no description or reading time.
                let withdrawn = p.withdrawn().is_some();
                let description = p.fm.description.as_deref().filter(|_| !withdrawn);
                let mut fields = vec![
                    ("id", Json::from(tale_id(i))),
                    ("slug", Json::from(p.tale.slug.as_str())),
                    ("title", Json::from(p.fm.title.as_str())),
                    ("href", Json::from(super::tale_href(&p.tale.slug))),
                    ("date", Json::from(p.fm.date.to_string())),
                    ("author", author_json(p, ctx)),
                    (
                        "minutes",
                        if withdrawn {
                            Json::Null
                        } else {
                            Json::from(minutes)
                        },
                    ),
                    ("description", Json::maybe_text(description)),
                ];
                // Only a withdrawn tale says so: every other node is as it was.
                if withdrawn {
                    fields.push(("withdrawn", Json::from(true)));
                }
                fields.extend([
                    ("links", Json::from(n.links)),
                    ("neighbours", Json::from(ids(&n.neighbours))),
                    ("links_to", Json::from(ids(&n.links_to))),
                    ("linked_from", Json::from(ids(&n.linked_from))),
                ]);
                Json::object(fields)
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
    match author_shown(p.fm, ctx) {
        Some((name, Some(kind))) => {
            Json::object([("name", Json::from(name)), ("kind", Json::from(kind))])
        }
        Some((name, None)) => Json::object([("name", Json::from(name))]),
        None => Json::Null,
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
        page => head(ctx, GRAPH_HREF, None, None),
        graph => view.page_value(ctx),
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
    };
    Ok(theme.env.get_template("graph.html")?.render(page)?)
}

/// The graph, owned, for `graph_part(linked, unlinked)`: a part of it for a page that has room
/// for only so much, such as a hero.
///
/// The part is the most linked tales up to `linked` (ids as on the whole graph), the links among
/// them, laid out by the same layout; and the unlinked tales, newest first, up to `unlinked`.
/// When every linked tale fits, it is the whole linked graph, with the graph page's places. In a
/// page: `pick` (the most linked tale, else the newest), `linked` and `tray` (as the graph
/// page's nodes, with `neighbours`, `links_to` and `linked_from` kept to the tales shown),
/// `by_id`, `links`. In a generated file: `nodes` (`id`, `x`, `y`, `angle`, `links`) and
/// `links`, ids and numbers only.
pub(super) struct GraphPart {
    /// Each tale that is not withdrawn, most linked first, as on the whole graph.
    nodes: Vec<PartNode>,
    /// Each pair once between those tales: its number on the whole graph, from, to (ids), both.
    links: Vec<(usize, usize, usize, bool)>,
}

struct PartNode {
    /// Its id's number on the whole graph.
    id: usize,
    value: Value,
    /// Its links on the whole graph.
    links: usize,
    date: i64,
}

impl GraphPart {
    fn function(self: &Arc<Self>, with_text: bool) -> Value {
        let part = Arc::clone(self);
        Value::from_function(move |linked: usize, unlinked: usize| {
            part.value(linked, unlinked, with_text)
        })
    }

    fn value(&self, linked: usize, unlinked: usize, with_text: bool) -> Value {
        // Linked here means linked to another tale of the part.
        let mut around: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for &(_, a, b, _) in &self.links {
            around.entry(a).or_default().insert(b);
            around.entry(b).or_default().insert(a);
        }
        let has_links = |n: &&PartNode| around.contains_key(&n.id);
        let shown: Vec<&PartNode> = self.nodes.iter().filter(has_links).take(linked).collect();
        // The unlinked tales, newest first (then as on the whole graph).
        let mut tray: Vec<&PartNode> = self.nodes.iter().filter(|n| !has_links(n)).collect();
        tray.sort_by_key(|n| (Reverse(n.date), n.id));
        tray.truncate(unlinked);
        // Places on the disc are by the order shown: `local[id]`.
        let local: BTreeMap<usize, usize> =
            shown.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let links: Vec<&(usize, usize, usize, bool)> = self
            .links
            .iter()
            .filter(|(_, a, b, _)| local.contains_key(a) && local.contains_key(b))
            .collect();
        let edges: Vec<(usize, usize)> = links.iter().map(|l| (local[&l.1], local[&l.2])).collect();
        let at = lay_out(shown.len(), &edges);
        let place = |id: usize| at[local[&id]];
        let link_values: Vec<Value> = links
            .iter()
            .map(|&&(i, from, to, both)| {
                let (a, b) = (place(from), place(to));
                context! {
                    id => link_id(i), from => tale_id(from), to => tale_id(to), both => both,
                    x1 => a.x, y1 => a.y, x2 => b.x, y2 => b.y,
                }
            })
            .collect();
        if !with_text {
            let nodes: Vec<Value> = shown
                .iter()
                .map(|n| {
                    let q = place(n.id);
                    context! { id => tale_id(n.id), x => q.x, y => q.y, angle => q.angle(), links => n.links }
                })
                .collect();
            return context! { nodes => nodes, links => link_values };
        }
        let ways = |id: usize| {
            let (mut to, mut from) = (Vec::new(), Vec::new());
            for &&(_, a, b, both) in &links {
                if a == id || (both && b == id) {
                    to.push(if a == id { b } else { a });
                }
                if b == id || (both && a == id) {
                    from.push(if b == id { a } else { b });
                }
            }
            to.sort_unstable();
            from.sort_unstable();
            let mut around: Vec<usize> = to.iter().chain(&from).copied().collect();
            around.sort_unstable();
            around.dedup();
            (to, from, around)
        };
        let shown_nodes: Vec<Value> = shown
            .iter()
            .map(|n| {
                let (to, from, around) = ways(n.id);
                let q = place(n.id);
                context! {
                    x => q.x, y => q.y, angle => q.angle(),
                    links_to => ids(&to), linked_from => ids(&from), neighbours => ids(&around),
                    ..n.value.clone()
                }
            })
            .collect();
        let tray_nodes: Vec<Value> = tray.iter().map(|n| n.value.clone()).collect();
        let by_id: BTreeMap<String, Value> = shown
            .iter()
            .zip(&shown_nodes)
            .chain(tray.iter().zip(&tray_nodes))
            .map(|(n, v)| (tale_id(n.id), v.clone()))
            .collect();
        let pick = shown_nodes.first().or_else(|| tray_nodes.first()).cloned();
        context! {
            pick => maybe(pick),
            linked => shown_nodes,
            tray => tray_nodes,
            by_id => by_id,
            links => link_values,
        }
    }
}

/// `/`, the home page. It gets `home`: `tales` (every tale, newest first, as a list shows it),
/// `newest` (the first of them), `connected` (the linked tales, most linked first, each with
/// `links`), `graph_part` (see [`GraphPart`]) and `json` (the graph's address); and `topics`
/// (as the list page has them: `row` is two or more tales, most first), `all_tales`, `authors`
/// and `graph` (addresses).
pub(super) fn home_page(
    view: &GraphView,
    part: &Arc<GraphPart>,
    ctx: &Context,
    theme: &Theme,
) -> Result<String, Error> {
    let tales: Vec<Value> = newest_first(ctx.published.keys().copied(), ctx)
        .iter()
        .map(|p| summary(p, ctx))
        .collect();
    let page = context! {
        site => site_value(ctx.site, "/"),
        readout => ctx.readout.clone(),
        page => head(ctx, "/", None, None),
        home => context! {
            newest => maybe(tales.first().cloned()),
            tales => tales,
            connected => view.connected(ctx),
            graph_part => part.function(true),
            json => GRAPH_JSON_HREF,
        },
        topics => context! { href => TOPICS_HREF, ..topics_value(ctx) },
        all_tales => context! { count => ctx.published.len(), href => TALES_HREF },
        authors => context! { href => AUTHORS_HREF },
        graph => context! { href => GRAPH_HREF },
    };
    Ok(theme.env.get_template("home.html")?.render(page)?)
}
