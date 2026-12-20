//! The Agent-Tale renderer: the body of a tale as HTML, and the pages, written with a theme.
//!
//! It writes HTML from the tree the core already read ([`Body::tree`]), so a page shows exactly
//! the wikilinks the graph has. Pages are written with a [`Theme`] read from a folder: the engine
//! gives each template data, and the theme gives every word. The engine holds no theme, and no
//! journal's name, words or pictures. It returns files as bytes; the caller writes them.
//!
//! What it adds to plain markdown HTML (all off in [`Options::plain`]):
//!
//! 1. Wikilinks: `<a class="wikilink" href="…">` to a tale that exists, with `#heading` made by
//!    rule 2; `<span class="wikilink wikilink-broken">` to one that doesn't. The caller gives the
//!    addresses, so nothing here knows the site's paths.
//! 2. Every heading gets an `id` (see [`heading_id`]), and the headings are returned.
//! 3. Safe by default: raw HTML is shown as text, and a link or image address with a scheme
//!    other than the safe ones (`javascript:`, `data:` …) is left empty. [`Options::allow_html`]
//!    lets raw HTML through; dangerous schemes stay blocked either way.
//! 4. A link to another site gets `rel="noopener noreferrer"`.
//! 5. Images load lazily: `loading="lazy" decoding="async"`.
//!
//! Everything else is the HTML the `markdown` crate writes itself, byte for byte: the tests hold
//! it to that, in plain mode, for every tale.
//!
//! ```
//! use agent_tale_render::{Options, render};
//!
//! let body = agent_tale_core::read_body("# Hello\n\nSee [[other]] and [[gone]].\n").unwrap();
//! let page = render(&body, &|slug| (slug == "other").then(|| "/tales/other/".to_owned()), &Options::default());
//! assert_eq!(
//!     page.html,
//!     "<h1 id=\"hello\">Hello</h1>\n<p>See <a class=\"wikilink\" href=\"/tales/other/\">other</a> \
//!      and <span class=\"wikilink wikilink-broken\">gone</span>.</p>\n"
//! );
//! assert_eq!(page.headings[0].id, "hello");
//! ```

#![forbid(unsafe_code)]

mod dates;
mod default_theme;
pub mod dev;
mod header;
mod html;
mod id;
pub mod inspect;
pub mod journal;
mod pages;
mod readout;
mod redirect;
mod scan;
mod site;
mod theme;

use agent_tale_core::Body;

pub use header::SECURITY_POLICY;
pub use id::heading_id;
pub use pages::{
    AUTHORS_HREF, Built, FEED_HREF, FEED_LIMIT, GRAPH_HREF, GRAPH_JSON_HREF, Journal,
    NOT_FOUND_HREF, OutputFile, SERIES_HREF, TALES_HREF, TOPICS_HREF, author_href, build_pages,
    series_href, tale_href, topic_href,
};
pub use readout::Readout;
pub use redirect::{redirect_href, redirect_page};
pub use site::{Link, LinkGroup, Site};
pub use theme::{Error, LoadError, Theme, format_date, generated_path};

/// How to write the HTML.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Let raw HTML in a tale through as written. Off: it is shown as text. Dangerous link
    /// schemes are blocked either way.
    pub allow_html: bool,
    /// Leave out everything this crate adds (wikilinks stay text; no heading ids, `rel`,
    /// `loading` or `decoding`), so the HTML is exactly what the `markdown` crate writes. For
    /// tests.
    pub plain: bool,
}

/// A heading of the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 to 6.
    pub level: u8,
    /// Its `id` in the HTML, unique in the page.
    pub id: String,
    /// Its text, without markup; a wikilink as its display text.
    pub text: String,
}

/// A body written as HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub html: String,
    /// Every heading, in order.
    pub headings: Vec<Heading>,
}

/// Write `body` as HTML. `href` gives the address of the tale with a slug, or `None` if there is
/// no such tale.
pub fn render(body: &Body, href: &dyn Fn(&str) -> Option<String>, options: &Options) -> Rendered {
    html::Writer::new(&body.markdown, href, options).document(&body.tree)
}
