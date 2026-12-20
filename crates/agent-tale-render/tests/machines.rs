//! What machines read (rust-03j): the feed, the sitemap, `llms.txt`, `robots.txt`, and the head
//! values every page gets, with the tiny test theme. The XML is parsed back by a small checker
//! below (no XML crate): it fails on anything not well-formed.

use std::collections::BTreeMap;
use std::path::Path;

use agent_tale_core::{Authors, Graph, SeriesFiles, Tale, parse_tale};
use agent_tale_render::{Journal, Link, Site, Theme, build_pages};

fn theme() -> Theme {
    Theme::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn site(url: &str) -> Site {
    Site {
        title: "Test <Journal> & \"Co\"".into(),
        url: url.into(),
        description: "Notes ]]> & <things>\nin two lines — ภาษาไทย".into(),
        language: "en".into(),
        menu: vec![Link::new("Tales", "/tales/")],
        footer_groups: Vec::new(),
        licence: "All rights reserved".into(),
        build: None,
        share_image: None,
        share_image_alt: None,
        spotlight: None,
        greeting: None,
        about: None,
        elsewhere: Vec::new(),
        calendar: agent_tale_core::Calendar::Gregorian,
    }
}

fn tale(slug: &str, frontmatter: &str, body: &str) -> Tale {
    parse_tale(
        &format!("{slug}.md"),
        &format!("---\n{frontmatter}\n---\n{body}"),
    )
}

const HOSTILE: &str = "A <b>bold</b> & \"quoted\" 'tale' ]]> end\nsecond line] (x) ไทย";

/// A hostile tale, a plain one linking to it, an updated one, and a draft.
fn tales() -> Vec<Tale> {
    vec![
        tale(
            "hostile",
            &format!(
                "title: {HOSTILE:?}\ndate: 2026-04-09T10:00:00Z\ndescription: {HOSTILE:?}\ntags: [\"x<y&z\", \"ไทย\"]\nauthor: \"Ann <&> \\\"Bee\\\"\""
            ),
            "Body with ]]> and <script>alert(1)</script>, a [link](/tales/plain/), [[plain]], ![pic](/post-images/a.png) and [part](#here).",
        ),
        tale("plain", "title: Plain\ndate: 2026-04-01", "[[hostile]]"),
        tale(
            "updated",
            "title: Updated\ndate: 2026-03-01\nupdated: 2026-04-05T08:00:00Z\ncanonical: https://elsewhere.example/updated",
            "Words.",
        ),
        tale(
            "draft",
            "title: Draft\ndate: 2026-04-10\ndraft: true",
            "[[plain]]",
        ),
    ]
}

fn build_with(
    tales: &[Tale],
    site: &Site,
    public: &[String],
) -> (BTreeMap<String, String>, Vec<String>) {
    let graph = Graph::from_tales(tales, "posts");
    let journal = Journal {
        tales,
        graph: &graph,
        authors: &Authors::default(),
        series: &SeriesFiles::default(),
        public,
        drafts: false,
    };
    let built = build_pages(journal, site, &theme()).unwrap_or_else(|e| panic!("{e}"));
    let files = built
        .files
        .into_iter()
        .map(|f| (f.path, String::from_utf8_lossy(&f.bytes).into_owned()))
        .collect();
    (files, built.warnings)
}

fn build(url: &str) -> BTreeMap<String, String> {
    build_with(&tales(), &site(url), &[]).0
}

const URL: &str = "https://journal.example";

// ─── A small XML checker ───

#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<El>,
    text: String,
}

impl El {
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.kids.iter().filter(move |k| k.name == name)
    }
    fn one(&self, name: &str) -> &El {
        self.kids
            .iter()
            .find(|k| k.name == name)
            .unwrap_or_else(|| panic!("no <{name}> in <{}>", self.name))
    }
    fn attr(&self, name: &str) -> &str {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map_or("", |(_, v)| v.as_str())
    }
}

/// Parse a whole document: the XML declaration, then one element. Panics on anything that is
/// not well-formed: an unknown entity, a raw `<` or `&`, an unquoted or repeated attribute,
/// mismatched tags, a character XML does not allow.
fn parse(xml: &str) -> El {
    for c in xml.chars() {
        let fine = matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..);
        assert!(fine, "a character XML does not allow: {:?}", c);
    }
    let rest = xml
        .strip_prefix("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
        .expect("the declaration");
    let mut p = Parser {
        s: rest.as_bytes(),
        i: 0,
        src: rest,
    };
    p.space();
    let root = p.element();
    p.space();
    assert_eq!(p.i, p.s.len(), "something after the root element");
    root
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    src: &'a str,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn name(&mut self) -> String {
        let start = self.i;
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_alphanumeric() || b":_-.".contains(&self.s[self.i]))
        {
            self.i += 1;
        }
        assert!(self.i > start, "a name expected at {}", self.i);
        self.src[start..self.i].to_owned()
    }
    fn expect(&mut self, b: u8) {
        assert_eq!(
            self.s.get(self.i),
            Some(&b),
            "{:?} expected at {}",
            b as char,
            self.i
        );
        self.i += 1;
    }
    fn element(&mut self) -> El {
        self.expect(b'<');
        let mut el = El {
            name: self.name(),
            ..El::default()
        };
        loop {
            self.space();
            match self.s.get(self.i) {
                Some(b'/') => {
                    self.i += 1;
                    self.expect(b'>');
                    return el;
                }
                Some(b'>') => {
                    self.i += 1;
                    break;
                }
                _ => {
                    let key = self.name();
                    assert!(!el.attrs.iter().any(|(k, _)| *k == key), "{key} twice");
                    self.expect(b'=');
                    self.expect(b'"');
                    let value = self.chars(b'"');
                    self.expect(b'"');
                    el.attrs.push((key, value));
                }
            }
        }
        loop {
            if self.src[self.i..].starts_with("</") {
                self.i += 2;
                let end = self.name();
                assert_eq!(end, el.name, "mismatched end tag");
                self.space();
                self.expect(b'>');
                return el;
            }
            if self.s.get(self.i) == Some(&b'<') {
                el.kids.push(self.element());
            } else {
                let text = self.chars(b'<');
                el.text.push_str(&text);
            }
        }
    }
    /// Characters up to `end`, entities decoded.
    fn chars(&mut self, end: u8) -> String {
        let mut out = String::new();
        while self.i < self.s.len() && self.s[self.i] != end {
            let rest = &self.src[self.i..];
            assert!(!rest.starts_with('<'), "a raw < at {}", self.i);
            if rest.starts_with('&') {
                let semi = rest
                    .find(';')
                    .unwrap_or_else(|| panic!("an unended entity at {}", self.i));
                let entity = &rest[1..semi];
                let c = match entity {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    e if e.starts_with("#x") => {
                        char::from_u32(u32::from_str_radix(&e[2..], 16).unwrap_or(0))
                            .unwrap_or('\0')
                    }
                    e if e.starts_with('#') => {
                        char::from_u32(e[1..].parse().unwrap_or(0)).unwrap_or('\0')
                    }
                    e => panic!("an unknown entity &{e};"),
                };
                out.push(c);
                self.i += semi + 1;
            } else {
                let c = rest.chars().next().unwrap_or_default();
                out.push(c);
                self.i += c.len_utf8();
            }
        }
        out
    }
}

#[test]
fn the_checker_refuses_what_is_not_well_formed() {
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
    for bad in [
        "<a>x < y</a>",
        "<a>&nope;</a>",
        "<a b=c></a>",
        "<a><b></a></b>",
        "<a>&amp</a>",
        "<a>]]>\u{1}</a>",
    ] {
        let doc = format!("{head}{bad}");
        assert!(std::panic::catch_unwind(|| parse(&doc)).is_err(), "{bad}");
    }
    assert_eq!(
        parse(&format!("{head}<a b=\"&quot;&#10;\">x &amp; y</a>")).text,
        "x & y"
    );
}

// ─── The feed ───

#[test]
fn the_feed_carries_hostile_text_intact_and_well_formed() {
    let files = build(URL);
    let rss = parse(&files["rss.xml"]);
    assert_eq!(rss.name, "rss");
    assert_eq!(rss.attr("version"), "2.0");
    let channel = rss.one("channel");
    assert_eq!(channel.one("title").text, site(URL).title);
    assert_eq!(channel.one("description").text, site(URL).description);
    assert_eq!(channel.one("link").text, "https://journal.example/");
    assert_eq!(
        channel.one("atom:link").attr("href"),
        "https://journal.example/rss.xml"
    );
    let items: Vec<&El> = channel.all("item").collect();
    // Three published tales (the draft is left out), newest first.
    let titles: Vec<&str> = items.iter().map(|i| i.one("title").text.as_str()).collect();
    assert_eq!(titles, [HOSTILE, "Plain", "Updated"]);
    let hostile = items[0];
    assert_eq!(hostile.one("description").text, HOSTILE);
    assert_eq!(hostile.one("dc:creator").text, "Ann <&> \"Bee\"");
    let tags: Vec<&str> = hostile.all("category").map(|c| c.text.as_str()).collect();
    assert_eq!(tags, ["x<y&z", "ไทย"]);
    assert_eq!(hostile.one("guid").attr("isPermaLink"), "true");
    assert_eq!(
        hostile.one("guid").text,
        "https://journal.example/tales/hostile/"
    );
    // The whole tale, its addresses absolute, its raw HTML shown as text, `]]>` intact.
    let body = &hostile.one("content:encoded").text;
    assert!(body.contains("]]&gt;") || body.contains("]]>"), "{body}");
    assert!(
        !body.contains("<script") && !body.contains("<style"),
        "{body}"
    );
    assert!(
        body.contains("href=\"https://journal.example/tales/plain/\""),
        "{body}"
    );
    assert!(
        body.contains("src=\"https://journal.example/post-images/a.png\""),
        "{body}"
    );
    assert!(
        body.contains("href=\"https://journal.example/tales/hostile/#here\""),
        "{body}"
    );
    assert!(
        !body.contains("=\"/"),
        "a site-relative address is left: {body}"
    );
}

#[test]
fn the_feed_s_dates_are_rfc_822_and_its_build_date_is_the_newest_tale_s() {
    let files = build(URL);
    let channel = parse(&files["rss.xml"]).kids.remove(0);
    assert_eq!(
        channel.one("lastBuildDate").text,
        "Thu, 09 Apr 2026 10:00:00 GMT"
    );
    let dates: Vec<String> = channel
        .all("item")
        .map(|i| i.one("pubDate").text.clone())
        .collect();
    assert_eq!(
        dates,
        [
            "Thu, 09 Apr 2026 10:00:00 GMT",
            "Wed, 01 Apr 2026 00:00:00 GMT",
            "Sun, 01 Mar 2026 00:00:00 GMT"
        ]
    );
}

#[test]
fn the_feed_holds_the_fifty_newest() {
    let many: Vec<Tale> = (0..55)
        .map(|i| {
            tale(
                &format!("t{i:02}"),
                &format!(
                    "title: T{i:02}\ndate: 2026-0{}-{:02}",
                    1 + i / 28,
                    1 + i % 28
                ),
                "Words.",
            )
        })
        .collect();
    let (files, _) = build_with(&many, &site(URL), &[]);
    let channel = parse(&files["rss.xml"]).kids.remove(0);
    let titles: Vec<String> = channel
        .all("item")
        .map(|i| i.one("title").text.clone())
        .collect();
    assert_eq!(titles.len(), 50);
    assert_eq!(titles[0], "T54");
    assert_eq!(titles[49], "T05");
}

// ─── The sitemap ───

#[test]
fn the_sitemap_has_every_page_once_but_the_not_found_page() {
    let files = build(URL);
    let urlset = parse(&files["sitemap.xml"]);
    assert_eq!(
        urlset.attr("xmlns"),
        "http://www.sitemaps.org/schemas/sitemap/0.9"
    );
    let urls: Vec<&El> = urlset.all("url").collect();
    let pages = files.keys().filter(|p| p.ends_with(".html")).count();
    assert_eq!(urls.len(), pages - 1);
    let locs: Vec<&str> = urls.iter().map(|u| u.one("loc").text.as_str()).collect();
    let mut sorted = locs.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(locs, sorted, "in a stable order, each once");
    assert!(locs.contains(&"https://journal.example/"));
    assert!(
        !locs
            .iter()
            .any(|l| l.contains("404") || l.contains("draft"))
    );
    let lastmod = |loc: &str| {
        urls.iter()
            .find(|u| u.one("loc").text == loc)
            .and_then(|u| u.all("lastmod").next())
            .map(|l| l.text.clone())
    };
    assert_eq!(
        lastmod("https://journal.example/tales/updated/").as_deref(),
        Some("2026-04-05T08:00:00.000Z")
    );
    assert_eq!(
        lastmod("https://journal.example/tales/plain/").as_deref(),
        Some("2026-04-01T00:00:00.000Z")
    );
    assert_eq!(lastmod("https://journal.example/tales/"), None);
    assert!(
        !files["sitemap.xml"].contains("priority") && !files["sitemap.xml"].contains("changefreq")
    );
}

// ─── llms.txt ───

/// Each "- [text](address)" line: its text, unescaped, and its address. Fails if a line breaks
/// the link.
fn llms_links(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| l.starts_with("- ["))
        .map(|line| {
            let mut label = String::new();
            let mut chars = line[3..].chars();
            loop {
                match chars.next() {
                    Some('\\') => label.push(chars.next().unwrap_or_default()),
                    Some(']') => break,
                    Some(c) => {
                        assert!(c != '[', "an unescaped [ in {line}");
                        label.push(c);
                    }
                    None => panic!("the link never ends: {line}"),
                }
            }
            let rest: String = chars.collect();
            let address = rest
                .strip_prefix('(')
                .and_then(|r| r.split_once(')'))
                .map(|(a, _)| a.to_owned());
            let address = address.unwrap_or_else(|| panic!("no address: {line}"));
            assert!(!address.contains(char::is_whitespace), "{address}");
            (label, address)
        })
        .collect()
}

#[test]
fn llms_txt_has_its_shape_and_a_hostile_title_breaks_nothing() {
    let files = build(URL);
    let llms = &files["llms.txt"];
    let lines: Vec<&str> = llms.lines().collect();
    assert_eq!(lines[0], "# Test \\<Journal\\> & \"Co\"");
    assert_eq!(
        lines[2],
        "> Notes \\]\\]\\> & \\<things\\> in two lines — ภาษาไทย"
    );
    assert!(llms.contains("\n## Tales\n\n"));
    assert!(llms.contains("\n## More\n\n"));
    let links = llms_links(llms);
    // The tales first, newest first, each linking to its markdown copy.
    assert_eq!(links[0].0, HOSTILE.replace('\n', " "));
    assert_eq!(links[0].1, "https://journal.example/tales/hostile.md");
    assert_eq!(links[1].1, "https://journal.example/tales/plain.md");
    assert_eq!(links[2].1, "https://journal.example/tales/updated.md");
    // One line per tale: the hostile title's line break did not start a new line.
    let tale_lines = lines.iter().filter(|l| l.contains(".md)")).count();
    assert_eq!(tale_lines, 3);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("- [Plain](") && l.ends_with("(2026-04-01 · 1 link)"))
    );
    assert!(llms.contains("(2026-04-09 · Ann \\<&\\> \"Bee\" · 1 link)"));
    assert!(links.iter().any(|(label, address)| label == "Feed" && address == "https://journal.example/rss.xml"));
    assert!(!llms.contains("Draft"));
}

// ─── robots.txt ───

#[test]
fn robots_txt_lets_everyone_read_and_names_the_sitemap() {
    let files = build(URL);
    assert_eq!(
        files["robots.txt"],
        "User-agent: *\nAllow: /\n\nSitemap: https://journal.example/sitemap.xml\n"
    );
}

#[test]
fn the_journal_s_own_file_at_an_engine_address_wins() {
    let own = vec![
        "robots.txt".to_owned(),
        "llms.txt".to_owned(),
        "images/a.png".to_owned(),
    ];
    let (files, warnings) = build_with(&tales(), &site(URL), &own);
    let warnings: Vec<&String> = warnings
        .iter()
        .filter(|w| !w.contains("authors folder"))
        .collect();
    assert!(!files.contains_key("robots.txt"));
    assert!(!files.contains_key("llms.txt"));
    assert!(files.contains_key("rss.xml"));
    assert_eq!(
        warnings,
        [
            "llms.txt: the journal has its own file at this address, so the engine's is not written",
            "robots.txt: the journal has its own file at this address, so the engine's is not written",
        ]
    );
}

// ─── No address ───

#[test]
fn with_no_address_what_needs_one_is_left_out_with_one_warning() {
    let (files, warnings) = build_with(&tales(), &site(""), &[]);
    let warnings: Vec<&String> = warnings
        .iter()
        .filter(|w| !w.contains("authors folder"))
        .collect();
    assert!(!files.contains_key("rss.xml"));
    assert!(!files.contains_key("sitemap.xml"));
    assert_eq!(files["robots.txt"], "User-agent: *\nAllow: /\n");
    let links = llms_links(&files["llms.txt"]);
    assert_eq!(links[0].1, "/tales/hostile.md");
    assert!(
        !links
            .iter()
            .any(|(label, _)| label == "Feed" || label == "Sitemap")
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("the site has no address (url)"));
    // No canonical, no feed link, no share tags; the markdown copy is still named.
    let head = files["tales/plain/index.html"]
        .lines()
        .find(|l| l.starts_with("head="))
        .unwrap_or_default()
        .to_owned();
    assert_eq!(head, "head=||/tales/plain.md||||");
}

// ─── The head ───

fn head(files: &BTreeMap<String, String>, path: &str) -> String {
    files[path]
        .lines()
        .find(|l| l.starts_with("head="))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn every_page_gets_its_canonical_feed_and_share_values() {
    let files = build(URL);
    assert_eq!(
        head(&files, "tales/plain/index.html"),
        "head=https://journal.example/tales/plain/|/rss.xml|/tales/plain.md|article|Plain|https://journal.example/tales/plain/|"
    );
    // A tale's own canonical address wins, for the share address too.
    assert_eq!(
        head(&files, "tales/updated/index.html"),
        "head=https://elsewhere.example/updated|/rss.xml|/tales/updated.md|article|Updated|https://elsewhere.example/updated|"
    );
    // The hostile title keeps its line break (the test theme prints it as it is), escaped.
    let hostile = &files["tales/hostile/index.html"];
    assert!(hostile.contains("|article|A &lt;b&gt;bold&lt;/b&gt; &amp; &quot;quoted&quot; &#39;tale&#39; ]]&gt; end\nsecond line] (x) ไทย|https://journal.example/tales/hostile/|Ann &lt;&amp;&gt; &quot;Bee&quot;"), "{hostile}");
    assert_eq!(
        head(&files, "index.html"),
        "head=https://journal.example/|/rss.xml||website|Test &lt;Journal&gt; &amp; &quot;Co&quot;|https://journal.example/|"
    );
    // A topic page is named by its topic.
    assert!(
        head(&files, "topics/ไทย/index.html").contains("|website|ไทย|"),
        "{}",
        head(&files, "topics/ไทย/index.html")
    );
    // The not-found page: the feed link only.
    assert_eq!(head(&files, "404.html"), "head=|/rss.xml|||||");
}

#[test]
fn the_four_files_are_the_same_bytes_on_every_build() {
    let a = build(URL);
    let b = build(URL);
    for path in ["rss.xml", "sitemap.xml", "llms.txt", "robots.txt"] {
        assert_eq!(a[path], b[path], "{path}");
    }
}
