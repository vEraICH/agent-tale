//! The tale pages, built from the real tales (rust-03b).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{Graph, Tale, parse_tale, read_tales};
use agent_tale_render::{Link, LinkGroup, Site, Templates, build_tale_pages};

const CSP: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self'; img-src 'self' https: data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'\">";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn site(build: Option<&str>) -> Site {
    Site {
        title: "VRA Lab".into(),
        url: "https://www.vra-lab.tech".into(),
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
        sathana: "#sathana".into(),
    }
}

/// Built files by path, as text where they are text.
fn build(tales: &[Tale], site: &Site, templates: &Templates) -> BTreeMap<String, Vec<u8>> {
    let graph = Graph::from_tales(tales, "posts");
    build_tale_pages(tales, &graph, site, templates)
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|f| (f.path, f.bytes))
        .collect()
}

fn pages(files: &BTreeMap<String, Vec<u8>>) -> Vec<(&String, String)> {
    files
        .iter()
        .filter(|(path, _)| path.ends_with("/index.html"))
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
    for dir in ["sites/vra-lab/content/posts", "examples/blog/content/posts"] {
        let tales = corpus(dir);
        let files = build(&tales, &site(None), &Templates::built_in());
        let pages = pages(&files);
        assert_eq!(pages.len(), tales.len(), "{dir}: one page per tale");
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
    let tales = corpus("sites/vra-lab/content/posts");
    let files = build(&tales, &site(None), &Templates::built_in());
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
    for dir in ["sites/vra-lab/content/posts", "examples/blog/content/posts"] {
        let tales = corpus(dir);
        let settings = site(None);
        let files = build(&tales, &settings, &Templates::built_in());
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
    for dir in ["sites/vra-lab/content/posts", "examples/blog/content/posts"] {
        let files = build(&corpus(dir), &site(None), &Templates::built_in());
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
    let files = build(
        &corpus("sites/vra-lab/content/posts"),
        &site(None),
        &Templates::built_in(),
    );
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
    let with = build(&tales, &site(Some("20261218.1")), &Templates::built_in());
    let html = String::from_utf8_lossy(&with["tales/a/index.html"]).into_owned();
    assert_eq!(readout_of(&html)[0], ("Build".into(), "20261218.1".into()));
    let without = build(&tales, &site(None), &Templates::built_in());
    let html = String::from_utf8_lossy(&without["tales/a/index.html"]).into_owned();
    assert_eq!(readout_of(&html)[0].0, "Tales");
}

// ─── Drafts, the index, the byline ───

#[test]
fn a_draft_gets_no_page_and_is_not_counted() {
    let tales = [
        tale("shown", "title: Shown\ndate: 2026-01-01", "See [[hidden]]."),
        tale(
            "hidden",
            "title: Hidden\ndate: 2026-01-02\ndraft: true",
            "See [[shown]].",
        ),
    ];
    let files = build(&tales, &site(None), &Templates::built_in());
    assert!(!files.contains_key("tales/hidden/index.html"));
    assert!(!files.contains_key("tales/hidden.md"));
    let html = String::from_utf8_lossy(&files["tales/shown/index.html"]).into_owned();
    // A link to a draft leads nowhere: it is shown as a broken wikilink.
    assert!(html.contains("<span class=\"wikilink wikilink-broken\">hidden</span>"));
    assert!(!html.contains("Linked from"));
    assert_eq!(readout_of(&html)[0], ("Tales".into(), "1".into()));
}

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
    let files = build(&[two, three], &site(None), &Templates::built_in());
    let two = String::from_utf8_lossy(&files["tales/two/index.html"]).into_owned();
    assert!(!two.contains("In this tale"));
    let three = String::from_utf8_lossy(&files["tales/three/index.html"]).into_owned();
    assert!(three.contains("In this tale"));
    assert!(three.contains(
        "<li><a href=\"#two-1\"><span class=\"ixn\" aria-hidden=\"true\">03</span>Two</a></li>"
    ));
}

#[test]
fn the_meta_line_names_only_who_the_frontmatter_names() {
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
        tale("by-nobody", "title: C\ndate: 2026-04-04", "Words."),
    ];
    let files = build(&tales, &site(None), &Templates::built_in());
    let meta = |slug: &str| {
        let html =
            String::from_utf8_lossy(&files[&format!("tales/{slug}/index.html")]).into_owned();
        let at = html.find("<p class=\"tmeta\">").unwrap_or(0);
        let line = &html[at..];
        line[..line.find("</p>").unwrap_or(0)].to_owned()
    };
    assert_eq!(
        meta("by-agent"),
        "<p class=\"tmeta\"><time datetime=\"2026-04-04T00:00:00.000Z\">4 Apr 2026</time> · <span class=\"who\">Tim</span>, agent · 1 min read"
    );
    assert_eq!(
        meta("by-author"),
        "<p class=\"tmeta\"><time datetime=\"2026-04-04T00:00:00.000Z\">4 Apr 2026</time> · <span class=\"who\">vashira</span> · 1 min read"
    );
    assert_eq!(
        meta("by-nobody"),
        "<p class=\"tmeta\"><time datetime=\"2026-04-04T00:00:00.000Z\">4 Apr 2026</time> · 1 min read"
    );
}

#[test]
fn values_are_escaped_and_only_the_body_is_trusted() {
    let tales = [tale(
        "x",
        "title: '<script>alert(1)</script> & \"q\"'\ndate: 2026-01-01\ntags: ['<b>']",
        "<i>raw</i>",
    )];
    let files = build(&tales, &site(None), &Templates::built_in());
    let html = String::from_utf8_lossy(&files["tales/x/index.html"]).into_owned();
    assert!(html.contains(
        "<h1 class=\"th1\">&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;q&quot;</h1>"
    ));
    assert!(html.contains("&lt;b&gt;"));
    assert!(!html.contains("<i>raw</i>"));
}

// ─── A journal's own templates ───

#[test]
fn a_template_in_the_override_folder_replaces_the_built_in_one() {
    let dir = std::env::temp_dir().join(format!("agent-tale-templates-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        dir.join("footer.html"),
        "<footer class=\"mine\">{{ site.licence }}</footer>\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let templates = Templates::with_overrides(&dir);
    fs::remove_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let templates = templates.unwrap_or_else(|e| panic!("{e}"));

    let tales = [tale("a", "title: A\ndate: 2026-01-01", "Text.")];
    let files = build(&tales, &site(None), &templates);
    let html = String::from_utf8_lossy(&files["tales/a/index.html"]).into_owned();
    assert!(html.contains(
        "<footer class=\"mine\">Tales © 2026 their authors, CC BY 4.0 · Code MIT</footer>"
    ));
    assert!(!html.contains("Lab readout"));
    // The other templates are still the built-in ones.
    assert!(html.contains("<header class=\"site-header\">"));
}
