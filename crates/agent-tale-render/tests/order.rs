//! The order check: for every tale, the wikilinks in our HTML, in order, are exactly the ones
//! the core reports for that tale. Each is found in the HTML by its class, and must have the
//! core's display text and the right address (or be marked broken).

use std::path::{Path, PathBuf};

use agent_tale_core::{Graph, WikilinkData, read_tales};
use agent_tale_render::{Options, heading_id, render};

const CORPORA: [&str; 4] = [
    "fixtures/journals/vra-lab/content/posts",
    "fixtures/journals/examples-blog/content/posts",
    "reference/corpora/edge-cases",
    "fixtures/journals/examples-blog/content/memory",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A wikilink as found in the HTML: its address (`None` when marked broken, or when it is only
/// marked because it sits in a link's text) and its text, still escaped.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    class: String,
    href: Option<String>,
    text: String,
}

fn found_in(html: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut rest = html;
    loop {
        let a = rest.find("<a class=\"wikilink\" href=\"");
        let span = rest.find("<span class=\"wikilink");
        let at = match (a, span) {
            (Some(a), Some(s)) => a.min(s),
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => break,
        };
        rest = &rest[at..];
        let (class, href, close) = if rest.starts_with("<a ") {
            let start = "<a class=\"wikilink\" href=\"".len();
            let end = start + rest[start..].find('"').unwrap_or(0);
            ("wikilink", Some(rest[start..end].to_owned()), "</a>")
        } else if rest.starts_with("<span class=\"wikilink wikilink-broken\"") {
            ("wikilink wikilink-broken", None, "</span>")
        } else {
            ("wikilink", None, "</span>")
        };
        let open_end = rest.find('>').unwrap_or(0) + 1;
        let text_end = open_end + rest[open_end..].find(close).unwrap_or(0);
        found.push(Found {
            class: class.to_owned(),
            href,
            text: rest[open_end..text_end].to_owned(),
        });
        rest = &rest[text_end..];
    }
    found
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn expected(link: &WikilinkData, graph: &Graph) -> Found {
    match graph.node(&link.slug) {
        Some(_) => Found {
            class: "wikilink".into(),
            href: Some(escape(&match &link.heading {
                Some(h) => format!("/tales/{}/#{}", link.slug, heading_id(h)),
                None => format!("/tales/{}/", link.slug),
            })),
            text: escape(&link.display_text),
        },
        None => Found {
            class: "wikilink wikilink-broken".into(),
            href: None,
            text: escape(&link.display_text),
        },
    }
}

#[test]
fn the_html_has_the_core_wikilinks_in_order() {
    let (mut tales_checked, mut links_checked) = (0, 0);
    let mut failures = Vec::new();
    for dir in CORPORA {
        let tales = read_tales(&repo_root().join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}"));
        let graph = Graph::from_tales(&tales, "posts");
        let href = |slug: &str| graph.node(slug).map(|_| format!("/tales/{slug}/"));
        for tale in &tales {
            let Some(body) = &tale.body else { continue };
            let html = render(body, &href, &Options::default()).html;
            let found = found_in(&html);
            let wanted: Vec<_> = body.wikilinks.iter().map(|l| expected(l, &graph)).collect();
            if found != wanted {
                failures.push(format!(
                    "{dir}/{}:\n  html: {found:?}\n  core: {wanted:?}",
                    tale.file
                ));
            }
            tales_checked += 1;
            links_checked += wanted.len();
        }
    }
    println!("order check: {tales_checked} tales, {links_checked} wikilinks");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(tales_checked >= 71);
}
