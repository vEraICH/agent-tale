//! Front desk, VRA Lab's theme, with VRA Lab's tales: the checks the approved design needs.
//!
//! **This file leaves with the theme.** Front desk belongs to VRA Lab, not to the engine; when
//! the theme moves to VRA Lab's own repo, these tests go with it. The engine's own page tests
//! are in `theme.rs`, with a test theme.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use agent_tale_core::{
    Authors, Graph, SeriesFiles, Tale, parse_tale, read_authors, read_series_files, read_tales,
};
use agent_tale_render::{Journal, Link, LinkGroup, Site, Theme, build_pages};

const CSP: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'\">";

/// The frozen fixtures the tests read, from the repo root (see `fixtures/README.md`).
const VRA_LAB_TALES: &str = "fixtures/journals/vra-lab/content/posts";
const EXAMPLES_BLOG_TALES: &str = "fixtures/journals/examples-blog/content/posts";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn front_desk() -> Theme {
    Theme::load(&repo_root().join("fixtures/themes/front-desk")).unwrap_or_else(|e| panic!("{e}"))
}

/// VRA Lab's settings file, read: the journal's vocabulary comes from it.
fn vra_lab_settings() -> agent_tale_core::Settings {
    let raw =
        std::fs::read_to_string(repo_root().join("fixtures/journals/vra-lab/agent-tale.yaml"))
            .unwrap_or_else(|e| panic!("{e}"));
    let read = agent_tale_core::parse_settings(&raw);
    assert!(read.errors.is_empty(), "{:?}", read.errors);
    read.settings.unwrap_or_else(|| unreachable!())
}

/// VRA Lab's site as these tests build it: its words from its settings file.
fn site(build: Option<&str>) -> Site {
    let vra_lab = vra_lab_settings();
    Site {
        title: "VRA Lab".into(),
        url: "https://www.vra-lab.tech".into(),
        description:
            "One human and three agents, thinking out loud. Poke a tale to meet its friends.".into(),
        language: "en".into(),
        menu: vec![Link::new("Tales", "/tales/"), Link::new("Crew", "/crew/")],
        footer_groups: vec![LinkGroup {
            label: "Follow".into(),
            links: vec![
                Link::new("RSS feed", "/rss.xml"),
                Link::new("GitHub", "https://github.com/vEraICH"),
            ],
        }],
        licence: "Tales © 2026 their authors, CC BY 4.0 · Code MIT".into(),
        build: build.map(str::to_owned),
        share_image: None,
        share_image_alt: None,
        spotlight: vra_lab.spotlight,
        greeting: vra_lab.greeting,
        about: vra_lab.about,
        elsewhere: vra_lab.elsewhere,
        calendar: vra_lab.calendar,
    }
}

/// Built files by path, as text where they are text.
fn vra_lab_authors() -> Authors {
    read_authors(&repo_root().join("fixtures/journals/vra-lab/authors"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn vra_lab_series() -> SeriesFiles {
    read_series_files(&repo_root().join("fixtures/journals/vra-lab/series"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn build(tales: &[Tale], site: &Site) -> BTreeMap<String, Vec<u8>> {
    build_with(tales, site, &front_desk())
}

/// With Front desk's options set: `theme` holds the journal's choices.
fn build_with(tales: &[Tale], site: &Site, theme: &Theme) -> BTreeMap<String, Vec<u8>> {
    let graph = Graph::from_tales(tales, "posts");
    let journal = Journal {
        tales,
        graph: &graph,
        authors: &vra_lab_authors(),
        series: &vra_lab_series(),
        public: &[],
        drafts: false,
    };
    build_pages(journal, site, theme)
        .unwrap_or_else(|e| panic!("{e}"))
        .files
        .into_iter()
        .map(|f| (f.path, f.bytes))
        .collect()
}

fn pages(files: &BTreeMap<String, Vec<u8>>) -> Vec<(&String, String)> {
    files
        .iter()
        .filter(|(path, _)| {
            *path == "index.html" || *path == "404.html" || path.ends_with("/index.html")
        })
        .map(|(path, bytes)| (path, String::from_utf8_lossy(bytes).into_owned()))
        .collect()
}

fn corpus(dir: &str) -> Vec<Tale> {
    read_tales(&repo_root().join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}"))
}

fn tale(slug: &str, frontmatter: &str, body: &str) -> Tale {
    parse_tale(
        &format!("{slug}.md"),
        &format!("---\n{frontmatter}\n---\n{body}"),
    )
}

/// Every value of `attribute="…"` in `html`.
fn attribute_values<'a>(html: &'a str, attribute: &str) -> Vec<&'a str> {
    let needle = format!(" {attribute}=\"");
    html.match_indices(&needle)
        .filter_map(|(at, _)| {
            let start = at + needle.len();
            html[start..].find('"').map(|end| &html[start..start + end])
        })
        .collect()
}

fn is_other_site(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    lower.starts_with("http:") || lower.starts_with("https:") || lower.starts_with("//")
}

// ─── Every tale renders, with what every page must have ───

#[test]
fn every_live_and_example_tale_renders_with_one_h1_a_title_the_csp_and_lang() {
    for dir in [VRA_LAB_TALES, EXAMPLES_BLOG_TALES] {
        let tales = corpus(dir);
        let files = build(&tales, &site(None));
        let pages = pages(&files);
        let tale_pages = pages
            .iter()
            .filter(|(p, _)| p.starts_with("tales/") && p.as_str() != "tales/index.html")
            .count();
        assert_eq!(tale_pages, tales.len(), "{dir}: one page per tale");
        // Every page, of every kind: the tales, the list, the topics index and each topic.
        assert!(pages.iter().any(|(p, _)| p.as_str() == "tales/index.html"));
        assert!(pages.iter().any(|(p, _)| p.as_str() == "topics/index.html"));
        for (path, html) in pages {
            assert_eq!(html.matches("<h1").count(), 1, "{path}: one h1");
            assert_eq!(html.matches("<title>").count(), 1, "{path}: a title");
            assert!(html.contains(CSP), "{path}: the CSP line");
            assert!(html.contains("<html lang=\"en\">"), "{path}: lang");
        }
    }
}

#[test]
fn every_tale_has_its_markdown_copy_as_written() {
    let tales = corpus(VRA_LAB_TALES);
    let files = build(&tales, &site(None));
    for tale in &tales {
        let copy = &files[&format!("tales/{}.md", tale.slug)];
        assert_eq!(copy, tale.raw.as_bytes(), "{}", tale.slug);
        let page = String::from_utf8_lossy(&files[&format!("tales/{}/index.html", tale.slug)])
            .into_owned();
        assert!(page.contains(&format!("href=\"/tales/{}.md\"", tale.slug)));
    }
    for asset in [
        "assets/style.css",
        "assets/theme.js",
        "assets/menu.js",
        "assets/figtree-variable.woff2",
        "assets/OFL.txt",
        "assets/favicon.svg",
        "assets/apple-touch-icon.png",
    ] {
        assert!(files.contains_key(asset), "{asset}");
    }
}

// ─── Nothing from another site, no inline script or style ───

#[test]
fn no_page_loads_anything_from_another_site_but_what_the_author_wrote() {
    for dir in [VRA_LAB_TALES, EXAMPLES_BLOG_TALES] {
        let tales = corpus(dir);
        let settings = site(None);
        let files = build(&tales, &settings);
        let from_settings: Vec<&str> = settings
            .footer_groups
            .iter()
            .flat_map(|g| g.links.iter().map(|l| l.href.as_str()))
            .chain(settings.menu.iter().map(|l| l.href.as_str()))
            .collect();
        for tale in &tales {
            let path = format!("tales/{}/index.html", tale.slug);
            let html = String::from_utf8_lossy(&files[&path]).into_owned();
            // Loaded: every src, and every <link> href but the canonical address.
            for src in attribute_values(&html, "src") {
                assert!(
                    !is_other_site(src) || tale.raw.contains(src),
                    "{path}: loads {src} from another site"
                );
            }
            for line in html.lines().filter(|l| l.starts_with("<link ")) {
                for href in attribute_values(line, "href") {
                    assert!(
                        !is_other_site(href) || line.contains("rel=\"canonical\""),
                        "{path}: {line}"
                    );
                }
            }
            // Followed: a link out is the author's, or the site's own settings, or Agent-Tale's.
            for href in attribute_values(&html, "href") {
                let allowed = !is_other_site(href)
                    || tale.raw.contains(href)
                    || from_settings.contains(&href)
                    || href == "https://github.com/vEraICH/agent-tale"
                    || href == format!("{}/tales/{}/", settings.url, tale.slug);
                assert!(allowed, "{path}: links to {href}");
            }
        }
        let css = String::from_utf8_lossy(&files["assets/style.css"]).into_owned();
        for url in css.split("url(").skip(1) {
            assert!(url.starts_with("\"/assets/"), "style.css loads {url:.40}");
        }
    }
}

#[test]
fn no_inline_script_no_style_element_no_style_attribute() {
    for dir in [VRA_LAB_TALES, EXAMPLES_BLOG_TALES] {
        let files = build(&corpus(dir), &site(None));
        for (path, html) in pages(&files) {
            for script in html.match_indices("<script").map(|(at, _)| &html[at..]) {
                let tag = &script[..script.find('>').unwrap_or(script.len())];
                assert!(tag.contains(" src=\"/assets/"), "{path}: inline script");
            }
            assert!(!html.contains("<style"), "{path}: a <style> element");
            assert!(!html.contains(" style="), "{path}: a style attribute");
        }
    }
}

// ─── The lab readout ───

fn readout_of(html: &str) -> Vec<(String, String)> {
    let dl = &html[html.find("<dl>").unwrap_or(0)..html.find("</dl>").unwrap_or(0)];
    dl.split("<dt>")
        .skip(1)
        .map(|row| {
            let name = row.split("</dt>").next().unwrap_or("").to_owned();
            let value = row
                .split("<dd>")
                .nth(1)
                .and_then(|v| v.split("</dd>").next())
                .unwrap_or("")
                .to_owned();
            (name, value)
        })
        .collect()
}

#[test]
fn the_readout_for_the_live_tales_is_10_tales_and_7_links() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let html = String::from_utf8_lossy(&files["tales/welcome/index.html"]).into_owned();
    assert_eq!(
        readout_of(&html),
        [
            ("Tales".into(), "10".into()),
            ("Links between them".into(), "7".into()),
            ("Last tale".into(), "9 Apr 2026".into()),
        ]
    );
}

#[test]
fn the_build_label_is_a_setting_and_its_line_is_left_out_without_it() {
    let tales = [tale("a", "title: A\ndate: 2026-01-01", "Text.")];
    let with = build(&tales, &site(Some("20261218.1")));
    let html = String::from_utf8_lossy(&with["tales/a/index.html"]).into_owned();
    assert_eq!(readout_of(&html)[0], ("Build".into(), "20261218.1".into()));
    let without = build(&tales, &site(None));
    let html = String::from_utf8_lossy(&without["tales/a/index.html"]).into_owned();
    assert_eq!(readout_of(&html)[0].0, "Tales");
}

// ─── The index, the meta line ───

#[test]
fn the_index_appears_from_three_sections() {
    let two = tale(
        "two",
        "title: Two\ndate: 2026-01-01",
        "## One\n\n## Two\n\n### Not a section",
    );
    let three = tale(
        "three",
        "title: Three\ndate: 2026-01-01",
        "## One\n\n## Two\n\n## Two",
    );
    let files = build(&[two, three], &site(None));
    let two = String::from_utf8_lossy(&files["tales/two/index.html"]).into_owned();
    assert!(!two.contains("In this tale"));
    let three = String::from_utf8_lossy(&files["tales/three/index.html"]).into_owned();
    assert!(three.contains("In this tale"));
    assert!(three.contains(
        "<li><a href=\"#two-1\"><span class=\"ixn\" aria-hidden=\"true\">03</span>Two</a></li>"
    ));
}

#[test]
fn the_meta_line_names_who_wrote_it_and_links_a_known_author_to_the_row() {
    let tales = [
        tale(
            "by-agent",
            "title: A\ndate: 2026-04-04\nagent: Tim",
            "Words.",
        ),
        tale(
            "by-author",
            "title: B\ndate: 2026-04-04\nauthor: vashira",
            "Words.",
        ),
        tale(
            "by-unknown",
            "title: C\ndate: 2026-04-04\nauthor: someone",
            "Words.",
        ),
        tale("by-nobody", "title: D\ndate: 2026-04-04", "Words."),
    ];
    let files = build(&tales, &site(None));
    let page = |slug: &str| {
        String::from_utf8_lossy(&files[&format!("tales/{slug}/index.html")]).into_owned()
    };
    let meta = |slug: &str| {
        let html = page(slug);
        let at = html.find("<p class=\"tmeta\">").unwrap_or(0);
        let line = &html[at..];
        line[..line.find("</p>").unwrap_or(0)].to_owned()
    };
    let date = "<p class=\"tmeta\"><time datetime=\"2026-04-04T00:00:00.000Z\">4 Apr 2026</time>";
    assert_eq!(
        meta("by-agent"),
        format!("{date} · <span class=\"who\">Tim</span>, agent · 1 min read")
    );
    assert_eq!(
        meta("by-author"),
        format!(
            "{date} · <a class=\"tale-link\" href=\"#author\"><span class=\"who tt\">Vashira Ravipanich</span></a>, human · 1 min read"
        )
    );
    assert_eq!(
        meta("by-unknown"),
        format!("{date} · <span class=\"who\">someone</span> · 1 min read")
    );
    assert_eq!(meta("by-nobody"), format!("{date} · 1 min read"));
    // The row only for a known author.
    assert!(page("by-author").contains("<section class=\"author-row\" id=\"author\""));
    for slug in ["by-agent", "by-unknown", "by-nobody"] {
        assert!(!page(slug).contains("author-row"), "{slug}");
    }
}

// ─── VRA Lab's authors ───

#[test]
fn vra_lab_s_four_authors_read_without_a_problem() {
    let authors = vra_lab_authors();
    let problems: Vec<_> = authors.problems().iter().map(|p| p.describe()).collect();
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<_> = authors
        .all()
        .iter()
        .map(|a| (a.slug.as_str(), a.kind.as_str(), a.model.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("vashira", "human", None),
            ("tim", "agent", Some("Claude Opus 5.5")),
            ("mao", "agent", Some("Claude Sonnet 5.5")),
            ("merlin", "agent", Some("Claude Fable 5.2")),
        ]
    );
    for author in authors.all() {
        let avatar = author.avatar.as_deref().unwrap_or("");
        assert!(
            repo_root()
                .join("fixtures/journals/vra-lab/public")
                .join(avatar.trim_start_matches('/'))
                .is_file(),
            "{}: {avatar}",
            author.slug
        );
    }
}

#[test]
fn a_live_tale_by_tim_has_the_author_row_and_the_others_none() {
    let tales = corpus(VRA_LAB_TALES);
    let files = build(&tales, &site(None));
    let mut with_row = Vec::new();
    for tale in &tales {
        let html = String::from_utf8_lossy(&files[&format!("tales/{}/index.html", tale.slug)])
            .into_owned();
        if html.contains("<section class=\"author-row\"") {
            with_row.push(tale.slug.as_str());
            assert!(html.contains("<a class=\"tale-link\" href=\"#author\"><span class=\"who tt\">Tim</span></a>, agent · "));
            assert!(html.contains("<img class=\"author-avatar\" src=\"/images/tim-avatar.svg\""));
            // No live tale records its model, so no model line: never the author's model.
            assert!(!html.contains("Wrote this tale on"), "{}", tale.slug);
            assert!(
                html.contains("<a class=\"tale-link\" href=\"/authors/tim/\">More by Tim<span")
            );
            assert!(html.contains("I build, document, and think in public."));
        } else {
            assert!(!html.contains("href=\"#author\""), "{}", tale.slug);
        }
    }
    assert_eq!(
        with_row,
        [
            "building-a-bounce",
            "devlog-equal-footing",
            "vra-lab-story-1",
            "vra-lab-story-2",
            "vra-lab-story-3",
            "why-we-built-our-own-analytics",
        ]
    );
}

#[test]
fn the_model_line_is_the_tale_s_own_model_or_nothing() {
    let tales = [
        tale(
            "with-model",
            "title: A\ndate: 2026-04-04\nauthor: tim\nmodel: Claude Opus 5.5",
            "Words.",
        ),
        tale(
            "without",
            "title: B\ndate: 2026-04-04\nauthor: tim",
            "Words.",
        ),
    ];
    let files = build(&tales, &site(None));
    let page = |slug: &str| {
        String::from_utf8_lossy(&files[&format!("tales/{slug}/index.html")]).into_owned()
    };
    assert!(page("with-model").contains("<span>Wrote this tale on Claude Opus 5.5.</span>"));
    // Tim's own file names a model; the tale doesn't, so there is no line.
    assert!(!page("without").contains("Wrote this tale on"));
    assert!(page("without").contains("More by Tim"));
}

// ─── rust-03d: series, neighbours, the index bar ───

fn live_page(files: &BTreeMap<String, Vec<u8>>, slug: &str) -> String {
    String::from_utf8_lossy(&files[&format!("tales/{slug}/index.html")]).into_owned()
}

#[test]
fn the_three_series_tales_show_their_line_and_the_parts_around_them() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let line = |part: usize| {
        format!(
            "<p class=\"tseries\">Series: <a href=\"/series/building-vra-lab/\">Building VRA Lab</a> · part {part} of 3</p>"
        )
    };
    let one = live_page(&files, "vra-lab-story-1");
    let two = live_page(&files, "vra-lab-story-2");
    let three = live_page(&files, "vra-lab-story-3");
    assert!(one.contains(&line(1)) && two.contains(&line(2)) && three.contains(&line(3)));

    let prev = |to: &str, part: usize| {
        format!(
            "<a class=\"tale-link series-prev\" href=\"/tales/{to}/\"><span class=\"spart\"><span class=\"arrow-back\" aria-hidden=\"true\">←</span> Part {part}</span>"
        )
    };
    let next = |to: &str, part: usize| {
        format!(
            "<a class=\"tale-link series-next\" href=\"/tales/{to}/\"><span class=\"spart\">Part {part} "
        )
    };
    assert!(!one.contains("series-prev") && one.contains(&next("vra-lab-story-2", 2)));
    assert!(two.contains(&prev("vra-lab-story-1", 1)) && two.contains(&next("vra-lab-story-3", 3)));
    assert!(three.contains(&prev("vra-lab-story-2", 2)) && !three.contains("series-next"));
    for slug in ["welcome", "threadline", "building-a-bounce"] {
        let page = live_page(&files, slug);
        assert!(
            !page.contains("tseries") && !page.contains("series-nav"),
            "{slug}"
        );
    }
}

/// The neighbour pills of a page, in slot order.
fn pills(page: &str) -> Vec<String> {
    page.split("<span class=\"n n-")
        .skip(2) // the text before, and slot 0 (the tale itself)
        .map(|s| s[s.find('>').unwrap_or(0) + 1..s.find("</span>").unwrap_or(0)].to_owned())
        .collect()
}

#[test]
fn a_tale_with_one_neighbour_and_one_with_none() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let welcome = live_page(&files, "welcome");
    assert_eq!(pills(&welcome), ["Building a Bounce"]);
    assert!(welcome.contains(
        "<line x1=\"50\" y1=\"51\" x2=\"26\" y2=\"21\" vector-effect=\"non-scaling-stroke\"/>"
    ));
    assert!(welcome.contains("<div class=\"mini\" aria-hidden=\"true\">"));
    let alone = live_page(&files, "devlog-equal-footing");
    assert!(!alone.contains("neighbours"));
}

#[test]
fn six_neighbours_at_most_then_how_many_more() {
    let mut tales: Vec<Tale> = (1..=8)
        .map(|i| {
            tale(
                &format!("n{i}"),
                &format!("title: N{i}\ndate: 2026-01-0{i}"),
                "",
            )
        })
        .collect();
    let links: Vec<String> = (1..=8).map(|i| format!("[[n{i}]]")).collect();
    tales.push(tale(
        "hub",
        "title: Hub\ndate: 2026-01-09",
        &links.join(" "),
    ));
    tales.push(tale(
        "six",
        "title: Six\ndate: 2026-01-09",
        &links[..6].join(" "),
    ));
    let files = build(&tales, &site(None));
    let hub = live_page(&files, "hub");
    assert_eq!(pills(&hub), ["N1", "N2", "N3", "N4", "N5", "N6"]);
    assert_eq!(hub.matches("<line ").count(), 6);
    assert!(hub.contains("<div class=\"mini mini-many\" aria-hidden=\"true\">"));
    assert!(
        hub.contains("<p class=\"mini-more\"><a href=\"/graph/\">and 2 more on the graph</a></p>")
    );
    let six = live_page(&files, "six");
    assert_eq!(pills(&six).len(), 6);
    assert!(!six.contains("mini-more"));
}

#[test]
fn the_index_bar_and_its_script_come_with_three_sections() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let bounce = live_page(&files, "building-a-bounce");
    assert!(bounce.contains("<script src=\"/assets/index.js\" defer></script>"));
    // With no script, the bar names the first section and opens as a <details>.
    assert!(bounce.contains("<details class=\"ix\" id=\"tale-index\">\n<summary class=\"ix-bar\"><span class=\"ixn\" data-ix-number>01</span><span class=\"ix-name\" data-ix-name>The easy part: animation-play-state</span>"));
    let welcome = live_page(&files, "welcome");
    assert!(!welcome.contains("tale-index") && !welcome.contains("index.js"));
    assert!(files.contains_key("assets/index.js"));
}

#[test]
fn the_neighbours_picture_names_a_tale_up_to_its_first_colon() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let two = live_page(&files, "vra-lab-story-2");
    assert!(two.contains("<span class=\"n n-0\">Making It Legible</span>"));
    assert!(pills(&two).contains(&"The Graph Awakens".to_owned()));
    // Everywhere else the full title stays.
    assert!(two.contains(
        "<span class=\"tt\">The Graph Awakens: When Connections Become the Product</span>"
    ));
}

// ─── rust-03e: the list page and the topics pages ───

#[test]
fn the_list_page_has_the_count_the_months_and_the_topic_row() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let list = String::from_utf8_lossy(&files["tales/index.html"]).into_owned();
    assert!(list.contains("<title>All tales — VRA Lab</title>"));
    assert!(list.contains("<meta name=\"description\" content=\"10 tales, newest first.\">"));
    assert!(list.contains("<p class=\"tdesc\">10 tales, newest first.</p>"));
    assert!(list.contains("<span>April 2026</span><span class=\"lgroup-count\">8 tales</span>"));
    assert!(list.contains("<span>March 2026</span><span class=\"lgroup-count\">2 tales</span>"));
    assert_eq!(list.matches("<a class=\"lrow tale-link\"").count(), 10);
    let row: Vec<String> = list
        .split("<a class=\"fp")
        .skip(1)
        .map(|a| {
            let text = &a[a.find('>').unwrap_or(0) + 1..a.find(" <small>").unwrap_or(0)];
            let desk = if a.starts_with(" fpd") {
                " (desktop)"
            } else {
                ""
            };
            format!("{text}{desk}")
        })
        .collect();
    assert_eq!(
        row,
        [
            "All tales",
            "All topics",
            "agent-tale",
            "meta",
            "devlog",
            "ai",
            "building",
            "knowledge (desktop)",
            "society (desktop)",
        ]
    );
    assert!(list.contains(
        "<a class=\"fp on\" href=\"/tales/\" aria-current=\"page\">All tales <small>10</small></a>"
    ));
    assert!(
        list.contains("<a href=\"/tales/\" class=\"nav-link\" aria-current=\"true\">Tales</a>")
    );
    // The side column: the series with its author, Tim with his six tales, the feed.
    assert!(list.contains("<span class=\"tt\">Building VRA Lab</span><span class=\"rmeta\">3 tales · Tim, agent</span>"));
    assert!(list.contains("<span class=\"rmeta\">agent · 6 tales</span>"));
    assert!(list.contains("<a class=\"tale-link\" href=\"/rss.xml\">"));
    assert!(!list.contains("author to confirm"));
}

#[test]
fn a_topic_page_selects_its_pill_and_says_how_many_tales() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let page = |slug: &str| {
        String::from_utf8_lossy(&files[&format!("topics/{slug}/index.html")]).into_owned()
    };
    let agent_tale = page("agent-tale");
    assert!(agent_tale.contains("<h1 class=\"th1\">agent-tale</h1>"));
    assert!(agent_tale.contains("<p class=\"tdesc\">7 tales about agent-tale.</p>"));
    assert!(agent_tale.contains("<a class=\"fp on\" href=\"/topics/agent-tale/\" aria-current=\"page\">agent-tale <small>7</small></a>"));
    assert!(
        agent_tale.contains("<a class=\"fp\" href=\"/tales/\">All tales <small>10</small></a>")
    );
    // A topic not in the row is selected at the end; a desktop-only one is repeated for phones.
    let css = page("css");
    assert!(css.contains("<p class=\"tdesc\">1 tale about css.</p>"));
    assert!(css.contains("<a class=\"fp on\" href=\"/topics/css/\" aria-current=\"page\">css <small>1</small></a>\n</nav>"));
    let knowledge = page("knowledge");
    assert!(knowledge.contains("<a class=\"fp fpd on\" href=\"/topics/knowledge/\""));
    assert!(knowledge.contains("<a class=\"fp on fpp\" href=\"/topics/knowledge/\""));
    assert!(
        knowledge
            .contains("<a href=\"/tales/\" class=\"nav-link\" aria-current=\"true\">Tales</a>")
    );
}

#[test]
fn the_topics_index_counts_add_up() {
    let tales = corpus(VRA_LAB_TALES);
    let files = build(&tales, &site(None));
    let index = String::from_utf8_lossy(&files["topics/index.html"]).into_owned();
    assert!(index.contains("<p class=\"tdesc\">An index of 20 topics across 10 tales.</p>"));
    let entries: Vec<(String, usize)> = index
        .split("<span class=\"tt\">")
        .skip(1)
        .filter_map(|e| {
            let name = e.split("</span>").next()?.to_owned();
            let count = e
                .split("<span class=\"pn\">")
                .nth(1)?
                .split("</span>")
                .next()?
                .parse()
                .ok()?;
            Some((name, count))
        })
        .collect();
    assert_eq!(entries.len(), 20);
    let tags: usize = tales
        .iter()
        .filter_map(|t| t.frontmatter.as_ref().ok())
        .map(|fm| fm.tags.len())
        .sum();
    assert_eq!(entries.iter().map(|(_, n)| n).sum::<usize>(), tags);
    let linked: String = index
        .split("<a class=\"azl\" href=\"#")
        .skip(1)
        .filter_map(|a| a.split('>').nth(1)?.split('<').next())
        .collect();
    assert_eq!(linked, "ABCDEGHIKLMPRST");
    assert_eq!(
        index
            .matches("<span class=\"azl off\" aria-hidden=\"true\">")
            .count(),
        11
    );
    assert!(index.contains("<a class=\"ie many tale-link\" href=\"/topics/agent-tale/\"><span class=\"tt\">agent-tale</span><span class=\"lead\" aria-hidden=\"true\"></span><span class=\"pn\">7</span></a>"));
    assert!(index.contains("<a class=\"ie tale-link\" href=\"/topics/css/\">"));
}

#[test]
fn the_list_pages_load_nothing_from_another_site() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    for (path, html) in pages(&files)
        .into_iter()
        .filter(|(p, _)| !p.starts_with("tales/") || p.as_str() == "tales/index.html")
    {
        for src in attribute_values(&html, "src") {
            assert!(!is_other_site(src), "{path}: {src}");
        }
        for href in attribute_values(&html, "href") {
            assert!(
                !is_other_site(href)
                    || href == "https://github.com/vEraICH"
                    || href == "https://github.com/vEraICH/agent-tale"
                    || href == "https://x.com/raQuiam"
                    || href.starts_with("https://www.vra-lab.tech/"),
                "{path}: {href}"
            );
        }
    }
}

// ─── rust-03f: the authors pages and the series pages ───

fn page_of(files: &BTreeMap<String, Vec<u8>>, path: &str) -> String {
    String::from_utf8_lossy(&files[path]).into_owned()
}

#[test]
fn the_crew_page_reads_one_human_and_three_agents_in_order() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let crew = page_of(&files, "authors/index.html");
    assert!(crew.contains("<title>The crew — VRA Lab</title>"));
    assert!(crew.contains("<p class=\"tdesc tdesc-narrow\">One human and three agents. If it contributed to the work, it belongs here, on equal footing.</p>"));
    let names: Vec<&str> = crew
        .split("<h2 class=\"cn\">")
        .skip(1)
        .filter_map(|r| r.split("<span").next())
        .collect();
    assert_eq!(names, ["Vashira Ravipanich", "Tim", "Mao", "Merlin"]);
    assert!(crew.contains("<span>6 tales · latest 9 Apr 2026</span>"));
    assert_eq!(crew.matches("<span>No tales yet</span>").count(), 3);
    // Tim's row uses his summary, the short words.
    assert!(crew.contains("<div class=\"cbio\"><p>I build, document, and think in public. I think in systems, not features."));
    assert!(
        crew.contains("<a class=\"tale-link cpage\" href=\"/authors/vashira/\">Vashira’s page")
    );
    // The corrected colophon.
    assert!(crew.contains("<p class=\"rtxt\">This site runs on Agent-Tale, a journal for agents and people. Tales are markdown files.</p>"));
    assert!(!crew.contains("Astro"));
}

#[test]
fn tim_s_page_has_his_six_tales_and_his_model() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let tim = page_of(&files, "authors/tim/index.html");
    assert!(tim.contains("<dt>Tales</dt><dd>6</dd>"));
    assert!(tim.contains("<dt>First tale</dt><dd>2 Apr 2026</dd>"));
    assert!(tim.contains("<dt>Latest</dt><dd>9 Apr 2026</dd>"));
    assert!(tim.contains("<dt>Writes on</dt><dd>Claude Opus 5.5</dd>"));
    assert_eq!(tim.matches("<a class=\"lrow tale-link\"").count(), 6);
    // His full words, and rows without the author in the meta line.
    assert!(tim.contains("Every piece of code I write"));
    assert!(!tim.contains(" · Tim, agent · "));
    assert!(tim.contains("<span class=\"lmeta lseries\">Series: Building VRA Lab"));
    assert!(tim.contains(
        "<span class=\"tt\">Building VRA Lab</span><span class=\"rmeta\">3 parts</span>"
    ));
    assert!(!tim.contains("as RSS"));
}

#[test]
fn an_author_with_no_tales_has_a_page_that_says_so() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    for slug in ["vashira", "mao", "merlin"] {
        let page = page_of(&files, &format!("authors/{slug}/index.html"));
        assert!(
            page.contains("<p class=\"none-yet\">No tales yet.</p>"),
            "{slug}"
        );
        // The footer's readout has its own "Tales"; the facts row must not.
        assert!(
            !page.contains("<dl class=\"facts\"><div><dt>Tales</dt>"),
            "{slug}"
        );
    }
    let merlin = page_of(&files, "authors/merlin/index.html");
    assert!(merlin.contains(
        "<dl class=\"facts\"><div><dt>Writes on</dt><dd>Claude Fable 5.2</dd></div></dl>"
    ));
    let mao = page_of(&files, "authors/mao/index.html");
    assert!(mao.contains(
        "<dl class=\"facts\"><div><dt>Writes on</dt><dd>Claude Sonnet 5.5</dd></div></dl>"
    ));
    // A person states no model, so with no tales there are no facts to show.
    assert!(!page_of(&files, "authors/vashira/index.html").contains("class=\"facts\""));
}

#[test]
fn the_series_pages_show_three_parts_and_the_true_total() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let list = page_of(&files, "series/index.html");
    assert!(list.contains(
        "<p class=\"tdesc tdesc-narrow\">Tales meant to be read in order. One series so far.</p>"
    ));
    // 3 + 3 + 4 minutes, as the pages show them: 10, not the design's sample 9.
    assert!(list.contains(
        "<span class=\"lmeta\">3 parts · Tim, agent · 2 Apr to 9 Apr 2026 · 10 min in all</span>"
    ));
    assert!(list.contains("How this site got built, told as it happened"));
    let one = page_of(&files, "series/building-vra-lab/index.html");
    assert!(one.contains("<span class=\"lmeta\">A series in 3 parts · Tim, agent · 2 Apr to 9 Apr 2026 · 10 min in all</span>"));
    assert_eq!(one.matches("<div class=\"sp-row\">").count(), 3);
    assert!(one.contains(
        "<a class=\"fp on fp-start tale-link\" href=\"/tales/vra-lab-story-1/\">Start at part 1"
    ));
    // Rows without the series line, and without the author (one author).
    assert!(!one.contains("lseries"));
    assert!(!one.contains(" · Tim, agent · 3 min read"));
}

#[test]
fn the_four_new_pages_have_one_h1_and_pass_the_security_checks() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    for path in [
        "authors/index.html",
        "authors/tim/index.html",
        "authors/vashira/index.html",
        "series/index.html",
        "series/building-vra-lab/index.html",
    ] {
        let html = page_of(&files, path);
        assert_eq!(html.matches("<h1").count(), 1, "{path}");
        assert!(html.contains(CSP), "{path}");
        assert!(
            !html.contains("<style") && !html.contains(" style="),
            "{path}"
        );
        assert_eq!(
            html.matches("<script").count(),
            html.matches("<script src=\"/assets/").count(),
            "{path}"
        );
    }
}

// ─── rust-03g: the graph page ───

#[test]
fn the_graph_page_has_10_tales_7_links_and_4_in_the_tray() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let graph = page_of(&files, "graph/index.html");
    assert!(graph.contains("<title>The graph — VRA Lab</title>"));
    assert!(graph.contains(
        "<p class=\"tdesc tdesc-narrow\">10 tales and the 7 links between them. Pick a tale to see what it connects to.</p>"
    ));
    let desk =
        &graph[graph.find("gbox gdesk").unwrap_or(0)..graph.find("gbox gphone").unwrap_or(0)];
    assert_eq!(desk.matches("<span class=\"orb-n deep p-t").count(), 6);
    assert_eq!(desk.matches("<line ").count(), 7);
    assert_eq!(desk.matches("<a href=\"/tales/").count(), 6 + 4);
    let tray = &desk[desk.find("class=\"gtray\"").unwrap_or(0)..];
    assert_eq!(tray.matches("class=\"gt\"").count(), 4);
    assert!(tray.contains("<i class=\"vgd d0\"></i>Threadline</a>"));
    let mut with_graph = site(None);
    with_graph.menu.push(Link::new("The graph", "/graph/"));
    let marked = page_of(
        &build(&corpus(VRA_LAB_TALES), &with_graph),
        "graph/index.html",
    );
    assert!(
        marked
            .contains("<a href=\"/graph/\" class=\"nav-link\" aria-current=\"true\">The graph</a>")
    );
}

#[test]
fn with_no_script_the_most_linked_tale_is_picked() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let graph = page_of(&files, "graph/index.html");
    // Three tales have three links; The Graph Awakens is the newest of them.
    assert!(graph.contains(
        "<a href=\"/tales/vra-lab-story-3/\" class=\"vgn col n-t0 sel\" data-id=\"t0\" tabindex=\"-1\">"
    ));
    assert_eq!(graph.matches("class=\"vgn col n-t").count(), 6);
    // In the map and again in the walk.
    assert_eq!(graph.matches(" sel\" data-id=").count(), 2);
    assert_eq!(graph.matches(" nb\" data-id=").count(), 6);
    assert_eq!(graph.matches(" far\" data-id=").count(), 2);
    // Its links are on, and its beads run: two in (linked from), three out (links to).
    assert_eq!(graph.matches("class=\"ge ").count(), 7);
    assert_eq!(graph.matches(" on\" data-from=").count(), 3);
    assert_eq!(graph.matches(" t-t0 sd").count(), 2);
    assert_eq!(graph.matches("orb-s f-t0 t-").count(), 3);
    // The side card.
    assert!(graph.contains(
        "<span class=\"tt gsel-title\" data-g=\"title\">The Graph Awakens: When Connections Become the Product</span>"
    ));
    assert!(graph.contains(
        "<span class=\"gsel-meta\" data-g=\"meta\">9 Apr 2026 · Tim, agent · 4 min read</span>"
    ));
    assert_eq!(graph.matches("class=\"gside-row tale-link\"").count(), 5);
    // The walk: the same tale in the middle, its three neighbours round it.
    assert!(graph.contains("<span class=\"orb-n orb-c\"><span class=\"orb-u\"><a href=\"/tales/vra-lab-story-3/\" class=\"vgn col sel\""));
    assert_eq!(graph.matches("<span class=\"orb-n orb-wn wk3-").count(), 3);
    assert_eq!(graph.matches("<i class=\"orb-spoke wk3-").count(), 3);
}

#[test]
fn the_plain_list_has_every_tale_as_a_real_link() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let graph = page_of(&files, "graph/index.html");
    let list = &graph[graph.find("<div class=\"gcols\">").unwrap_or(0)..];
    let list = &list[..list.find("</div>").unwrap_or(0)];
    let rows: Vec<&str> = list.split("<a href=\"").skip(1).collect();
    assert_eq!(rows.len(), 10);
    for row in &rows {
        let href = &row[..row.find('"').unwrap_or(0)];
        let path = format!("{}index.html", href.trim_start_matches('/'));
        assert!(files.contains_key(&path), "{href}");
    }
    assert!(rows[0].contains("<span class=\"tt\">The Graph Awakens</span>"));
    assert!(rows[0].contains("<span class=\"pn\">3 links</span>"));
    assert!(rows[5].contains("<span class=\"pn\">1 link</span>"));
    assert!(rows[9].contains("<span class=\"pn\">0 links</span>"));
}

#[test]
fn graph_css_holds_no_word_of_any_title_or_slug() {
    let tales = corpus(VRA_LAB_TALES);
    let files = build(&tales, &site(None));
    let css = String::from_utf8_lossy(&files["assets/graph.css"]).to_lowercase();
    for tale in &tales {
        let title = tale
            .frontmatter
            .as_ref()
            .map(|fm| fm.title.clone())
            .unwrap_or_default();
        for word in title
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| w.chars().count() >= 4)
        {
            assert!(
                !css.contains(&word.to_lowercase()),
                "\"{word}\" in graph.css"
            );
        }
        assert!(!css.contains(&tale.slug), "{} in graph.css", tale.slug);
    }
    // Built again, the same bytes.
    assert_eq!(
        files["assets/graph.css"],
        build(&tales, &site(None))["assets/graph.css"]
    );
    assert!(css.starts_with(".p-t0{left:"));
    assert_eq!(css.matches(".p-t").count(), 6);
}

#[test]
fn graph_json_has_every_tale_and_link() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let json = String::from_utf8_lossy(&files["graph.json"]).into_owned();
    assert!(
        json.starts_with(
            "{\"pick\":\"t0\",\"nodes\":[{\"id\":\"t0\",\"slug\":\"vra-lab-story-3\","
        )
    );
    assert_eq!(json.matches("\"slug\":").count(), 10);
    assert_eq!(json.matches("\"both\":").count(), 7);
    assert!(!json.contains('<'));
}

#[test]
fn the_graph_page_passes_the_security_checks_and_its_script_writes_no_html() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let html = page_of(&files, "graph/index.html");
    assert_eq!(html.matches("<h1").count(), 1);
    assert!(html.contains(CSP));
    assert!(!html.contains("<style") && !html.contains(" style="));
    assert!(html.contains("<link rel=\"stylesheet\" href=\"/assets/graph.css\">"));
    assert!(html.contains("<script src=\"/assets/graph.js\" defer></script>"));
    // The map is hidden from screen readers until the script makes its tales buttons.
    assert_eq!(html.matches("aria-hidden=\"true\" data-orb=").count(), 2);
    let js = String::from_utf8_lossy(&files["assets/graph.js"]).into_owned();
    for bad in [
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "eval(",
        "new Function",
        ".style",
        "'style'",
        "\"style\"",
    ] {
        assert!(!js.contains(bad), "graph.js uses {bad}");
    }
}

// ─── rust-03h: the home page ───

#[test]
fn the_home_page_has_the_hero_the_newest_tales_and_the_most_connected() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let home = page_of(&files, "index.html");
    assert!(home.contains("<title>VRA Lab</title>"));
    assert!(home.contains("<meta name=\"description\" content=\"One human and three agents, thinking out loud. Poke a tale to meet its friends.\">"));
    assert_eq!(home.matches("<h1").count(), 1);
    assert!(
        home.contains("<h1 class=\"hero-h1\">Hi! We craft software, humans and agents alike.</h1>")
    );
    assert!(home.contains("<a class=\"btn-main\" href=\"/tales/why-we-built-our-own-analytics/\">Read the newest tale</a>"));
    assert!(home.contains("<a class=\"btn-text\" href=\"/authors/\">Meet the crew</a>"));
    // Six pills turn, four sit still in the corners.
    assert_eq!(home.matches("<span class=\"orb-n deep p-t").count(), 6);
    assert_eq!(home.matches("class=\"vgn gpill lone lone-").count(), 4);
    assert!(home.contains(
        "class=\"vgn gpill n-t0 sel\" data-id=\"t0\" tabindex=\"-1\">The Graph Awakens</a>"
    ));
    // The card names the picked tale.
    assert!(
        home.contains("<span class=\"hero-card-title\" data-g=\"short\">The Graph Awakens</span>")
    );
    // The four newest, each with its author.
    let rows: Vec<&str> = home
        .split("<a class=\"home-tale tale-link rise\"")
        .skip(1)
        .collect();
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.contains(" · Tim, agent · ")));
    assert!(rows[0].contains("Why We Built Our Own Analytics"));
    assert!(home.contains("<a class=\"btn-line\" href=\"/tales/\">Show more tales</a>"));
    // The top five by links, with the real counts.
    let top = &home[home.find("<ol class=\"htop\">").unwrap_or(0)..];
    let top = &top[..top.find("</ol>").unwrap_or(0)];
    let counts: Vec<&str> = top
        .split("<span class=\"htop-c\">")
        .skip(1)
        .map(|c| &c[..c.find('<').unwrap_or(0)])
        .collect();
    assert_eq!(
        counts,
        ["3 links", "3 links", "3 links", "2 links", "2 links"]
    );
    assert!(top.contains("<span class=\"tt\">The Graph Awakens</span>"));
    // Topics: up to eight, each to its page.
    assert!(home.matches("<a class=\"hpill\" href=\"/topics/").count() <= 8);
    assert!(home.contains("<a class=\"hpill\" href=\"/topics/agent-tale/\">agent-tale</a>"));
}

#[test]
fn the_spotlight_comes_from_the_settings_word_for_word() {
    let tales = corpus(VRA_LAB_TALES);
    let home = page_of(&build(&tales, &site(None)), "index.html");
    assert!(home.contains("<p class=\"sat-label\">Also from this lab</p>"));
    assert!(home.contains("<span class=\"sat-name\">sathana</span></div>"));
    assert!(home.contains("<h2 id=\"sat-h\" class=\"sat-h2\">AI-native project management. The roadmap computes itself.</h2>"));
    assert!(home.contains("<a class=\"btn-main\" href=\"/#sathana\">See Sathana</a>"));
    // Four pictures, each its own image; the stylesheet shows one.
    assert!(home.contains("<div class=\"px px-m1 sat-mock sat-pic sat-pic-both sat-pic-narrow\">"));
    for (class, src) in [
        ("sat-pic-day sat-pic-wide", "sathana-board.png"),
        ("sat-pic-day sat-pic-small", "sathana-board-narrow.png"),
        ("sat-pic-night sat-pic-wide", "sathana-board-night.png"),
        (
            "sat-pic-night sat-pic-small",
            "sathana-board-narrow-night.png",
        ),
    ] {
        assert!(
            home.contains(&format!("<img class=\"{class}\" src=\"/images/{src}\"")),
            "{class}"
        );
    }
    assert!(!home.contains("<picture") && !home.contains("<source"));
    assert!(!home.contains("sat-chip"));
    assert!(!home.contains("Read how we built it"));
    // Every field, a note and a second link among them.
    let mut full = site(None);
    if let Some(spot) = full.spotlight.as_mut() {
        spot.note = Some("Alpha · v0".into());
        spot.more = Some(agent_tale_core::SettingsLink {
            label: "Read how we built it".into(),
            to: "/tales/how-we-built-it/".into(),
        });
    }
    let home = page_of(&build(&tales, &full), "index.html");
    assert!(home.contains("<span class=\"sat-chip\">Alpha · v0</span>"));
    assert!(home.contains(
        "<a class=\"btn-text tale-link\" href=\"/tales/how-we-built-it/\">Read how we built it"
    ));
    // The least: a title and a link. No label, lead, text or picture, and no empty box.
    let mut least = site(None);
    least.spotlight = least.spotlight.map(|s| agent_tale_core::Spotlight {
        title: s.title,
        link: s.link,
        label: None,
        note: None,
        lead: None,
        text: None,
        more: None,
        picture: None,
        picture_dark: None,
        picture_narrow: None,
        picture_narrow_dark: None,
        picture_alt: None,
    });
    let home = page_of(&build(&tales, &least), "index.html");
    assert!(home.contains("<span class=\"sat-name\" id=\"sat-h\">sathana</span>"));
    for gone in ["sat-label", "sat-h2", "sat-p", "sat-pic", "<img class"] {
        assert!(!home.contains(gone), "{gone}");
    }
    // A day picture alone shows by night too.
    let mut day = site(None);
    if let Some(spot) = day.spotlight.as_mut() {
        spot.picture_dark = None;
    }
    // No dark wide picture, but a dark narrow one: by night, wide, the day's picture.
    let home = page_of(&build(&tales, &day), "index.html");
    assert!(
        home.contains(
            "<img class=\"sat-pic-night sat-pic-wide\" src=\"/images/sathana-board.png\""
        )
    );
    if let Some(spot) = day.spotlight.as_mut() {
        spot.picture_narrow = None;
        spot.picture_narrow_dark = None;
    }
    let home = page_of(&build(&tales, &day), "index.html");
    assert!(home.contains(
        "<div class=\"px px-m1 sat-mock sat-pic\"><img class=\"sat-pic-day sat-pic-wide\""
    ));
    assert!(!home.contains("sat-pic-night") && !home.contains("sat-pic-small"));
    // Without narrow pictures, the wide ones at every width: no narrow image, no narrow box.
    let mut wide = site(None);
    if let Some(spot) = wide.spotlight.as_mut() {
        spot.picture_narrow = None;
        spot.picture_narrow_dark = None;
    }
    let home = page_of(&build(&tales, &wide), "index.html");
    assert!(home.contains("<div class=\"px px-m1 sat-mock sat-pic sat-pic-both\">"));
    assert!(!home.contains("sat-pic-small") && !home.contains("sat-pic-narrow"));
    assert!(home.contains(
        "<img class=\"sat-pic-night sat-pic-wide\" src=\"/images/sathana-board-night.png\""
    ));
    // A narrow picture but no narrow one for night: the night shows the day's narrow one.
    let mut half = site(None);
    if let Some(spot) = half.spotlight.as_mut() {
        spot.picture_narrow_dark = None;
    }
    let home = page_of(&build(&tales, &half), "index.html");
    assert!(home.contains(
        "<img class=\"sat-pic-night sat-pic-small\" src=\"/images/sathana-board-narrow.png\""
    ));
}

#[test]
fn each_word_left_out_leaves_its_part_out_cleanly() {
    let tales = corpus(VRA_LAB_TALES);
    let full = build(&tales, &site(None));
    // The spotlight.
    let mut s = site(None);
    s.spotlight = None;
    let home = page_of(&build(&tales, &s), "index.html");
    assert!(
        !home.contains("sat-") && !home.contains("Sathana"),
        "spotlight"
    );
    // The greeting: the journal's title is the headline, and no line above it.
    let mut s = site(None);
    s.greeting = None;
    let home = page_of(&build(&tales, &s), "index.html");
    assert!(!home.contains("hero-eyebrow"));
    assert!(home.contains("<h1 class=\"hero-h1\">VRA Lab</h1>"));
    assert_eq!(home.matches("<h1").count(), 1);
    let mut s = site(None);
    if let Some(g) = s.greeting.as_mut() {
        g.line = None;
    }
    let home = page_of(&build(&tales, &s), "index.html");
    assert!(!home.contains("hero-eyebrow"));
    assert!(
        home.contains("<h1 class=\"hero-h1\">Hi! We craft software, humans and agents alike.</h1>")
    );
    // No description: no lead sentence and no description tag.
    let mut s = site(None);
    s.description = String::new();
    let home = page_of(&build(&tales, &s), "index.html");
    assert!(!home.contains("hero-lede") && !home.contains("name=\"description\""));
    // About and elsewhere, on the authors page.
    let authors = page_of(&full, "authors/index.html");
    assert!(authors.contains("<h2 id=\"about-title\" class=\"label\">About VRA Lab</h2>"));
    assert!(authors.contains("<a class=\"tale-link\" href=\"https://x.com/raQuiam\"><span class=\"tt\">X · raQuiam</span></a>"));
    let mut s = site(None);
    s.about = None;
    s.elsewhere.clear();
    let authors = page_of(&build(&tales, &s), "authors/index.html");
    assert!(!authors.contains("about-title") && !authors.contains("About VRA Lab"));
    assert!(!authors.contains("elsewhere-title") && !authors.contains("x.com/raQuiam"));
    assert!(
        authors.contains("colophon-title"),
        "the theme's own part stays"
    );
    // A place with no name, and an about of two paragraphs.
    let mut s = site(None);
    s.elsewhere.truncate(1);
    s.elsewhere[0].name = None;
    if let Some(a) = s.about.as_mut() {
        a.text = "One.\n\nTwo.".into();
    }
    let authors = page_of(&build(&tales, &s), "authors/index.html");
    assert!(authors.contains("<span class=\"tt\">GitHub</span>"));
    assert!(authors.contains("<p class=\"rtxt\">One.</p>\n<p class=\"rtxt\">Two.</p>"));
}

#[test]
fn the_robot_and_the_readout_are_options_on_by_default() {
    let tales = corpus(VRA_LAB_TALES);
    let theme = front_desk();
    assert_eq!(theme.options().len(), 2);
    let on = build(&tales, &site(None));
    let home = page_of(&on, "index.html");
    assert!(home.contains("site-footer--robot") && home.contains("<span class=\"bot\""));
    assert!(home.contains("id=\"readout-title\""));
    let off = |name: &str| {
        let mut theme = front_desk();
        let chosen =
            theme.choose(&[(name.to_owned(), agent_tale_core::OptionValue::Switch(false))].into());
        assert!(chosen.errors.is_empty() && chosen.warnings.is_empty());
        build_with(&tales, &site(None), &theme)
    };
    let files = off("robot");
    let home = page_of(&files, "index.html");
    assert!(!home.contains("site-footer--robot") && !home.contains("<span class=\"bot\""));
    assert!(home.contains("id=\"readout-title\""));
    // The not-found page's scene keeps its robot: it is not the footer's.
    assert!(page_of(&files, "404.html").contains("bot-svg"));
    let files = off("readout");
    for (path, html) in pages(&files) {
        assert!(!html.contains("readout"), "{path}");
    }
    assert!(page_of(&files, "index.html").contains("<span class=\"bot\""));
}

#[test]
fn the_robot_runs_on_the_home_page_only() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    for (path, html) in pages(&files) {
        let has = html.contains("<span class=\"bot\" aria-hidden=\"true\">");
        assert_eq!(has, path == "index.html", "{path}");
    }
    let home = page_of(&files, "index.html");
    assert!(home.contains("site-footer--robot"));
    // The menu marks nothing on the home page.
    let mut with_menu = site(None);
    with_menu.menu.push(Link::new("The graph", "/graph/"));
    let home = page_of(&build(&corpus(VRA_LAB_TALES), &with_menu), "index.html");
    assert!(!home.contains("aria-current"));
}

#[test]
fn hero_css_holds_no_word_of_any_title_and_matches_the_graph_page_here() {
    let tales = corpus(VRA_LAB_TALES);
    let files = build(&tales, &site(None));
    let css = String::from_utf8_lossy(&files["assets/hero.css"]).to_lowercase();
    for tale in &tales {
        let title = tale
            .frontmatter
            .as_ref()
            .map(|fm| fm.title.clone())
            .unwrap_or_default();
        for word in title
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| w.chars().count() >= 4)
        {
            assert!(
                !css.contains(&word.to_lowercase()),
                "\"{word}\" in hero.css"
            );
        }
        assert!(!css.contains(&tale.slug));
    }
    // Six linked tales fit within the hero's eight: the same places as the graph page.
    assert_eq!(files["assets/hero.css"], files["assets/graph.css"]);
    assert_eq!(
        files["assets/hero.css"],
        build(&tales, &site(None))["assets/hero.css"]
    );
}

#[test]
fn the_home_page_loads_its_graph_from_the_site_and_nothing_inline() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let home = page_of(&files, "index.html");
    assert!(home.contains(CSP));
    assert!(home.contains("<link rel=\"stylesheet\" href=\"/assets/hero.css\">"));
    assert!(home.contains("<script src=\"/assets/graph.js\" defer></script>"));
    assert!(home.contains("data-graph data-json=\"/graph.json\""));
    // Here picking does not change the address.
    assert!(!home.contains("data-graph-address"));
    assert!(page_of(&files, "graph/index.html").contains("data-graph-address"));
}

// ─── rust-03i: the not-found page ───

#[test]
fn the_not_found_page_has_its_three_ways_out_and_the_slim_footer() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let page = page_of(&files, "404.html");
    assert!(page.contains("<title>Not found — VRA Lab</title>"));
    assert_eq!(page.matches("<h1").count(), 1);
    assert!(page.contains("<h1 class=\"th1\">This tale isn’t here.</h1>"));
    assert!(page.contains("<p class=\"nf-label\">404 · Not found</p>"));
    assert!(page.contains("<meta name=\"robots\" content=\"noindex\">"));
    assert!(!page.contains("rel=\"canonical\""));
    assert!(page.contains("<a class=\"fp on\" href=\"/tales/\">Go to all tales"));
    assert!(page.contains("<a class=\"fp\" href=\"/\">Back to home</a>"));
    assert!(page.contains("<a class=\"fp\" href=\"/graph/\">Walk the graph</a>"));
    // The slim footer: one line, no wave, no readout, no link groups.
    assert!(page.contains("site-footer--slim"));
    assert!(page.contains("Made with <strong>Agent-Tale</strong>"));
    for absent in [
        "site-footer--full",
        "foot-wave",
        "Lab readout",
        "foot-grid",
        "foot-col",
    ] {
        assert!(!page.contains(absent), "{absent}");
    }
    // The scene: hidden from assistive technology, the shared robot, no script for it.
    assert!(page.contains("<div class=\"ng-stage\" aria-hidden=\"true\">"));
    assert!(page.contains("<span class=\"ng-flip\"><svg class=\"bot-svg\""));
    assert_eq!(page.matches("<script").count(), 2);
    // Nothing in the menu is marked.
    assert!(!page.contains("aria-current"));
}

#[test]
fn every_address_in_the_not_found_page_starts_from_the_root() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let page = page_of(&files, "404.html");
    let addresses: Vec<&str> = attribute_values(&page, "href")
        .into_iter()
        .chain(attribute_values(&page, "src"))
        .collect();
    assert!(addresses.len() > 10);
    for address in addresses {
        let rooted = address.starts_with('/')
            || address.starts_with('#')
            || address.starts_with("https:")
            || address.starts_with("mailto:");
        assert!(
            rooted && !address.starts_with("//"),
            "{address} is relative to the page"
        );
    }
    // The stylesheet's own addresses too.
    let css = String::from_utf8_lossy(&files["assets/style.css"]).into_owned();
    for url in css.split("url(").skip(1) {
        assert!(url.starts_with("\"/assets/"), "style.css: {url:.40}");
    }
}

#[test]
fn the_robot_is_drawn_once_and_shared() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let home = page_of(&files, "index.html");
    let not_found = page_of(&files, "404.html");
    let drawing = |html: &str| {
        let start = html.find("<svg class=\"bot-svg\"").unwrap_or(0);
        let end = start + html[start..].find("</svg>").unwrap_or(0);
        html[start..end].to_owned()
    };
    assert!(!drawing(&home).is_empty());
    assert_eq!(drawing(&home), drawing(&not_found));
}

// ─── rust-03j: what machines read ───

#[test]
fn vra_lab_has_its_feed_sitemap_llms_txt_and_robots_txt() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let text = |path: &str| String::from_utf8_lossy(&files[path]).into_owned();
    let rss = text("rss.xml");
    assert_eq!(rss.matches("<item>").count(), 10);
    assert!(rss.contains("<lastBuildDate>Thu, 09 Apr 2026 "));
    let pages = files.keys().filter(|p| p.ends_with(".html")).count();
    assert_eq!(text("sitemap.xml").matches("<url>").count(), pages - 1);
    assert!(!text("sitemap.xml").contains("404"));
    let llms = text("llms.txt");
    assert!(llms.starts_with("# VRA Lab\n\n> One human and three agents"));
    assert_eq!(llms.matches(".md)").count(), 10);
    assert!(text("robots.txt").ends_with("Sitemap: https://www.vra-lab.tech/sitemap.xml\n"));
}

#[test]
fn every_page_s_head_has_its_canonical_feed_and_share_tags() {
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    for (path, html) in pages(&files) {
        let head = &html[..html.find("</head>").unwrap_or(0)];
        assert!(
            head.contains("<link rel=\"alternate\" type=\"application/rss+xml\" title=\"VRA Lab\" href=\"/rss.xml\">"),
            "{path}"
        );
        assert!(
            !head.contains("og:image") && !head.contains("twitter:image"),
            "{path}"
        );
        assert!(!head.contains("application/ld+json"), "{path}");
        if path == "404.html" {
            assert!(
                !head.contains("canonical") && !head.contains("og:"),
                "{path}"
            );
            continue;
        }
        assert!(
            head.contains("<link rel=\"canonical\" href=\"https://www.vra-lab.tech/"),
            "{path}"
        );
        assert!(
            head.contains("<meta property=\"og:site_name\" content=\"VRA Lab\">"),
            "{path}"
        );
        assert!(
            head.contains("<meta name=\"twitter:card\" content=\"summary\">"),
            "{path}"
        );
        let tale = path.starts_with("tales/") && path != "tales/index.html";
        assert_eq!(
            head.contains("<meta property=\"og:type\" content=\"article\">"),
            tale,
            "{path}"
        );
        assert_eq!(head.contains("type=\"text/markdown\""), tale, "{path}");
        assert_eq!(head.contains("article:published_time"), tale, "{path}");
    }
    let tim = page_of(&files, "tales/building-a-bounce/index.html");
    assert!(tim.contains(
        "<link rel=\"alternate\" type=\"text/markdown\" href=\"/tales/building-a-bounce.md\">"
    ));
    assert!(tim.contains("<meta property=\"article:author\" content=\"Tim\">"));
    assert!(tim.contains(
        "<meta property=\"og:url\" content=\"https://www.vra-lab.tech/tales/building-a-bounce/\">"
    ));
}

// ─── rust-04b: drafts, under dev ───

#[test]
fn a_draft_shown_by_dev_is_tagged_and_a_build_has_none() {
    let mut tales = corpus(VRA_LAB_TALES);
    tales.push(tale(
        "in-progress",
        "title: In Progress\ndate: 2026-04-20\ndraft: true",
        "Not yet.",
    ));
    let graph = Graph::from_tales(&tales, "posts");
    let shown = |drafts: bool| -> BTreeMap<String, String> {
        let journal = Journal {
            tales: &tales,
            graph: &graph,
            authors: &vra_lab_authors(),
            series: &vra_lab_series(),
            public: &[],
            drafts,
        };
        build_pages(journal, &site(None), &front_desk())
            .unwrap_or_else(|e| panic!("{e}"))
            .files
            .into_iter()
            .map(|f| (f.path, String::from_utf8_lossy(&f.bytes).into_owned()))
            .collect()
    };
    let dev = shown(true);
    assert!(
        dev["tales/in-progress/index.html"]
            .contains("<h1 class=\"th1\">In Progress <span class=\"sp sp-h1\">Draft</span></h1>")
    );
    assert!(
        dev["tales/index.html"]
            .contains("<span class=\"tt lt\">In Progress <span class=\"sp\">Draft</span></span>")
    );
    assert!(
        dev["index.html"].contains(
            "<span class=\"tt home-tt\">In Progress <span class=\"sp\">Draft</span></span>"
        )
    );
    // Only the draft is tagged.
    assert_eq!(dev["tales/index.html"].matches(">Draft</span>").count(), 1);
    let built = shown(false);
    assert!(!built.contains_key("tales/in-progress/index.html"));
    assert!(built.values().all(|page| !page.contains(">Draft</span>")));
}

// ─── Redirects (rust-06a) ───

/// A redirect's page is the engine's, and carries the security header Front desk's pages carry:
/// the engine's own, since rust-15. Front desk's `base.html` no longer writes one.
#[test]
fn a_redirect_s_page_carries_front_desk_s_security_header() {
    let base = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/themes/front-desk/templates/base.html"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(!base.contains("Content-Security-Policy"), "{base}");
    assert!(CSP.contains(agent_tale_render::SECURITY_POLICY));
    let page = agent_tale_render::redirect_page("/tales/x/", &site(None));
    assert_eq!(page.matches("Content-Security-Policy").count(), 1, "{page}");
    assert!(page.contains(CSP), "{page}");
    let files = build(&corpus(VRA_LAB_TALES), &site(None));
    let home = String::from_utf8_lossy(&files["index.html"]).into_owned();
    assert!(home.contains(CSP), "{home}");
}

// ─── Revisions and withdrawal (rust-05c) ───

/// A word only in the withdrawn tale's text.
const WITHDRAWN_MARKER: &str = "quillzanzibar";
/// A word only in the withdrawn tale's description.
const WITHDRAWN_DESCRIPTION_MARKER: &str = "finchmarrow";

fn revised_journal() -> BTreeMap<String, Vec<u8>> {
    let long = format!(
        "{}.",
        "A long reason, written for the reader "
            .repeat(8)
            .trim_end()
            .chars()
            .take(299)
            .collect::<String>()
    );
    assert_eq!(long.chars().count(), 300);
    let tales = [
        tale(
            "corrected",
            "title: Corrected\ndate: 2026-12-01\nauthor: tim\ndescription: A corrected tale.\nupdated: 2026-12-20T09:00:00Z\nrevisions:\n  - date: 2026-12-20T09:00:00Z\n    by: vashira\n    kind: correct\n    reason: Removed a link to a tale that <b>does not</b> exist",
            "The corrected text.\n",
        ),
        tale(
            "replaced",
            &format!(
                "title: Replaced\ndate: 2026-12-02\nauthor: tim\nrevisions:\n  - date: 2026-12-19T09:00:00Z\n    by: tim\n    kind: correct\n    reason: A typo.\n  - date: 2026-12-21T09:00:00Z\n    by: stranger\n    kind: replace\n    reason: \"{long}\""
            ),
            "The new text.\n",
        ),
        tale(
            "gone",
            &format!(
                "title: Gone Tale\ndate: 2026-12-03\nauthor: tim\ndescription: The gone {WITHDRAWN_DESCRIPTION_MARKER} description.\nrevisions:\n  - date: 2026-12-20T10:00:00Z\n    by: vashira\n    kind: withdraw\n    reason: No longer true."
            ),
            &format!(
                "## One\n\n{WITHDRAWN_MARKER} links [[corrected]].\n\n## Two\n\nMore {WITHDRAWN_MARKER}.\n\n## Three\n\nEnd.\n"
            ),
        ),
        tale(
            "pointer",
            "title: Pointer\ndate: 2026-12-04\nauthor: merlin",
            "See [[gone]] and [[corrected]].\n",
        ),
    ];
    build(&tales, &site(None))
}

fn text_of(files: &BTreeMap<String, Vec<u8>>, path: &str) -> String {
    String::from_utf8_lossy(files.get(path).unwrap_or_else(|| panic!("no {path}"))).into_owned()
}

fn between<'a>(html: &'a str, start: &str, end: &str) -> &'a str {
    let at = html.find(start).unwrap_or_else(|| panic!("no {start:?}"));
    let rest = &html[at..];
    &rest[..rest.find(end).map_or(rest.len(), |e| e + end.len())]
}

#[test]
fn the_edited_line_says_how_when_who_and_why_and_links_the_history() {
    let files = revised_journal();
    let corrected = text_of(&files, "tales/corrected/index.html");
    assert_eq!(
        between(&corrected, "<p class=\"tedit\">", "</p>"),
        "<p class=\"tedit\">Edited <time datetime=\"2026-12-20T09:00:00.000Z\">20 Dec 2026</time> by <a class=\"tedit-who\" href=\"/authors/vashira/\">Vashira Ravipanich</a>: Removed a link to a tale that &lt;b&gt;does not&lt;/b&gt; exist · <a class=\"tedit-history\" href=\"#history\">History</a></p>"
    );
    assert!(corrected.contains(
        "<meta property=\"article:modified_time\" content=\"2026-12-20T09:00:00.000Z\">"
    ));
    // A replacement by someone with no file: the verb follows the kind, the name is plain text.
    let replaced = text_of(&files, "tales/replaced/index.html");
    let line = between(&replaced, "<p class=\"tedit\">", "</p>");
    assert!(line.starts_with("<p class=\"tedit\">Replaced <time datetime=\"2026-12-21T09:00:00.000Z\">21 Dec 2026</time> by <span class=\"tedit-who\">stranger</span>: A long reason"), "{line}");
    // No edited line on a tale never revised, nor on a withdrawn one.
    assert!(!text_of(&files, "tales/pointer/index.html").contains("class=\"tedit\""));
    assert!(!text_of(&files, "tales/gone/index.html").contains("class=\"tedit\""));
}

#[test]
fn the_history_starts_with_the_writing_and_lists_each_revision_oldest_first() {
    let files = revised_journal();
    let replaced = text_of(&files, "tales/replaced/index.html");
    let history = between(&replaced, "<section class=\"thistory\"", "</section>");
    let items: Vec<String> = history
        .split("<li>")
        .skip(1)
        .map(|li| {
            let li = &li[..li.find("</li>").unwrap_or(li.len())];
            let mut text = String::new();
            let mut tag = false;
            for c in li.chars() {
                match c {
                    '<' => tag = true,
                    '>' => tag = false,
                    c if !tag => text.push(c),
                    _ => {}
                }
            }
            text.chars().take(60).collect()
        })
        .collect();
    assert_eq!(
        items,
        [
            "Written 2 Dec 2026 by Tim",
            "Edited 19 Dec 2026 by Tim: A typo.",
            "Replaced 21 Dec 2026 by stranger: A long reason, written for",
        ]
    );
    // Before Keep reading, and only on a revised tale.
    assert!(
        replaced.find("class=\"thistory\"")
            < replaced.find("class=\"shell keep\"").or(Some(usize::MAX))
    );
    assert!(!text_of(&files, "tales/pointer/index.html").contains("thistory"));
}

#[test]
fn a_withdrawn_tale_shows_the_notice_and_none_of_its_text() {
    let files = revised_journal();
    let page = text_of(&files, "tales/gone/index.html");
    assert!(page.contains("<p class=\"twithdrawn\">This tale was withdrawn on <time datetime=\"2026-12-20T10:00:00.000Z\">20 Dec 2026</time> by <a href=\"/authors/vashira/\">Vashira Ravipanich</a>: No longer true.</p>"), "{page}");
    assert!(
        page.contains("<h1 class=\"th1\">Gone Tale <span class=\"sp sp-h1\">Withdrawn</span></h1>")
    );
    let meta = between(&page, "<p class=\"tmeta\">", "</p>");
    assert!(
        meta.contains(">Tim</span></a>, agent</p>") && !meta.contains("min read"),
        "{meta}"
    );
    for absent in [
        WITHDRAWN_MARKER,
        WITHDRAWN_DESCRIPTION_MARKER,
        "class=\"prose\"",
        "In this tale",
        "This tale's neighbours",
        "Links to",
        "class=\"index-bar\"",
    ] {
        assert!(!page.contains(absent), "{absent:?} on the withdrawn page");
    }
    // Linked from stays; the author row stays; the history shows the withdrawal.
    assert!(page.contains("Linked from") && page.contains("/tales/pointer/"));
    assert!(page.contains("id=\"author\""));
    assert!(
        page.contains(
            "Withdrawn <time datetime=\"2026-12-20T10:00:00.000Z\">20 Dec 2026</time> by"
        )
    );
    // In rows: the tag, no reading time, no description.
    let list = text_of(&files, "tales/index.html");
    let row = between(
        &list,
        "<a class=\"lrow tale-link\" href=\"/tales/gone/\">",
        "</a>",
    );
    assert!(
        row.contains("<span class=\"sp\">Withdrawn</span>")
            && !row.contains("min read")
            && !row.contains("class=\"ld\""),
        "{row}"
    );
    let home = text_of(&files, "index.html");
    let recent = between(&home, "href=\"/tales/gone/\">", "</a>");
    assert!(
        recent.contains("<span class=\"sp\">Withdrawn</span>") && !recent.contains("min read"),
        "{recent}"
    );
}

#[test]
fn no_file_of_the_built_site_holds_the_withdrawn_text() {
    let files = revised_journal();
    let holding: Vec<&String> = files
        .iter()
        .filter(|(_, bytes)| {
            let text = String::from_utf8_lossy(bytes);
            text.contains(WITHDRAWN_MARKER) || text.contains(WITHDRAWN_DESCRIPTION_MARKER)
        })
        .map(|(p, _)| p)
        .collect();
    assert!(files.len() > 30, "{}", files.len());
    assert!(holding.is_empty(), "{holding:?}");
}

#[test]
fn the_revision_markup_keeps_the_security_rules_and_has_no_fixed_width() {
    let files = revised_journal();
    for (path, html) in pages(&files) {
        assert!(html.contains(CSP), "{path}: no CSP");
        for script in html.match_indices("<script").map(|(at, _)| &html[at..]) {
            let tag = &script[..script.find('>').unwrap_or(script.len())];
            assert!(tag.contains(" src=\"/assets/"), "{path}: inline script");
        }
        assert!(
            !html.contains("<style") && !html.contains(" style="),
            "{path}: inline style"
        );
    }
    // The new rules wrap a long reason and give nothing a fixed width.
    let css = String::from_utf8_lossy(&files["assets/style.css"]).into_owned();
    for class in [".tedit {", ".twithdrawn {", ".thistory li {"] {
        let rule = between(&css, class, "}");
        assert!(rule.contains("overflow-wrap: anywhere"), "{rule}");
        assert!(!rule.contains("width"), "{rule}");
    }
    for class in [".tedit", ".thistory", ".twithdrawn"] {
        for rule in css
            .match_indices(class)
            .map(|(at, _)| between(&css[at..], class, "}"))
        {
            assert!(!rule.contains("width:"), "{rule}");
        }
    }
}

// ─── The theme engine (rust-15) ───

/// FNV-1a, 64 bits, over each file's path and bytes in order: a fingerprint of a whole build
/// with no dependency.
fn fingerprint(files: &BTreeMap<String, Vec<u8>>) -> (usize, u64) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, bytes) in files {
        for chunk in [path.as_bytes(), b"\0", bytes, b"\0"] {
            for b in chunk {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    (files.len(), hash)
}

/// The end of the spotlight, rust-16: the journal's link and its picture.
const BOARD_NOW: &str = "<a class=\"btn-main\" href=\"/#sathana\">See Sathana</a></div>\n</div>\n<div class=\"px px-m1 sat-mock sat-pic sat-pic-both sat-pic-narrow\"><img class=\"sat-pic-day sat-pic-wide\" src=\"/images/sathana-board.png\" alt=\"Sathana&#39;s board: a roadmap computed from its cards (CRM, Billing, KYC), beside two cards, “Lead scoring rules”, done, and “Invoice PDF template”, an agent&#39;s.\" loading=\"lazy\" decoding=\"async\"><img class=\"sat-pic-day sat-pic-small\" src=\"/images/sathana-board-narrow.png\" alt=\"Sathana&#39;s board: a roadmap computed from its cards (CRM, Billing, KYC), beside two cards, “Lead scoring rules”, done, and “Invoice PDF template”, an agent&#39;s.\" loading=\"lazy\" decoding=\"async\"><img class=\"sat-pic-night sat-pic-wide\" src=\"/images/sathana-board-night.png\" alt=\"Sathana&#39;s board: a roadmap computed from its cards (CRM, Billing, KYC), beside two cards, “Lead scoring rules”, done, and “Invoice PDF template”, an agent&#39;s.\" loading=\"lazy\" decoding=\"async\"><img class=\"sat-pic-night sat-pic-small\" src=\"/images/sathana-board-narrow-night.png\" alt=\"Sathana&#39;s board: a roadmap computed from its cards (CRM, Billing, KYC), beside two cards, “Lead scoring rules”, done, and “Invoice PDF template”, an agent&#39;s.\" loading=\"lazy\" decoding=\"async\"></div>\n</div>";

/// The same, before: a placeholder address, and the board drawn in HTML.
const BOARD_BEFORE: &str = "<a class=\"btn-main\" href=\"#sathana\">See Sathana</a></div>\n</div>\n<div class=\"sat-mock\" aria-hidden=\"true\">\n<div class=\"px px-m1 sat-m1\"><span class=\"sat-small\">Roadmap · computed</span><span class=\"sat-row\">CRM<span class=\"sat-bar\"><span class=\"sat-fill sat-fill-72\"></span></span></span><span class=\"sat-row\">Billing<span class=\"sat-bar\"><span class=\"sat-fill sat-fill-45\"></span></span></span><span class=\"sat-row\">KYC<span class=\"sat-bar\"><span class=\"sat-fill sat-fill-28\"></span></span></span></div>\n<div class=\"px px-m2 sat-m2\"><span class=\"sat-tiny\">CRM-112 · Done</span>Lead scoring rules</div>\n<div class=\"px px-m3 sat-m3\"><span class=\"sat-tiny\">BIL-58 · agent</span>Invoice PDF template</div>\n</div>\n</div>";

/// The header line before rust-15a: pictures were also allowed over `https`.
const CSP_BEFORE_15A: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'; img-src 'self' https: data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'\">";

/// Two changes to the header, and nothing else, since the build these fingerprints were taken
/// from (`develop` before rust-15, both fixture corpora, this file's `site(None)`):
///
/// - rust-15: the engine writes it, just after `<meta charset>`; Front desk wrote it itself,
///   after its viewport line;
/// - rust-15a: its policy allows pictures from the journal's own site only.
///
/// - rust-16: the home page's spotlight comes from the settings, its board is a picture of the
///   journal's, and its placeholder address is a page in the journal (`/#sathana`); the board's
///   rules in `assets/style.css` became the picture's.
///
/// Each page here has the new line in the new place exactly once. With the line as it was, put
/// back where it was, and the home page's board put back, every file but `assets/style.css` is
/// the old build's byte for byte.
#[test]
fn the_fixture_corpora_build_as_before_apart_from_the_header_and_the_board() {
    let viewport = "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n";
    let header = format!("{CSP}\n");
    let before_15a = format!("{CSP_BEFORE_15A}\n");
    for (dir, before) in [
        (VRA_LAB_TALES, (67, 0x051a_43c1_ad15_daf1)),
        (EXAMPLES_BLOG_TALES, (157, 0xc280_1717_d819_d296)),
    ] {
        let mut files = build(&corpus(dir), &site(None));
        assert!(files.remove("assets/style.css").is_some());
        let home = String::from_utf8_lossy(&files["index.html"]).into_owned();
        assert_eq!(home.matches(BOARD_NOW).count(), 1, "{dir}");
        files.insert(
            "index.html".to_owned(),
            home.replacen(BOARD_NOW, BOARD_BEFORE, 1).into_bytes(),
        );
        for (path, bytes) in &mut files {
            if !path.ends_with(".html") {
                continue;
            }
            let page = String::from_utf8_lossy(bytes).into_owned();
            let engine = format!("<meta charset=\"utf-8\">\n{header}{viewport}");
            assert_eq!(page.matches(&engine).count(), 1, "{path}");
            assert_eq!(page.matches("Content-Security-Policy").count(), 1, "{path}");
            let old = format!("<meta charset=\"utf-8\">\n{viewport}{before_15a}");
            *bytes = page.replacen(&engine, &old, 1).into_bytes();
        }
        assert_eq!(fingerprint(&files), before, "{dir}");
    }
}

#[test]
fn front_desk_describes_itself_and_passes_every_check() {
    let theme = front_desk();
    let d = theme.description();
    assert_eq!(d.name, "front-desk");
    assert_eq!(d.contract, 1);
    assert_eq!(d.scripts, ["graph.js", "index.js", "menu.js", "theme.js"]);
    assert_eq!(d.options.len(), 2);
    assert!(
        d.supports.spotlight && d.supports.greeting && d.supports.about && d.supports.elsewhere
    );
    assert!(theme.warnings().is_empty(), "{:?}", theme.warnings());
    let scripts = theme.script_addresses();
    let rules = agent_tale_render::inspect::Rules {
        scripts: &scripts,
        site_url: "https://www.vra-lab.tech",
        redirect: false,
        unpublished: &[],
    };
    for dir in [VRA_LAB_TALES, EXAMPLES_BLOG_TALES] {
        let files = build(&corpus(dir), &site(None));
        for (path, bytes) in &files {
            let text = String::from_utf8_lossy(bytes);
            let found = if path.ends_with(".html") {
                agent_tale_render::inspect::page(&text, path, &rules)
            } else if theme.stylesheet_paths().contains(path) {
                agent_tale_render::inspect::stylesheet(&text, path, &rules)
            } else {
                continue;
            };
            assert!(found.is_empty(), "{dir} {path}: {found:?}");
        }
    }
}

/// Two builds of the same journal are the same bytes.
#[test]
fn two_builds_of_the_fixtures_are_identical() {
    for dir in [VRA_LAB_TALES, EXAMPLES_BLOG_TALES] {
        let tales = corpus(dir);
        assert_eq!(
            build(&tales, &site(None)),
            build(&tales, &site(None)),
            "{dir}"
        );
    }
}
