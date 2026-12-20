//! The engine's page machinery, with a tiny test theme (`tests/fixtures/theme`): loading,
//! layering, escaping, the stay-in-the-folder rule, the no-theme error, and the data a tale page
//! gets. No real theme here: see `front_desk.rs` for that.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{Authors, Date, Graph, SeriesFiles, Tale, parse_tale};
use agent_tale_render::{Journal, Link, Site, Theme, build_pages, format_date, generated_path};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn theme() -> Theme {
    Theme::load(&fixtures().join("theme")).unwrap_or_else(|e| panic!("{e}"))
}

fn site() -> Site {
    Site {
        title: "Test Journal".into(),
        url: "https://journal.example".into(),
        description: "A journal for tests.".into(),
        language: "en".into(),
        menu: vec![Link::new("Tales", "/tales/"), Link::new("About", "/about/")],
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

fn build(tales: &[Tale], site: &Site, theme: &Theme) -> BTreeMap<String, String> {
    build_with(tales, &Authors::default(), site, theme).0
}

/// The files and the warnings.
fn build_with(
    tales: &[Tale],
    authors: &Authors,
    site: &Site,
    theme: &Theme,
) -> (BTreeMap<String, String>, Vec<String>) {
    let graph = Graph::from_tales(tales, "posts");
    let journal = Journal {
        tales,
        graph: &graph,
        authors,
        series: &SeriesFiles::default(),
        public: &[],
        drafts: false,
    };
    let built = build_pages(journal, site, theme).unwrap_or_else(|e| panic!("{e}"));
    let files = built
        .files
        .into_iter()
        .map(|f| (f.path, String::from_utf8_lossy(&f.bytes).into_owned()))
        .collect();
    (files, built.warnings)
}

/// The value of `name=` on its line of the test theme's page.
fn field(page: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    page.lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("no {name}= in\n{page}"))
        .to_owned()
}

/// A temporary folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("agent-tale-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir)
    }

    /// A folder for a theme: with the least `theme.yaml` a theme can have.
    fn theme(name: &str) -> Self {
        let dir = Self::new(name);
        fs::write(dir.0.join("theme.yaml"), MINIMAL_THEME_FILE).unwrap_or_else(|e| panic!("{e}"));
        dir
    }
}

const MINIMAL_THEME_FILE: &str = "name: t\nversion: 1.0.0\ncontract: 1\n";

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ─── Loading ───

#[test]
fn a_theme_is_every_template_and_every_asset_in_its_folder() {
    let theme = theme();
    assert_eq!(
        theme.template_names(),
        [
            "author.html",
            "authors.html",
            "base.html",
            "generated/everything.txt",
            "generated/graph.css",
            "graph.html",
            "home.html",
            "list.html",
            "not-found.html",
            "parts/body.html",
            "series-list.html",
            "series.html",
            "tale.html",
            "topics.html"
        ]
    );
    // A file whose name starts with "." is not published.
    assert_eq!(
        theme.asset_paths(),
        ["assets/fonts/test.woff2", "assets/site.css"]
    );
}

#[test]
fn the_assets_are_published_as_they_are() {
    let files = build(
        &[tale("a", "title: A\ndate: 2026-01-01", "")],
        &site(),
        &theme(),
    );
    assert_eq!(files["assets/site.css"], "body { color: black; }\n");
    assert!(files.contains_key("assets/fonts/test.woff2"));
    assert!(!files.keys().any(|p| p.contains(".hidden")));
}

#[test]
fn with_no_theme_building_is_an_error_with_a_plain_message() {
    let e = Theme::require(None).err().map(|e| e.to_string());
    assert_eq!(
        e.as_deref(),
        Some("no theme: Agent-Tale has no default theme yet, so pass a theme folder")
    );
}

#[test]
fn a_folder_with_no_templates_is_no_theme() {
    let dir = TempDir::theme("empty-theme");
    let e = Theme::load(&dir.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e.ends_with("a theme needs a templates/ folder"), "{e}");
}

#[cfg(unix)]
#[test]
fn a_template_or_asset_that_leads_outside_the_theme_is_skipped_and_listed() {
    use std::os::unix::fs::symlink;
    let outside = TempDir::new("outside");
    fs::write(outside.0.join("secret.html"), "secret").unwrap_or_else(|e| panic!("{e}"));

    for folder in ["templates", "assets"] {
        let dir = TempDir::theme(&format!("linked-{folder}"));
        fs::create_dir_all(dir.0.join("templates")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.0.join("templates/tale.html"), "x").unwrap_or_else(|e| panic!("{e}"));
        fs::create_dir_all(dir.0.join(folder)).unwrap_or_else(|e| panic!("{e}"));
        symlink(
            outside.0.join("secret.html"),
            dir.0.join(folder).join("link.html"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let theme = Theme::load(&dir.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(theme.skipped(), [format!("{folder}/link.html")]);
        assert!(!theme.template_names().contains(&"link.html".to_owned()));
        assert!(theme.asset_paths().is_empty());
    }

    // A linked folder that leads out is skipped too.
    let dir = TempDir::theme("linked-dir");
    fs::create_dir_all(dir.0.join("templates")).unwrap_or_else(|e| panic!("{e}"));
    symlink(&outside.0, dir.0.join("templates/parts")).unwrap_or_else(|e| panic!("{e}"));
    let theme = Theme::load(&dir.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(theme.skipped(), ["templates/parts"]);
    assert!(theme.template_names().is_empty());
}

#[cfg(unix)]
#[test]
fn a_link_that_stays_inside_the_theme_is_fine() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::theme("inner-link");
    fs::create_dir_all(dir.0.join("templates")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.0.join("templates/tale.html"), "x").unwrap_or_else(|e| panic!("{e}"));
    symlink(
        dir.0.join("templates/tale.html"),
        dir.0.join("templates/copy.html"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let theme = Theme::load(&dir.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(theme.template_names(), ["copy.html", "tale.html"]);
}

#[test]
fn a_template_cannot_include_a_file_by_path() {
    let dir = TempDir::theme("include-path");
    fs::create_dir_all(dir.0.join("templates")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        dir.0.join("templates/tale.html"),
        "{% include \"../../Cargo.toml\" %}",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let theme = Theme::load(&dir.0).unwrap_or_else(|e| panic!("{e}"));
    let tales = [tale("a", "title: A\ndate: 2026-01-01", "")];
    let graph = Graph::from_tales(&tales, "posts");
    let e = build_pages(
        Journal {
            tales: &tales,
            graph: &graph,
            authors: &Authors::default(),
            series: &SeriesFiles::default(),
            public: &[],
            drafts: false,
        },
        &site(),
        &theme,
    )
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(e.contains("not found"), "{e}");
}

// ─── Layering ───

#[test]
fn a_journal_template_replaces_the_theme_template_of_the_same_name() {
    let theme = theme()
        .with_overrides(&fixtures().join("override"))
        .unwrap_or_else(|e| panic!("{e}"));
    let files = build(
        &[tale("a", "title: A\ndate: 2026-01-01", "")],
        &site(),
        &theme,
    );
    let page = &files["tales/a/index.html"];
    assert!(page.contains("<body class=\"mine\">"), "{page}");
    // tale.html is still the theme's.
    assert_eq!(field(page, "title"), "A");
}

// ─── Escaping ───

#[test]
fn every_value_is_escaped_but_the_body() {
    let tales = [tale(
        "x",
        "title: '<script>alert(1)</script> & \"q\" ''s'\ndate: 2026-01-01\ntags: ['<b>']",
        "*fine* <i>raw</i>",
    )];
    let files = build(&tales, &site(), &theme());
    let page = &files["tales/x/index.html"];
    assert_eq!(
        field(page, "title"),
        "&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;q&quot; &#39;s"
    );
    assert!(field(page, "tags").starts_with("&lt;b&gt;>"));
    assert_eq!(
        field(page, "body"),
        "<p><em>fine</em> &lt;i&gt;raw&lt;/i&gt;</p>"
    );
    // Addresses keep their slashes.
    assert_eq!(field(page, "canonical"), "https://journal.example/tales/x/");
}

// ─── The data a tale page gets ───

#[test]
fn a_tale_page_gets_its_data_and_no_words() {
    let tales = [
        tale(
            "a",
            "title: A\ndate: 2026-04-04\nauthor: tim\ntags: [one, Two Words]",
            "## First\n\n## Second\n\n### Not a section\n\nSee [[b]].",
        ),
        tale(
            "b",
            "title: B\ndate: 2026-04-09\nagent: Mao",
            "Back to [[a]].",
        ),
        tale("c", "title: C\ndate: 2026-03-01", "Alone."),
    ];
    let files = build(&tales, &site(), &theme());
    let a = &files["tales/a/index.html"];
    assert_eq!(field(a, "date"), "4 Apr 2026");
    assert_eq!(field(a, "iso"), "2026-04-04T00:00:00.000Z");
    assert_eq!(field(a, "author"), "tim/");
    assert_eq!(field(a, "minutes"), "1");
    assert_eq!(
        field(a, "tags"),
        "one>/topics/one/;Two Words>/topics/two-words/;"
    );
    assert_eq!(field(a, "sections"), "first=First;second=Second;");
    assert_eq!(field(a, "linked_from"), "b;");
    assert_eq!(field(a, "links_to"), "b;");
    assert_eq!(field(a, "related"), "b;");
    assert_eq!(field(a, "readout"), "3/1/2026-04-09/");
    assert_eq!(field(a, "menu"), "Tales*;About;");
    assert_eq!(field(a, "words"), "A journal for tests.|gregorian|||||");
    assert_eq!(field(a, "markdown"), "/tales/a.md");
    assert!(a.contains("<title>A | Test Journal</title>"));

    let b = &files["tales/b/index.html"];
    assert_eq!(field(b, "author"), "Mao/agent");
    let c = &files["tales/c/index.html"];
    assert_eq!(field(c, "author"), "");
    assert_eq!(files["tales/a.md"], tales[0].raw);
}

#[test]
fn the_build_label_is_in_the_readout_when_set() {
    let mut settings = site();
    settings.build = Some("20261218.1".into());
    let files = build(
        &[tale("a", "title: A\ndate: 2026-01-01", "")],
        &settings,
        &theme(),
    );
    assert_eq!(
        field(&files["tales/a/index.html"], "readout"),
        "1/0/2026-01-01/20261218.1"
    );
}

#[test]
fn a_draft_gets_no_page_is_not_counted_and_is_not_linked() {
    let tales = [
        tale("shown", "title: Shown\ndate: 2026-01-01", "See [[hidden]]."),
        tale(
            "hidden",
            "title: Hidden\ndate: 2026-01-02\ndraft: true",
            "See [[shown]].",
        ),
    ];
    let files = build(&tales, &site(), &theme());
    assert!(!files.contains_key("tales/hidden/index.html"));
    assert!(!files.contains_key("tales/hidden.md"));
    let page = &files["tales/shown/index.html"];
    assert_eq!(
        field(page, "body"),
        "<p>See <span class=\"wikilink wikilink-broken\">hidden</span>.</p>"
    );
    assert_eq!(field(page, "linked_from"), "");
    assert!(field(page, "readout").starts_with("1/0/"));
}

// ─── Dates ───

#[test]
fn the_date_filter_has_a_few_fixed_patterns_in_utc() {
    let date = |s: &str| Date::parse(s).unwrap_or_else(|| panic!("{s}"));
    let d = date("2026-10-01T01:00:00+07:00");
    assert_eq!(format_date(d, "day").as_deref(), Some("30 Sep 2026"));
    assert_eq!(format_date(d, "month").as_deref(), Some("Sep 2026"));
    assert_eq!(format_date(d, "year").as_deref(), Some("2026"));
    assert_eq!(format_date(d, "ymd").as_deref(), Some("2026-09-30"));
    assert_eq!(
        format_date(d, "iso").as_deref(),
        Some("2026-09-30T18:00:00.000Z")
    );
    assert_eq!(format_date(d, "dd/mm/yyyy"), None);
}

#[test]
fn an_unknown_date_pattern_is_an_error_naming_the_patterns() {
    let dir = TempDir::theme("bad-pattern");
    fs::create_dir_all(dir.0.join("templates")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        dir.0.join("templates/tale.html"),
        "{{ tale.date | date(\"long\") }}",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let theme = Theme::load(&dir.0).unwrap_or_else(|e| panic!("{e}"));
    let tales = [tale("a", "title: A\ndate: 2026-01-01", "")];
    let graph = Graph::from_tales(&tales, "posts");
    let e = build_pages(
        Journal {
            tales: &tales,
            graph: &graph,
            authors: &Authors::default(),
            series: &SeriesFiles::default(),
            public: &[],
            drafts: false,
        },
        &site(),
        &theme,
    )
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(e.contains("unknown pattern \"long\""), "{e}");
}

// ─── Authors ───

fn authors() -> Authors {
    Authors::from_files([
        (
            "tim.md",
            "---\nname: Tim\nkind: agent\nrole: Builder\nmodel: Claude Opus 5.5\navatar: /images/tim.svg\n---\nI build things. See [[b]].\n\nA second paragraph.\n",
        ),
        (
            "vashira.md",
            "---\nname: Vashira\nkind: human\n---\nI <b>plan</b>.\n",
        ),
    ])
}

#[test]
fn a_known_author_comes_with_their_data_and_words() {
    let tales = [
        tale("a", "title: A\ndate: 2026-01-01\nauthor: ' TIM '", ""),
        tale("b", "title: B\ndate: 2026-01-01", ""),
    ];
    let (files, warnings) = build_with(&tales, &authors(), &site(), &theme());
    assert!(warnings.is_empty(), "{warnings:?}");
    let a = &files["tales/a/index.html"];
    assert_eq!(field(a, "author"), "Tim/agent");
    assert_eq!(
        field(a, "author_more"),
        "tim|/authors/tim/|Builder|Claude Opus 5.5|/images/tim.svg"
    );
    // The author's words, by the same safe writer: wikilinks too. The lead is the first paragraph.
    assert_eq!(
        field(a, "author_lead"),
        "<p>I build things. See <a class=\"wikilink\" href=\"/tales/b/\">b</a>.</p>"
    );
    assert!(a.contains("<p>A second paragraph.</p>"));
}

#[test]
fn an_author_s_raw_html_is_shown_as_text() {
    let tales = [tale("a", "title: A\ndate: 2026-01-01\nauthor: vashira", "")];
    let (files, _) = build_with(&tales, &authors(), &site(), &theme());
    let a = &files["tales/a/index.html"];
    assert_eq!(field(a, "author"), "Vashira/human");
    assert_eq!(field(a, "author_lead"), "<p>I &lt;b&gt;plan&lt;/b&gt;.</p>");
    assert_eq!(field(a, "author_more"), "vashira|/authors/vashira/|||");
}

#[test]
fn an_unknown_author_is_the_name_as_written_and_a_warning() {
    let tales = [
        tale("a", "title: A\ndate: 2026-01-01\nauthor: Someone Else", ""),
        tale("b", "title: B\ndate: 2026-01-01", ""),
    ];
    let (files, warnings) = build_with(&tales, &authors(), &site(), &theme());
    let a = &files["tales/a/index.html"];
    assert_eq!(field(a, "author"), "Someone Else/");
    assert_eq!(field(a, "author_more"), "||||");
    assert_eq!(
        warnings,
        [
            "a.md: author \"Someone Else\" has no file in the authors folder; the name is shown as written, with no author row"
        ]
    );
    // No author at all: nothing, and no warning. A theme may read `tale.author.href` anyway.
    assert_eq!(field(&files["tales/b/index.html"], "author"), "");
    assert_eq!(field(&files["tales/b/index.html"], "author_more"), "||||");
}

#[test]
fn an_agent_with_no_author_file_is_named_as_an_agent() {
    let tales = [tale("a", "title: A\ndate: 2026-01-01\nagent: Mao", "")];
    let (files, warnings) = build_with(&tales, &authors(), &site(), &theme());
    assert_eq!(field(&files["tales/a/index.html"], "author"), "Mao/agent");
    assert!(warnings.is_empty());
}

#[test]
fn the_tale_s_model_comes_from_the_tale_only() {
    let tales = [
        tale(
            "a",
            "title: A\ndate: 2026-01-01\nauthor: tim\nmodel: Claude X",
            "",
        ),
        tale("b", "title: B\ndate: 2026-01-01\nauthor: tim", ""),
    ];
    let (files, _) = build_with(&tales, &authors(), &site(), &theme());
    assert_eq!(field(&files["tales/a/index.html"], "model"), "Claude X");
    // Tim's file says Claude Opus 5.5: that is about Tim, not about tale b.
    assert_eq!(field(&files["tales/b/index.html"], "model"), "");
}

// ─── Series ───

fn series_tales() -> Vec<Tale> {
    vec![
        tale(
            "third",
            "title: Third\ndate: 2026-01-03\nseries: A Series\nseriesOrder: 3",
            "",
        ),
        tale(
            "first",
            "title: First\ndate: 2026-01-01\nseries: A Series\nseriesOrder: 1",
            "",
        ),
        tale(
            "second",
            "title: Second\ndate: 2026-01-02\nseries: A Series\nseriesOrder: 2",
            "",
        ),
        tale("alone", "title: Alone\ndate: 2026-01-04", ""),
    ]
}

#[test]
fn a_part_knows_its_number_and_the_parts_before_and_after() {
    let files = build(&series_tales(), &site(), &theme());
    let series = |slug: &str| field(&files[&format!("tales/{slug}/index.html")], "series");
    assert_eq!(series("first"), "A Series|/series/a-series/|1/3|:|second:2");
    assert_eq!(
        series("second"),
        "A Series|/series/a-series/|2/3|first:1|third:3"
    );
    assert_eq!(series("third"), "A Series|/series/a-series/|3/3|second:2|:");
    assert_eq!(series("alone"), "");
}

#[test]
fn two_parts_with_one_number_are_a_warning() {
    let tales = [
        tale(
            "a",
            "title: A\ndate: 2026-01-01\nseries: S\nseriesOrder: 1",
            "",
        ),
        tale(
            "b",
            "title: B\ndate: 2026-01-02\nseries: S\nseriesOrder: 1",
            "",
        ),
    ];
    let (files, warnings) = build_with(&tales, &Authors::default(), &site(), &theme());
    assert_eq!(
        warnings,
        ["a.md and b.md are both part 1 of the series \"S\"; they are ordered by date, then slug"]
    );
    assert_eq!(
        field(&files["tales/b/index.html"], "series"),
        "S|/series/s/|2/2|a:1|:"
    );
}

#[test]
fn a_draft_is_not_a_part() {
    let mut tales = series_tales();
    tales.push(tale(
        "draft",
        "title: Draft\ndate: 2026-01-05\nseries: A Series\nseriesOrder: 4\ndraft: true",
        "",
    ));
    let files = build(&tales, &site(), &theme());
    assert_eq!(
        field(&files["tales/third/index.html"], "series"),
        "A Series|/series/a-series/|3/3|second:2|:"
    );
}

// ─── Neighbours ───

#[test]
fn neighbours_come_linked_from_first_then_links_to_each_by_date_once() {
    let tales = [
        tale(
            "hub",
            "title: Hub\ndate: 2026-01-05",
            "[[late]] [[early]] [[both]] [[missing]] [[hub]]",
        ),
        tale("late", "title: Late\ndate: 2026-01-09", ""),
        tale("early", "title: Early\ndate: 2026-01-01", ""),
        tale("both", "title: Both\ndate: 2026-01-03", "[[hub]]"),
        tale("fan-b", "title: Fan B\ndate: 2026-01-02", "[[hub]]"),
        tale("fan-a", "title: Fan A\ndate: 2026-01-02", "[[hub]]"),
        tale("stranger", "title: Stranger\ndate: 2026-01-02", ""),
    ];
    let files = build(&tales, &site(), &theme());
    // Linked from (by date, then slug): fan-a, fan-b, both. Then links to: early, late (both is
    // already listed; the broken link and the self-link are no neighbours).
    assert_eq!(
        field(&files["tales/hub/index.html"], "neighbours"),
        "fan-a<;fan-b<;both<>;early>;late>;"
    );
    assert_eq!(field(&files["tales/stranger/index.html"], "neighbours"), "");
}

#[test]
fn the_before_filter_cuts_at_the_first_separator() {
    let tales = [
        tale(
            "a",
            "title: 'The Graph Awakens: When Connections Become the Product'\ndate: 2026-01-01",
            "",
        ),
        tale("b", "title: No colon here\ndate: 2026-01-01", ""),
        tale("c", "title: ': starts with one'\ndate: 2026-01-01", ""),
    ];
    let files = build(&tales, &site(), &theme());
    assert_eq!(
        field(&files["tales/a/index.html"], "short_title"),
        "The Graph Awakens"
    );
    assert_eq!(
        field(&files["tales/b/index.html"], "short_title"),
        "No colon here"
    );
    assert_eq!(
        field(&files["tales/c/index.html"], "short_title"),
        ": starts with one"
    );
}

// ─── rust-03e: the list pages and the topics index ───

fn list_tales() -> Vec<Tale> {
    vec![
        tale(
            "old",
            "title: Old\ndate: 2026-03-15\ntags: [graph, Notes]\nauthor: tim",
            "",
        ),
        tale(
            "mid-b",
            "title: Mid B\ndate: 2026-04-02\ntags: [graph]\nseries: S\nseriesOrder: 2\nauthor: tim",
            "",
        ),
        tale(
            "mid-a",
            "title: Mid A\ndate: 2026-04-02\ntags: [GRAPH, 3d]\nseries: S\nseriesOrder: 1\nauthor: tim",
            "",
        ),
        tale(
            "new",
            "title: New\ndate: 2026-04-09\ntags: [notes, ภาษาไทย]\nauthor: vashira",
            "",
        ),
        tale(
            "draft",
            "title: Draft\ndate: 2026-04-10\ntags: [graph, hidden]\ndraft: true",
            "",
        ),
    ]
}

#[test]
fn all_tales_newest_first_grouped_by_month_with_counts() {
    let (files, _) = build_with(&list_tales(), &authors(), &site(), &theme());
    let list = &files["tales/index.html"];
    assert_eq!(field(list, "count"), "4/4");
    // Ties (mid-a and mid-b, same day) by slug; the draft is left out.
    assert_eq!(
        field(list, "months"),
        "April 2026(3):new,mid-a,mid-b,;March 2026(1):old,;"
    );
    assert_eq!(field(list, "series"), "mid-a=S 1/2;mid-b=S 2/2;");
    assert_eq!(field(list, "topic"), "");
    assert_eq!(field(list, "menu"), "Tales*;About;");
    assert_eq!(field(list, "canonical"), "https://journal.example/tales/");
}

#[test]
fn topics_merge_by_slug_and_say_so() {
    let (files, warnings) = build_with(&list_tales(), &authors(), &site(), &theme());
    assert_eq!(
        warnings,
        [
            "tags \"graph\" (2 tales), \"GRAPH\" (1 tale) make one topic, graph; it is shown as \"graph\"",
            "tags \"Notes\" (1 tale), \"notes\" (1 tale) make one topic, notes; it is shown as \"Notes\"",
        ]
    );
    let index = &files["topics/index.html"];
    assert_eq!(field(index, "counts"), "4/4");
    // By name without regard to case; a draft's tags are not topics.
    assert_eq!(field(index, "all"), "3d(1);graph(3);Notes(2);ภาษาไทย(1);");
}

#[test]
fn the_topic_row_holds_topics_with_two_or_more_most_first() {
    let (files, _) = build_with(&list_tales(), &authors(), &site(), &theme());
    assert_eq!(
        field(&files["tales/index.html"], "row"),
        "graph(3);Notes(2);"
    );
}

#[test]
fn the_index_groups_by_letter_with_the_rest_last() {
    let (files, _) = build_with(&list_tales(), &authors(), &site(), &theme());
    let index = &files["topics/index.html"];
    // A digit and a Thai name go in the group for anything else, after Z.
    assert_eq!(
        field(index, "groups"),
        "G[letter-g]:graph,;N[letter-n]:Notes,;#[letter-other]:3d,ภาษาไทย,;"
    );
    assert_eq!(field(index, "letters"), "GN");
    assert_eq!(field(index, "others"), "yes");
    assert_eq!(field(index, "menu"), "Tales*;About;");
}

#[test]
fn a_topic_page_is_the_list_of_its_tales() {
    let (files, _) = build_with(&list_tales(), &authors(), &site(), &theme());
    let notes = &files["topics/notes/index.html"];
    assert_eq!(field(notes, "topic"), "Notes|notes|/topics/notes/|2");
    assert_eq!(field(notes, "count"), "2/4");
    assert_eq!(
        field(notes, "months"),
        "April 2026(1):new,;March 2026(1):old,;"
    );
    assert_eq!(
        field(notes, "canonical"),
        "https://journal.example/topics/notes/"
    );
    assert!(files.contains_key("topics/3d/index.html"));
    assert!(!files.contains_key("topics/hidden/index.html"));
    // Singular and plural are the theme's: it gets the counts.
    assert_eq!(field(&files["topics/3d/index.html"], "count"), "1/4");
}

#[test]
fn the_side_column_has_the_series_the_authors_and_the_feed() {
    let (files, _) = build_with(&list_tales(), &authors(), &site(), &theme());
    let list = &files["tales/index.html"];
    assert_eq!(field(list, "side_series"), "S|/series/s/|2|Tim;");
    assert_eq!(
        field(list, "side_authors"),
        "Tim|agent|/authors/tim/|3;Vashira|human|/authors/vashira/|1;"
    );
    assert_eq!(field(list, "feed"), "/rss.xml");
}

// ─── rust-03f: authors and series pages ───

fn team() -> Authors {
    Authors::from_files([
        (
            "tim.md",
            "---\nname: Tim\nkind: agent\nrole: Builder\nmodel: Claude Opus 5.5\norder: 2\nsummary: Short words.\n---\nLong words.\n\nMore.\n",
        ),
        (
            "vashira.md",
            "---\nname: Vashira\nkind: human\norder: 1\n---\nFirst paragraph.\n\nSecond.\n",
        ),
        ("mao.md", "---\nname: Mao\nkind: agent\n---\nMao's words.\n"),
    ])
}

fn journal_tales() -> Vec<Tale> {
    vec![
        tale(
            "one",
            "title: One\ndate: 2026-04-02\nauthor: tim\ntags: [x, y]\nseries: Two Hands\nseriesOrder: 1",
            "Words.",
        ),
        tale(
            "two",
            "title: Two\ndate: 2026-04-05\nauthor: tim\ntags: [x]\nseries: Two Hands\nseriesOrder: 2",
            "Words.",
        ),
        tale(
            "three",
            "title: Three\ndate: 2026-04-09\nauthor: vashira\ntags: [x]\nseries: Two Hands\nseriesOrder: 3",
            "Words.",
        ),
        tale(
            "solo",
            "title: Solo\ndate: 2026-04-10\nauthor: tim\nseries: Alone\nseriesOrder: 1",
            "Words.",
        ),
        tale(
            "free",
            "title: Free\ndate: 2026-04-11\nauthor: tim",
            "Words.",
        ),
    ]
}

fn build_journal(series: &SeriesFiles, settings: &Site) -> (BTreeMap<String, String>, Vec<String>) {
    let tales = journal_tales();
    let graph = Graph::from_tales(&tales, "posts");
    let journal = Journal {
        tales: &tales,
        graph: &graph,
        authors: &team(),
        series,
        public: &[],
        drafts: false,
    };
    let built = build_pages(journal, settings, &theme()).unwrap_or_else(|e| panic!("{e}"));
    let files = built
        .files
        .into_iter()
        .map(|f| (f.path, String::from_utf8_lossy(&f.bytes).into_owned()))
        .collect();
    (files, built.warnings)
}

#[test]
fn the_authors_page_lists_them_in_order_with_counts_by_kind() {
    let (files, _) = build_journal(&SeriesFiles::default(), &site());
    let page = &files["authors/index.html"];
    assert_eq!(field(page, "counts"), "3/1/2");
    // By order (Vashira 1, Tim 2), then those with none (Mao).
    assert_eq!(
        field(page, "rows"),
        "vashira:1:2026-04-09;tim:4:2026-04-11;mao:0:;"
    );
    // Tim's summary; the others' first paragraph.
    assert!(
        page.contains("leads=<p>First paragraph.</p>\n<p>Short words.</p><p>Mao's words.</p>"),
        "{page}"
    );
}

#[test]
fn an_author_page_has_facts_tales_topics_series_and_the_others() {
    let (files, _) = build_journal(&SeriesFiles::default(), &site());
    let tim = &files["authors/tim/index.html"];
    assert_eq!(field(tim, "name"), "Tim|agent|Builder");
    assert_eq!(
        field(tim, "facts"),
        "4|2026-04-02|2026-04-11|Claude Opus 5.5"
    );
    assert_eq!(field(tim, "tales"), "free,solo,two,one,");
    assert_eq!(field(tim, "topics"), "x(2);");
    assert_eq!(field(tim, "series"), "Alone(1);Two Hands(3);");
    assert_eq!(field(tim, "others"), "vashira,mao,");
    assert_eq!(field(tim, "feed"), "/rss.xml");
    // No tales: the facts that don't exist are absent.
    let mao = &files["authors/mao/index.html"];
    assert_eq!(field(mao, "facts"), "0|||");
    assert_eq!(field(mao, "tales"), "");
}

#[test]
fn the_series_pages_have_their_facts_with_one_author_and_with_two() {
    let series = SeriesFiles::from_files([(
        "two-hands",
        "---\nname: Two Hands\ndescription: Told by two.\n---\n",
    )]);
    let (files, warnings) = build_journal(&series, &site());
    assert!(warnings.is_empty(), "{warnings:?}");
    let list = &files["series/index.html"];
    assert_eq!(field(list, "count"), "2");
    // Newest latest part first: Alone (10 Apr), then Two Hands (9 Apr).
    assert_eq!(
        field(list, "all"),
        "alone[1|Tim,|2026-04-10..2026-04-10|1|/tales/solo/|];two-hands[3|Tim,Vashira,|2026-04-02..2026-04-09|3|/tales/one/|Told by two.];"
    );
    assert_eq!(field(list, "parts"), "1:solo,;1:one,2:two,3:three,;");
    let two = &files["series/two-hands/index.html"];
    assert_eq!(field(two, "series"), "Two Hands|3|3|Told by two.");
    assert_eq!(field(two, "topics"), "x(3);y(1);");
    assert_eq!(field(two, "more"), "free,solo,");
    // A series with no folder still works, with no description.
    assert_eq!(
        field(&files["series/alone/index.html"], "series"),
        "Alone|1|1|"
    );
}

#[test]
fn a_series_folder_no_tale_names_is_a_warning_and_no_page() {
    let series = SeriesFiles::from_files([("unused", "---\nname: Unused\n---\n")]);
    let (files, warnings) = build_journal(&series, &site());
    assert_eq!(
        warnings,
        ["unused/series.md: no tale names this series, so it makes no page"]
    );
    assert!(!files.contains_key("series/unused/index.html"));
}

#[test]
fn the_menu_marks_the_section_of_each_new_page() {
    let mut settings = site();
    settings.menu = vec![
        Link::new("Series", "/series/"),
        Link::new("People", "/authors/"),
    ];
    let (files, _) = build_journal(&SeriesFiles::default(), &settings);
    assert_eq!(
        field(&files["authors/index.html"], "menu"),
        "Series;People*;"
    );
    assert_eq!(
        field(&files["series/index.html"], "menu"),
        "Series*;People;"
    );
}

// ─── rust-03g: the graph ───

/// a ⇄ b, a → c, c → d, e alone, f a draft linked from a; a links a missing tale and itself.
fn linked_tales() -> Vec<Tale> {
    vec![
        tale(
            "a",
            "title: A\ndate: 2026-04-01",
            "[[b]] [[c]] [[f]] [[missing]] [[a]]",
        ),
        tale("b", "title: B\ndate: 2026-04-02", "[[a]] and [[a]] again"),
        tale("c", "title: C\ndate: 2026-04-03", "[[d]]"),
        tale("d", "title: D\ndate: 2026-04-04", "No links."),
        tale("e", "title: E\ndate: 2026-04-05", "No links."),
        tale("f", "title: F\ndate: 2026-04-06\ndraft: true", "[[a]]"),
    ]
}

#[test]
fn the_graph_counts_each_pair_once_and_orders_most_linked_first() {
    let files = build(&linked_tales(), &site(), &theme());
    let page = &files["graph/index.html"];
    // Five published tales; three pairs (a-b, a-c, c-d); four linked, one alone.
    assert_eq!(field(page, "count"), "5/3/4/1");
    // a and c have two links each, c is newer; then d and b (one each, d newer); then e.
    assert_eq!(field(page, "order"), "t0:c:2;t1:a:2;t2:d:1;t3:b:1;t4:e:0;");
    assert_eq!(field(page, "pick"), "t0:c");
    assert_eq!(field(page, "by_id"), "C");
    assert_eq!(
        field(page, "ways"),
        "t0>t2<t1;t1>t0,t3<t3;t2><t0;t3>t1<t1;t4><;"
    );
    // Each pair once, by the lower id; a ⇄ b both ways.
    assert_eq!(field(page, "links"), "e0:t1-t0;e1:t0-t2;e2:t1-t3=;");
    assert_eq!(field(page, "tray"), "e,");
    assert_eq!(field(page, "placed"), "t0@;t1@;t2@;t3@;");
}

#[test]
fn a_generated_file_is_written_under_assets_from_ids_and_numbers() {
    let theme = theme();
    assert_eq!(
        theme.generated_paths(),
        ["assets/everything.txt", "assets/graph.css"]
    );
    let files = build(&linked_tales(), &site(), &theme);
    let css = &files["assets/graph.css"];
    assert_eq!(css.lines().count(), 4);
    assert!(css.starts_with(".p-t0{left:"), "{css}");
    // Built twice, the same bytes.
    assert_eq!(
        css,
        &build(&linked_tales(), &site(), &theme)["assets/graph.css"]
    );
}

#[test]
fn the_data_a_generated_file_gets_holds_no_text_anyone_wrote() {
    let tales = vec![
        tale(
            "red-title",
            "title: \"Red} body{color:red} /* <b>\"\ndate: 2026-04-01\ntags: [sneaky]\ndescription: Words\nauthor: someone",
            "[[blue-title]]",
        ),
        tale(
            "blue-title",
            "title: Blue\ndate: 2026-04-02",
            "[[red-title]]",
        ),
    ];
    let files = build(&tales, &site(), &theme());
    let all = &files["assets/everything.txt"];
    // Nothing but the graph: no site, page, readout or tale.
    assert_eq!(field(all, "others"), "");
    let graph = format!("{} {}", field(all, "graph"), field(all, "part"));
    for word in [
        "Red", "red", "Blue", "blue", "title", "sneaky", "someone", "Words", "body",
    ] {
        assert!(!graph.contains(word), "{word} in {graph}");
    }
    // Every word in it is a field name, an id or yes-or-no.
    let fine = [
        "graph", "nodes", "links", "id", "x", "y", "angle", "from", "to", "both", "x1", "y1", "x2",
        "y2", "True", "False", "x27", "t0", "t1", "e0",
    ];
    for word in graph
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.chars().any(|c| c.is_ascii_alphabetic()))
    {
        assert!(fine.contains(&word), "{word} in {graph}");
    }
}

#[test]
fn a_generated_file_cannot_be_written_outside_assets() {
    assert_eq!(
        generated_path("graph.css").ok().as_deref(),
        Some("assets/graph.css")
    );
    assert_eq!(
        generated_path("maps/graph.css").ok().as_deref(),
        Some("assets/maps/graph.css")
    );
    for name in [
        "",
        "../graph.css",
        "a/../../x.css",
        "/etc/x.css",
        "a//b.css",
        "./x.css",
        ".hidden",
        "a\\..\\x.css",
    ] {
        assert!(generated_path(name).is_err(), "{name}");
    }
}

#[test]
fn a_theme_cannot_have_an_asset_and_a_generated_file_of_one_name() {
    let dir = TempDir::theme("generated-twice");
    for (path, text) in [
        ("templates/graph.html", "x"),
        ("generated/graph.css", "x"),
        ("assets/graph.css", "x"),
    ] {
        let file = dir.0.join(path);
        fs::create_dir_all(file.parent().unwrap_or(&dir.0)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(file, text).unwrap_or_else(|e| panic!("{e}"));
    }
    let error = Theme::load(&dir.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        error.contains("both an asset and a generated file"),
        "{error}"
    );
}

#[test]
fn graph_json_keeps_quotes_script_tags_and_thai_intact() {
    let tales = vec![
        tale(
            "one",
            "title: 'A \"quoted\" </script> title — อ่านช้าๆ'\ndate: 2026-04-01\nauthor: Tim",
            "[[two]]",
        ),
        tale(
            "two",
            "title: Two\ndate: 2026-04-02\nagent: Mao",
            "No links.",
        ),
    ];
    let files = build(&tales, &site(), &theme());
    let json = &files["graph.json"];
    assert!(
        json.contains(r#""title":"A \"quoted\" \u003c/script\u003e title — อ่านช้าๆ""#),
        "{json}"
    );
    assert!(!json.contains("</script>"));
    assert!(
        json.starts_with(r#"{"pick":"t0","nodes":[{"id":"t0","slug":"two","#),
        "{json}"
    );
    assert!(json.contains(r#""author":{"name":"Mao","kind":"agent"}"#));
    assert!(json.contains(r#""author":{"name":"Tim"}"#));
    assert!(json.contains(r#""neighbours":["t1"],"links_to":[],"linked_from":["t1"]"#));
    assert!(
        json.ends_with("\"links\":[{\"from\":\"t1\",\"to\":\"t0\",\"both\":false}]}\n"),
        "{json}"
    );
}

#[test]
fn a_journal_with_no_tales_has_a_graph_with_none() {
    let files = build(&[], &site(), &theme());
    assert_eq!(field(&files["graph/index.html"], "count"), "0/0/0/0");
    assert_eq!(
        files["graph.json"],
        "{\"pick\":null,\"nodes\":[],\"links\":[]}\n"
    );
}

// ─── rust-03h: the home page ───

#[test]
fn the_home_page_has_the_newest_tales_and_the_most_connected() {
    let files = build(&linked_tales(), &site(), &theme());
    let home = &files["index.html"];
    // Newest first; the draft is left out.
    assert_eq!(field(home, "tales"), "e,d,c,b,a,");
    assert_eq!(field(home, "newest"), "e");
    // Linked tales only, most linked first, with their counts (one link is 1).
    assert_eq!(field(home, "connected"), "c:2;a:2;d:1;b:1;");
    // The home page marks nothing in the menu.
    assert_eq!(field(home, "menu"), "Tales;About;");
}

#[test]
fn a_part_of_the_graph_keeps_its_limits_and_the_links_among_what_it_shows() {
    let files = build(&linked_tales(), &site(), &theme());
    let home = &files["index.html"];
    // Two linked (c and a, joined by a → c), one unlinked (e); d and b and their links left out.
    assert_eq!(field(home, "part"), "t0|t0><t1;t1>t0<;|e,|e0:t1-t0;");
}

#[test]
fn a_part_with_room_for_every_linked_tale_has_the_graph_page_s_places() {
    let files = build(&linked_tales(), &site(), &theme());
    let whole = field(&files["index.html"], "whole");
    let (places, tray) = whole.split_once('|').unwrap_or_default();
    assert_eq!(places, field(&files["graph/index.html"], "xy"));
    assert_eq!(tray, "e,");
    // Built again, the same bytes.
    assert_eq!(
        files["index.html"],
        build(&linked_tales(), &site(), &theme())["index.html"]
    );
}

#[test]
fn a_part_of_a_bigger_graph_is_laid_out_on_its_own() {
    // A chain of twelve: a part of five is its own graph, not five places taken from twelve.
    let tales: Vec<Tale> = (0..12)
        .map(|i| {
            let next = if i < 11 {
                format!("[[t{}]]", i + 1)
            } else {
                String::new()
            };
            tale(
                &format!("t{i}"),
                &format!("title: T{i}\ndate: 2026-04-{:02}", i + 1),
                &next,
            )
        })
        .collect();
    let files = build(&tales, &site(), &theme());
    let generated = field(&files["assets/everything.txt"], "part");
    // Two tales and the one link between them.
    assert_eq!(generated.matches("&#x27;angle&#x27;").count(), 2);
    assert_eq!(generated.matches("&#x27;both&#x27;").count(), 1);
    // Laid out on their own: t0 is not where the whole graph puts it.
    let whole = field(&files["graph/index.html"], "xy");
    let t0_x = whole
        .trim_start_matches("t0@")
        .split(',')
        .next()
        .unwrap_or_default()
        .to_owned();
    assert!(
        !t0_x.is_empty() && !generated.contains(&format!(": {t0_x},")),
        "{t0_x} in {generated}"
    );
}

// ─── rust-03i: the not-found page ───

#[test]
fn the_not_found_page_is_404_html_and_listed_nowhere() {
    let mut settings = site();
    settings.menu.push(Link::new("Graph", "/graph/"));
    let files = build(&linked_tales(), &settings, &theme());
    let page = &files["404.html"];
    assert_eq!(field(page, "noindex"), "True");
    // No canonical address: it is served for any address.
    assert_eq!(field(page, "canonical"), "");
    assert_eq!(field(page, "ways"), "/tales/|/|/graph/");
    assert_eq!(field(page, "menu"), "Tales;About;Graph;");
    // Not in any list the engine makes: no page links to it, the graph and the counts leave it out.
    for (path, text) in &files {
        assert!(
            !text.contains("404.html"),
            "{path} names the not-found page"
        );
    }
    assert_eq!(field(&files["graph/index.html"], "count"), "5/3/4/1");
    assert_eq!(field(&files["index.html"], "tales"), "e,d,c,b,a,");
}
