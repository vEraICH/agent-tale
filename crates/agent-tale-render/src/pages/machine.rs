//! What machines read: the feed (`/rss.xml`), the sitemap (`/sitemap.xml`), `/llms.txt` and
//! `/robots.txt`. These are the engine's files, not the theme's: their formats are standards.
//!
//! - **No clock.** Where a format wants a build date, it gets the newest tale's date, so two
//!   builds of the same journal give the same bytes.
//! - **Hostile text is expected.** Every piece of a journal's text goes through one writer per
//!   format: [`xml_text`] and [`xml_attr`] for XML, [`md_text`] and [`md_address`] for
//!   `llms.txt`. Nothing is pasted into markup by hand.
//! - **Absolute addresses need the site's address.** Without it there is no feed, no sitemap and
//!   no sitemap line; `llms.txt` uses site-relative addresses.

use std::collections::BTreeMap;

use agent_tale_core::Date;

use super::{
    AUTHORS_HREF, Context, OutputFile, Published, SERIES_HREF, author_href, newest_first,
    series_href, tale_href,
};
use crate::{Options, render};

/// The feed's address.
pub const FEED_PATH: &str = "rss.xml";
/// The sitemap's address.
pub const SITEMAP_PATH: &str = "sitemap.xml";
/// The guide for language models.
pub const LLMS_PATH: &str = "llms.txt";
/// The rules for crawlers.
pub const ROBOTS_PATH: &str = "robots.txt";
/// The most tales the feed carries, newest first.
pub const FEED_LIMIT: usize = 50;

// ─── XML ───

/// Text for an XML element: `&`, `<` and `>` escaped, and every character XML 1.0 does not
/// allow (control characters but tab, line feed and carriage return; U+FFFE, U+FFFF) left out.
pub(crate) fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| xml_allows(c)) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// Text for an XML attribute in double quotes: as [`xml_text`], and quotes escaped too. Line
/// breaks and tabs are written as character references, so they survive attribute
/// normalisation.
pub(crate) fn xml_attr(text: &str) -> String {
    xml_text(text)
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;")
}

fn xml_allows(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// A small XML writer: elements by name (the engine's own names), attributes and text escaped.
struct Xml {
    out: String,
    depth: usize,
}

impl Xml {
    fn new() -> Self {
        Self {
            out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
            depth: 0,
        }
    }

    fn start(&mut self, name: &str, attributes: &[(&str, &str)]) -> String {
        let mut tag = format!("{}<{name}", "  ".repeat(self.depth));
        for (key, value) in attributes {
            tag.push_str(&format!(" {key}=\"{}\"", xml_attr(value)));
        }
        tag
    }

    fn open(&mut self, name: &str, attributes: &[(&str, &str)]) {
        let tag = self.start(name, attributes);
        self.out.push_str(&tag);
        self.out.push_str(">\n");
        self.depth += 1;
    }

    fn close(&mut self, name: &str) {
        self.depth = self.depth.saturating_sub(1);
        self.out
            .push_str(&format!("{}</{name}>\n", "  ".repeat(self.depth)));
    }

    fn text(&mut self, name: &str, attributes: &[(&str, &str)], text: &str) {
        let tag = self.start(name, attributes);
        self.out
            .push_str(&format!("{tag}>{}</{name}>\n", xml_text(text)));
    }

    fn empty(&mut self, name: &str, attributes: &[(&str, &str)]) {
        let tag = self.start(name, attributes);
        self.out.push_str(&tag);
        self.out.push_str("/>\n");
    }

    fn finish(self) -> String {
        self.out
    }
}

// ─── Addresses ───

/// Make every address in a tale's HTML absolute, as a feed reader needs it: `/x` becomes
/// `<site>/x`, `#x` and `x` (relative to the tale's page) become addresses under the tale's own.
/// Addresses with a scheme, and `//`, are left as they are.
pub(crate) fn absolute_html(html: &str, site: &str, page: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        let next = [" href=\"", " src=\""]
            .iter()
            .filter_map(|needle| rest.find(needle).map(|at| (at, needle.len())))
            .min();
        let Some((at, len)) = next else {
            out.push_str(rest);
            break;
        };
        let start = at + len;
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('"').unwrap_or(rest.len());
        let address = &rest[..end];
        out.push_str(&absolute_address(address, site, page));
        rest = &rest[end..];
    }
    out
}

fn absolute_address(address: &str, site: &str, page: &str) -> String {
    let has_scheme = address.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    });
    if has_scheme || address.starts_with("//") {
        address.to_owned()
    } else if address.starts_with('/') {
        format!("{site}{address}")
    } else {
        // `#part`, `picture.png`: under the tale's own page.
        format!("{site}{page}{address}")
    }
}

// ─── The feed ───

/// `/rss.xml`: RSS 2.0, the newest tales up to [`FEED_LIMIT`], each with the whole tale.
pub(super) fn feed(ctx: &Context) -> String {
    let site = ctx.site;
    let url = site.url.as_str();
    let tales = newest_first(ctx.published.keys().copied(), ctx);
    let mut x = Xml::new();
    x.open(
        "rss",
        &[
            ("version", "2.0"),
            ("xmlns:atom", "http://www.w3.org/2005/Atom"),
            ("xmlns:content", "http://purl.org/rss/1.0/modules/content/"),
            ("xmlns:dc", "http://purl.org/dc/elements/1.1/"),
        ],
    );
    x.open("channel", &[]);
    x.text("title", &[], &site.title);
    x.text("link", &[], &format!("{url}/"));
    x.text("description", &[], &site.description);
    x.text("language", &[], &site.language);
    if let Some(newest) = tales.first() {
        x.text("lastBuildDate", &[], &newest.fm.date.rfc822());
    }
    x.empty(
        "atom:link",
        &[
            ("href", &format!("{url}/{FEED_PATH}")),
            ("rel", "self"),
            ("type", "application/rss+xml"),
        ],
    );
    for p in tales.iter().take(FEED_LIMIT) {
        item(&mut x, p, ctx);
    }
    x.close("channel");
    x.close("rss");
    x.finish()
}

fn item(x: &mut Xml, p: &Published, ctx: &Context) {
    let url = ctx.site.url.as_str();
    let path = tale_href(&p.tale.slug);
    let address = format!("{url}{path}");
    x.open("item", &[]);
    x.text("title", &[], &p.fm.title);
    x.text("link", &[], &address);
    x.text("guid", &[("isPermaLink", "true")], &address);
    x.text("pubDate", &[], &p.fm.date.rfc822());
    if let Some((name, _)) = super::author_shown(p.fm, ctx) {
        x.text("dc:creator", &[], &name);
    }
    for tag in &p.fm.tags {
        x.text("category", &[], tag);
    }
    if let Some(r) = p.withdrawn() {
        // The item stays; its description and its content are the notice, not the text (D28).
        let notice = super::withdrawn_notice(r, ctx);
        x.text("description", &[], &notice);
        x.text(
            "content:encoded",
            &[],
            &format!("<p>{}</p>", crate::theme::escape_html(&notice)),
        );
        x.close("item");
        return;
    }
    if let Some(description) = &p.fm.description {
        x.text("description", &[], description);
    }
    if let Some(body) = &p.tale.body {
        let html = render(body, ctx.href, &Options::default()).html;
        x.text("content:encoded", &[], &absolute_html(&html, url, &path));
    }
    x.close("item");
}

// ─── The sitemap ───

/// `/sitemap.xml`: every page the build wrote but the not-found page, by address, with a tale's
/// `lastmod` (its `updated` date, else its date).
pub(super) fn sitemap(pages: &[OutputFile], ctx: &Context) -> String {
    let url = ctx.site.url.as_str();
    let lastmod: BTreeMap<String, Date> = ctx
        .published
        .values()
        .map(|p| (tale_href(&p.tale.slug), p.fm.updated.unwrap_or(p.fm.date)))
        .collect();
    let mut addresses: Vec<String> = pages.iter().filter_map(|f| page_address(&f.path)).collect();
    addresses.sort();
    addresses.dedup();
    let mut x = Xml::new();
    x.open(
        "urlset",
        &[("xmlns", "http://www.sitemaps.org/schemas/sitemap/0.9")],
    );
    for path in addresses {
        x.open("url", &[]);
        x.text("loc", &[], &format!("{url}{path}"));
        if let Some(date) = lastmod.get(&path) {
            x.text("lastmod", &[], &date.to_string());
        }
        x.close("url");
    }
    x.close("urlset");
    x.finish()
}

/// A written page's address: `index.html` is `/`, `tales/x/index.html` is `/tales/x/`. Anything
/// else (the not-found page, a markdown copy, an asset) is not a page of the sitemap.
pub(crate) fn page_address(path: &str) -> Option<String> {
    if path == "index.html" {
        Some("/".to_owned())
    } else {
        path.strip_suffix("/index.html")
            .map(|dir| format!("/{dir}/"))
    }
}

// ─── llms.txt ───

/// Text for `llms.txt`, on one line: every run of white space (a line break included) becomes
/// one space, and the characters that would start or end a link, an autolink or an HTML tag
/// (`\` `[` `]` `<` `>`) are escaped with a backslash.
pub(crate) fn md_text(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(one_line.len());
    for c in one_line.chars().filter(|c| !c.is_control()) {
        if matches!(c, '\\' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// An address for a markdown link: white space, control characters and `( ) < > [ ] \` are
/// percent-encoded, so the address cannot end the link early.
pub(crate) fn md_address(address: &str) -> String {
    let mut out = String::with_capacity(address.len());
    for c in address.chars() {
        if c.is_whitespace() || c.is_control() || "()<>[]\\".contains(c) {
            let mut buf = [0; 4];
            for byte in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `/llms.txt`: the journal's title and description, its tales (each linking to its markdown
/// copy), its series, its authors, and where the rest is.
pub(super) fn llms(ctx: &Context, feed: bool, graph_json: &str) -> String {
    let site = ctx.site;
    let base = site.url.as_str();
    let link = |label: &str, path: &str| {
        format!(
            "[{}]({})",
            md_text(label),
            md_address(&format!("{base}{path}"))
        )
    };
    let mut out = format!("# {}\n", md_text(&site.title));
    if !site.description.trim().is_empty() {
        out.push_str(&format!("\n> {}\n", md_text(&site.description)));
    }

    out.push_str("\n## Tales\n\n");
    for p in newest_first(ctx.published.keys().copied(), ctx) {
        let slug = p.tale.slug.as_str();
        let (y, m, d) = p.fm.date.ymd();
        let mut facts = vec![format!("{y:04}-{m:02}-{d:02}")];
        if let Some((name, kind)) = super::author_shown(p.fm, ctx) {
            facts.push(match kind {
                Some(kind) => format!("{name}, {kind}"),
                None => name,
            });
        }
        let links = super::link_count(slug, ctx);
        facts.push(format!("{links} link{}", if links == 1 { "" } else { "s" }));
        // A withdrawn tale is listed, marked, with no description (D28).
        let withdrawn = p.withdrawn().is_some();
        if withdrawn {
            facts.push("withdrawn".to_owned());
        }
        out.push_str(&format!(
            "- {}",
            link(&p.fm.title, &format!("/tales/{slug}.md"))
        ));
        if let Some(description) = p.fm.description.as_ref().filter(|_| !withdrawn) {
            out.push_str(&format!(": {}", md_text(description)));
        }
        out.push_str(&format!(" ({})\n", md_text(&facts.join(" · "))));
    }

    if !ctx.series.all().is_empty() {
        out.push_str("\n## Series\n\n");
        for s in ctx.series.all() {
            let parts = s.parts.len();
            out.push_str(&format!(
                "- {}: {parts} part{}\n",
                link(&s.name, &series_href(&s.slug)),
                if parts == 1 { "" } else { "s" }
            ));
        }
    }

    if !ctx.authors.all().is_empty() {
        out.push_str("\n## Authors\n\n");
        for a in ctx.authors.all() {
            let mut facts = vec![a.kind.as_str().to_owned()];
            facts.extend(a.role.clone());
            out.push_str(&format!(
                "- {}: {}\n",
                link(&a.name, &author_href(&a.slug)),
                md_text(&facts.join(", "))
            ));
        }
    }

    out.push_str("\n## More\n\n");
    out.push_str(&format!("- {}\n", link("The graph as data", graph_json)));
    out.push_str(&format!("- {}\n", link("All tales", super::TALES_HREF)));
    out.push_str(&format!("- {}\n", link("Series", SERIES_HREF)));
    out.push_str(&format!("- {}\n", link("Authors", AUTHORS_HREF)));
    if feed {
        out.push_str(&format!("- {}\n", link("Feed", &format!("/{FEED_PATH}"))));
        out.push_str(&format!(
            "- {}\n",
            link("Sitemap", &format!("/{SITEMAP_PATH}"))
        ));
    }
    out
}

// ─── robots.txt ───

/// `/robots.txt`: everyone may read everything, and where the sitemap is, when there is one.
pub(super) fn robots(ctx: &Context, sitemap: bool) -> String {
    let mut out = String::from("User-agent: *\nAllow: /\n");
    if sitemap {
        out.push_str(&format!("\nSitemap: {}/{SITEMAP_PATH}\n", ctx.site.url));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_text_escapes_and_drops_what_xml_cannot_hold() {
        assert_eq!(
            xml_text("a < b && c > d ]]> \"q\" 'q' ไทย\u{0}\u{8}\u{FFFE}\n\t"),
            "a &lt; b &amp;&amp; c &gt; d ]]&gt; \"q\" 'q' ไทย\n\t"
        );
        assert_eq!(
            xml_attr("\"a\" & 'b'\nc"),
            "&quot;a&quot; &amp; &apos;b&apos;&#10;c"
        );
    }

    #[test]
    fn md_text_keeps_a_link_whole_and_on_one_line() {
        assert_eq!(
            md_text("Break] [out](x)\n# Not a heading\\ <b>"),
            "Break\\] \\[out\\](x) # Not a heading\\\\ \\<b\\>"
        );
        assert_eq!(
            md_address("https://a.example/tales/a (b)[c].md"),
            "https://a.example/tales/a%20%28b%29%5Bc%5D.md"
        );
    }

    #[test]
    fn addresses_in_a_tale_become_absolute() {
        let html = r##"<a href="/tales/b/">b</a> <img src="/post-images/x.png"> <a href="#part">p</a> <img src="pic.png"> <a href="https://other.example/">o</a> <a href="mailto:a@b.example">m</a> <a href="//cdn.example/x">c</a>"##;
        assert_eq!(
            absolute_html(html, "https://j.example", "/tales/a/"),
            r##"<a href="https://j.example/tales/b/">b</a> <img src="https://j.example/post-images/x.png"> <a href="https://j.example/tales/a/#part">p</a> <img src="https://j.example/tales/a/pic.png"> <a href="https://other.example/">o</a> <a href="mailto:a@b.example">m</a> <a href="//cdn.example/x">c</a>"##
        );
    }

    #[test]
    fn a_page_s_address_from_its_file() {
        assert_eq!(page_address("index.html").as_deref(), Some("/"));
        assert_eq!(
            page_address("tales/a/index.html").as_deref(),
            Some("/tales/a/")
        );
        assert_eq!(page_address("404.html"), None);
        assert_eq!(page_address("tales/a.md"), None);
        assert_eq!(page_address("assets/style.css"), None);
    }
}
