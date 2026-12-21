//! The default theme's three styles, modern, news and diary (rust-09c), each built from The
//! Working Draft with `theme.style` set: what each site holds, and the parts only one style
//! shows.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use agent_tale_render::journal::{self, Options, SiteFiles};

const STYLES: [&str; 3] = ["modern", "news", "diary"];

fn working_draft() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/working-draft")
}

struct Temp(PathBuf);

impl Temp {
    /// A copy of The Working Draft in `style`, with `edit` applied to its settings.
    fn copy(name: &str, style: &str, edit: impl Fn(String) -> String) -> Self {
        // Tests run at once: each copy has a folder of its own.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-styles-{name}-{style}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        copy_dir(&working_draft(), &dir);
        let settings = dir.join("agent-tale.yaml");
        let text = fs::read_to_string(&settings).unwrap_or_else(|e| panic!("{e}"));
        let text = format!("{}theme:\n  style: {style}\n", edit(text));
        fs::write(&settings, text).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
    }
    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap_or(&self.0)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{e}"));
    for entry in fs::read_dir(from)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

fn site(dir: &Path) -> SiteFiles {
    journal::site(dir, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn text(site: &SiteFiles, path: &str) -> String {
    let file = site
        .get(path)
        .unwrap_or_else(|| panic!("no {path} in the site"));
    String::from_utf8(file.bytes.clone()).unwrap_or_else(|e| panic!("{e}"))
}

/// A settings block (`spotlight:` and its lines) taken out of the settings.
fn without(settings: String, key: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in settings.lines() {
        if line.starts_with(&format!("{key}:")) {
            skipping = true;
            continue;
        }
        if skipping && (line.starts_with(' ') || line.is_empty()) {
            continue;
        }
        skipping = false;
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn styled(style: &str) -> Temp {
    Temp::copy("plain", style, |s| s)
}

// ─── 1 and 2: each builds, passes check --strict, and holds its own folder only ───

#[test]
fn each_style_builds_passes_check_strict_and_holds_only_its_own_folder() {
    for style in STYLES {
        let j = styled(style);
        let strict = Options {
            strict: true,
            ..Options::default()
        };
        let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{style}: {e:?}"));
        assert!(
            summary.warnings.is_empty(),
            "{style}: {:?}",
            summary.warnings
        );
        let s = site(&j.0);
        assert!(
            text(&s, "index.html").contains(&format!("data-style=\"{style}\"")),
            "{style}"
        );
        for other in STYLES {
            let held = s
                .files
                .iter()
                .any(|f| f.path.starts_with(&format!("assets/style-{other}/")));
            assert_eq!(held, other == style, "{style} site, folder of {other}");
        }
    }
    let news = site(&styled("news").0);
    for file in [
        "assets/style-news/news.css",
        "assets/style-news/OFL.txt",
        "assets/style-news/Archivo-Regular.woff2",
        "assets/style-news/Archivo-Medium.woff2",
        "assets/style-news/Archivo-SemiBold.woff2",
        "assets/style-news/Archivo-Bold.woff2",
        "assets/style-news/Archivo-ExtraBold.woff2",
        "assets/style-news/Archivo-Italic.woff2",
    ] {
        assert!(news.get(file).is_some(), "{file}");
    }
    let diary = site(&styled("diary").0);
    for file in [
        "assets/style-diary/diary.css",
        "assets/style-diary/LICENSE.txt",
        "assets/style-diary/IBMPlexSans-Regular.woff2",
        "assets/style-diary/IBMPlexSans-Medium.woff2",
        "assets/style-diary/IBMPlexSans-SemiBold.woff2",
        "assets/style-diary/IBMPlexSans-Italic.woff2",
        "assets/style-diary/IBMPlexMono-Regular.woff2",
        "assets/style-diary/IBMPlexMono-Medium.woff2",
    ] {
        assert!(diary.get(file).is_some(), "{file}");
    }
    // A news or diary page loads its own stylesheet after the shared one, and preloads one font.
    let page = text(&news, "index.html");
    let shared = page
        .find("href=\"/assets/default.css\"")
        .unwrap_or(usize::MAX);
    let own = page
        .find("href=\"/assets/style-news/news.css\"")
        .unwrap_or(0);
    assert!(shared < own);
    assert_eq!(page.matches("rel=\"preload\"").count(), 1);
    assert!(page.contains("<link rel=\"preload\" href=\"/assets/style-news/Archivo-Regular.woff2\" as=\"font\" type=\"font/woff2\" crossorigin>"));
    let page = text(&diary, "index.html");
    assert!(page.contains("<link rel=\"preload\" href=\"/assets/style-diary/IBMPlexSans-Regular.woff2\" as=\"font\" type=\"font/woff2\" crossorigin>"));
    assert!(page.contains("<link rel=\"stylesheet\" href=\"/assets/style-diary/diary.css\">"));
}

// The font files are the approved ones, byte for byte (SOURCES.md): no subsetting, no
// converting. The sizes here; the checksums are in SOURCES.md.
#[test]
fn the_bundled_fonts_are_the_approved_files_as_published() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/default/assets");
    for (file, bytes) in [
        ("style-news/Archivo-Regular.woff2", 52_348),
        ("style-news/Archivo-Medium.woff2", 52_204),
        ("style-news/Archivo-SemiBold.woff2", 51_104),
        ("style-news/Archivo-Bold.woff2", 53_360),
        ("style-news/Archivo-ExtraBold.woff2", 52_836),
        ("style-news/Archivo-Italic.woff2", 54_516),
        ("style-news/OFL.txt", 4_388),
        ("style-diary/IBMPlexSans-Regular.woff2", 65_080),
        ("style-diary/IBMPlexSans-Medium.woff2", 69_148),
        ("style-diary/IBMPlexSans-SemiBold.woff2", 69_388),
        ("style-diary/IBMPlexSans-Italic.woff2", 69_544),
        ("style-diary/IBMPlexMono-Regular.woff2", 49_248),
        ("style-diary/IBMPlexMono-Medium.woff2", 50_400),
        ("style-diary/LICENSE.txt", 4_456),
    ] {
        let len = fs::metadata(dir.join(file)).map_or(0, |m| m.len());
        assert_eq!(len, bytes, "{file}");
    }
}

// ─── news ───

#[test]
fn news_has_its_bar_its_phone_menu_with_no_script_and_its_section_strip() {
    let s = site(&styled("news").0);
    let home = text(&s, "index.html");
    assert!(home.contains("<header class=\"site-head bar\">"));
    // The phone menu is a <details>: it opens and closes with no script.
    assert!(home.contains("<details class=\"menu\">\n<summary>"));
    assert!(home.contains("Menu</summary>\n<nav class=\"menu-nav\" aria-label=\"Main\">"));
    // The journal's menu as written, all of it, in the bar and behind "Menu": nothing renamed,
    // nothing left out.
    let menu = home.find("<details class=\"menu\">").unwrap_or(0);
    for (part, name) in [(&home[..menu], "the bar"), (&home[menu..], "the menu")] {
        for link in [
            "<a href=\"/tales/\">Tales</a>",
            "<a href=\"/authors/\">Authors</a>",
            "<a href=\"/series/\">Series</a>",
        ] {
            assert!(part.contains(link), "{name}: {link}");
        }
    }
    assert!(!home.contains(">All tales</a>\n<a href=\"/authors/\">"));
    // The section strip: Latest, then the series, in the order /series/ lists them.
    assert!(home.contains("<nav class=\"sections\" aria-label=\"Sections\">"));
    // Latest is the front page, marked there only.
    assert!(home.contains("<a href=\"/\" aria-current=\"page\" class=\"on\">Latest</a>\n<a href=\"/series/debugging-notes/\">Debugging notes</a>"));
    let tale = text(&s, "tales/what-i-got-wrong-about-the-cache/index.html");
    assert!(tale.contains("<a href=\"/\">Latest</a>"));
    // A page in no series, not the front page: nothing in the strip is marked.
    for path in [
        "tales/index.html",
        "authors/index.html",
        "404.html",
        "tales/what-the-logs-said-while-everyone-slept/index.html",
    ] {
        let page = text(&s, path);
        let strip = &page[page.find("<nav class=\"sections\"").unwrap_or(0)..];
        let strip = &strip[..strip.find("</nav>").unwrap_or(0)];
        assert!(
            !strip.contains("class=\"on\"") && !strip.contains("aria-current"),
            "{path}: {strip}"
        );
    }
    assert!(tale.contains("<a href=\"/series/debugging-notes/\" class=\"on\">Debugging notes</a>"));
    let series = text(&s, "series/debugging-notes/index.html");
    assert!(series.contains(
        "<a href=\"/series/debugging-notes/\" aria-current=\"page\" class=\"on\">Debugging notes</a>"
    ));
    // modern and diary have neither.
    for style in ["modern", "diary"] {
        let home = text(&site(&styled(style).0), "index.html");
        assert!(
            !home.contains("<details") && !home.contains("class=\"sections\""),
            "{style}"
        );
    }
}

#[test]
fn news_s_home_leads_with_one_tale_then_a_feed_cards_and_the_spotlight() {
    let s = site(&styled("news").0);
    let home = text(&s, "index.html");
    // The lead tale is the page's main heading; the greeting is a slim band above the page.
    assert_eq!(home.matches("<h1").count(), 1);
    assert!(home.contains("<h1 class=\"lead-title\"><a href=\"/tales/the-cache-one-week-later/\">The cache, one week later</a></h1>"));
    let band = home.find("<section class=\"band\"").unwrap_or(usize::MAX);
    assert!(band < home.find("<main").unwrap_or(0));
    // Its cover is not lazy, being in the first screen; the feed's and the cards' are.
    assert!(home.contains("<img class=\"cover lead-cover\" src=\"/images/cover-cache-week.svg\" alt=\"Three pale bars of different lengths on a dark blue-grey ground.\" decoding=\"async\">"));
    assert!(home.contains("<img class=\"cover feed-cover\" src=\"/images/cover-dashboard.svg\" alt=\"Four panels on a green ground, one of them only a dashed outline.\" loading=\"lazy\" decoding=\"async\">"));
    assert!(home.contains("<img class=\"cover card-cover\" src=\"/images/cover-flame-graph.svg\""));
    assert_eq!(home.matches("<article class=\"feed-row").count(), 3);
    assert_eq!(home.matches("<article class=\"card").count(), 3);
    // The spotlight comes before "Most linked" (here left out: seven tales).
    assert!(home.contains("<section class=\"spot spot-with-picture\""));
    assert!(!home.contains("class=\"most\""));
}

#[test]
fn a_tale_without_a_cover_has_no_picture_and_nothing_in_its_place() {
    let s = site(&styled("news").0);
    let home = text(&s, "index.html");
    // The Thai tale has no cover: its feed row is plain, with its description instead.
    let row = home
        .split("<article class=\"feed-row")
        .map(|r| r.split("</article>").next().unwrap_or_default())
        .find(|r| r.contains("write-it-down-before-you-forget"))
        .unwrap_or_default();
    assert!(row.starts_with("\">"), "{row}");
    assert!(!row.contains("<img"), "{row}");
    assert!(row.contains("<p class=\"row-desc\" lang=\"th\">"), "{row}");
    // A card without one.
    let card = home
        .split("<article class=\"card")
        .map(|r| r.split("</article>").next().unwrap_or_default())
        .find(|r| r.contains("why-our-stand-up-moved-to-a-document"))
        .unwrap_or_default();
    assert!(card.starts_with("\">") && !card.contains("<img"), "{card}");
    // Its own page: no cover, no box.
    let page = text(
        &s,
        "tales/notes-to-the-engineer-who-inherits-this/index.html",
    );
    // Its own page: no cover of its own and nothing in its place (a tale it links to has one).
    assert!(!page.contains("tale-cover"), "{page}");
    // In the linked tales: a tale with a cover carries it, one without has none.
    let page = text(&s, "tales/the-cache-one-week-later/index.html");
    assert!(page.contains("<li class=\"with-cover\"><img class=\"cover link-cover\" src=\"/images/cover-wrong-cache.svg\""));
    // How we read a flame graph is linked from two tales with no cover: plain rows, no picture.
    let page = text(&s, "tales/how-we-read-a-flame-graph/index.html");
    assert!(page.contains("<li><a href=\"/tales/notes-to-the-engineer-who-inherits-this/\">"));
    assert!(page.contains("<li><a href=\"/tales/what-the-logs-said-while-everyone-slept/\">"));
    // A lead without a cover: no picture, the title has the room.
    let j = Temp::copy("lead-no-cover", "news", |s| s);
    let file = j.0.join("tales/the-cache-one-week-later.md");
    let tale = fs::read_to_string(&file).unwrap_or_default();
    let without: String = tale
        .lines()
        .filter(|l| !l.starts_with("cover"))
        .map(|l| format!("{l}\n"))
        .collect();
    j.write("tales/the-cache-one-week-later.md", &without);
    let home = text(&site(&j.0), "index.html");
    assert!(home.contains("<article class=\"lead\">\n<p class=\"label section-label\">"));
    assert!(!home.contains("lead-cover"));
    // In diary, no covers at all; in modern neither.
    for style in ["modern", "diary"] {
        let s = site(&styled(style).0);
        for file in &s.files {
            if file.path.ends_with(".html") {
                assert!(
                    !String::from_utf8_lossy(&file.bytes).contains("class=\"cover"),
                    "{style}: {}",
                    file.path
                );
            }
        }
    }
}

#[test]
fn a_news_tale_puts_its_edit_mark_before_its_cover() {
    let page = text(
        &site(&styled("news").0),
        "tales/what-i-got-wrong-about-the-cache/index.html",
    );
    let mark = page.find("<aside class=\"edit\">").unwrap_or(usize::MAX);
    let cover = page.find("<img class=\"cover tale-cover\"").unwrap_or(0);
    let body = page.find("<div class=\"tale-body\">").unwrap_or(0);
    assert!(mark < cover && cover < body, "{mark} {cover} {body}");
    assert!(!page[cover..body].contains("loading=\"lazy\""));
}

/// The Working Draft with `more` tales added, each linking the tales it names.
fn with_more_tales(name: &str, more: usize) -> Temp {
    let j = Temp::copy(name, "news", |s| s);
    let targets = [
        "notes-to-the-engineer-who-inherits-this",
        "why-our-stand-up-moved-to-a-document",
        "what-the-logs-said-while-everyone-slept",
        "how-we-read-a-flame-graph",
        "what-i-got-wrong-about-the-cache",
    ];
    for i in 0..more {
        let links: String = targets
            .iter()
            .skip(i)
            .map(|t| format!("[[{t}]] "))
            .collect();
        j.write(
            &format!("tales/added-{i}.md"),
            &format!(
                "---\ntitle: Added {i}\ndate: 2026-11-0{}\nauthor: juno\n---\nAbout {links}\n",
                i + 1
            ),
        );
    }
    j
}

#[test]
fn most_linked_waits_for_ten_tales_and_then_lists_five_most_linked_first() {
    // The Working Draft has eight tales: one more makes nine, two make ten.
    let nine = text(&site(&with_more_tales("nine", 1).0), "index.html");
    assert!(!nine.contains("class=\"most\""));
    let ten = text(&site(&with_more_tales("ten", 2).0), "index.html");
    let band = &ten[ten.find("<section class=\"most\"").unwrap_or(0)..];
    assert!(band.contains("<h2 class=\"label\" id=\"most-title\">Most linked</h2>"));
    let rows: Vec<&str> = band.split("<li>").skip(1).collect();
    assert_eq!(rows.len(), 5, "{band}");
    // Ranked by the number it prints: how many tales link to each, most first.
    let counts: Vec<usize> = rows
        .iter()
        .map(|r| {
            let at = r.find("<span class=\"most-count\">").unwrap_or(0) + 25;
            r[at..]
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
        })
        .collect();
    assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{counts:?}");
    assert!(counts.iter().all(|&c| c > 0), "{counts:?}");
    assert!(rows[0].contains("tales link here") || rows[0].contains("tale links here"));
    // The band is under the page, before the footer, and not in modern or diary.
    let most = ten.find("<section class=\"most\"").unwrap_or(0);
    assert!(ten.find("</main>").unwrap_or(usize::MAX) < most);
    assert!(most < ten.find("<footer").unwrap_or(0));
}

#[test]
fn news_s_list_pages_have_the_latest_rail_and_leave_out_the_page_they_are_on() {
    let s = site(&styled("news").0);
    for path in [
        "tales/index.html",
        "topics/index.html",
        "topics/debugging/index.html",
        "authors/index.html",
        "authors/juno/index.html",
        "series/index.html",
        "series/debugging-notes/index.html",
        "graph/index.html",
    ] {
        let page = text(&s, path);
        let rail = &page[page
            .find("<aside class=\"rail\"")
            .unwrap_or_else(|| panic!("{path}"))..];
        assert_eq!(
            rail.matches("<article class=\"feed-row\">").count(),
            3,
            "{path}"
        );
        assert!(rail.contains("the-cache-one-week-later"), "{path}");
    }
    for path in [
        "index.html",
        "404.html",
        "tales/the-cache-one-week-later/index.html",
    ] {
        assert!(!text(&s, path).contains("class=\"rail\""), "{path}");
    }
    for style in ["modern", "diary"] {
        let s = site(&styled(style).0);
        assert!(
            !text(&s, "tales/index.html").contains("class=\"rail\""),
            "{style}"
        );
    }
}

// ─── diary ───

#[test]
fn diary_is_a_dated_log_with_a_side_column_and_its_control_in_it() {
    let s = site(&styled("diary").0);
    let home = text(&s, "index.html");
    // Every tale a row, no lead tale; the month named once.
    assert_eq!(home.matches("<article class=\"log-row\">").count(), 8);
    assert_eq!(home.matches("<h2 class=\"label log-month\">").count(), 1);
    assert!(home.contains("<span class=\"log-day\">18</span>"));
    assert!(!home.contains("class=\"latest\"") && !home.contains("class=\"lead"));
    // The name with its slash, hidden from screen readers; the counts.
    assert!(
        home.contains("The Working Draft<span class=\"slash\" aria-hidden=\"true\">/</span></a>")
    );
    assert!(home.contains("<p class=\"side-counts\"><span>8 tales</span><span>3 authors</span><span>since 8 Dec 2026</span></p>"));
    // One frame around the page, with the footer and its control inside it: on desktop the
    // footer is the bottom of the side column (diary.css).
    assert_eq!(home.matches("<div class=\"frame\">").count(), 1);
    let frame_end = home.rfind("</div>\n</body>").unwrap_or(0);
    let control = home.find("data-mode-control").unwrap_or(usize::MAX);
    assert!(home.find("<div class=\"frame\">").unwrap_or(usize::MAX) < control);
    assert!(control < frame_end);
    assert_eq!(home.matches("data-mode-control").count(), 1);
    // A tale's page lists its series in the side column, itself marked.
    let tale = text(&s, "tales/what-i-got-wrong-about-the-cache/index.html");
    assert!(tale.contains("<h2 class=\"label\">In this series</h2>"));
    assert!(tale.contains("<li><a href=\"/tales/how-we-read-a-flame-graph/\">1 · How we read a flame graph</a></li>\n<li><span aria-current=\"page\">2 · What I got wrong about the cache</span></li>"));
    // A tale in no series: the counts.
    let tale = text(
        &s,
        "tales/what-the-logs-said-while-everyone-slept/index.html",
    );
    assert!(!tale.contains("In this series") && tale.contains("side-counts"));
}

// ─── In all three ───

#[test]
fn no_page_holds_an_inline_script_or_style_and_the_site_one_script_file() {
    for style in STYLES {
        let s = site(&styled(style).0);
        for file in s.files.iter().filter(|f| f.path.ends_with(".html")) {
            let html = String::from_utf8_lossy(&file.bytes);
            for banned in [" style=", "<style", " on"] {
                if banned == " on" {
                    assert!(
                        !html.contains(" onclick=") && !html.contains(" onload="),
                        "{style}: {}",
                        file.path
                    );
                    continue;
                }
                assert!(!html.contains(banned), "{style}: {}: {banned}", file.path);
            }
            // mode.js on every page; the map's script on the map page only.
            let map = file.path == "graph/index.html";
            assert_eq!(
                html.matches("<script").count(),
                if map { 2 } else { 1 },
                "{style}: {}",
                file.path
            );
            assert!(html.contains("<script src=\"/assets/mode.js\"></script>"));
            assert_eq!(
                html.contains("<script src=\"/assets/map.js\" defer></script>"),
                map,
                "{style}: {}",
                file.path
            );
        }
        let scripts: Vec<&str> = s
            .files
            .iter()
            .map(|f| f.path.as_str())
            .filter(|p| p.ends_with(".js"))
            .collect();
        assert_eq!(scripts, ["assets/map.js", "assets/mode.js"], "{style}");
    }
}

#[test]
fn each_style_follows_the_device_in_dark_and_the_control_can_set_it() {
    let sheets = [
        ("modern", "assets/style-modern/fonts.css"),
        ("news", "assets/style-news/news.css"),
        ("diary", "assets/style-diary/diary.css"),
    ];
    for (style, sheet) in sheets {
        let s = site(&styled(style).0);
        let css = text(&s, sheet);
        assert!(
            css.contains(&format!(
                ":root[data-style=\"{style}\"][data-mode=\"dark\"] {{"
            )),
            "{style}"
        );
        assert!(css.contains(&format!("@media (prefers-color-scheme: dark) {{\n  :root[data-style=\"{style}\"]:not([data-mode=\"light\"]) {{")), "{style}");
        assert!(
            text(&s, "index.html").contains("data-mode-control hidden"),
            "{style}"
        );
    }
}

#[test]
fn each_word_left_out_leaves_its_part_out_cleanly_in_each_style() {
    for style in ["news", "diary"] {
        let full = text(&site(&styled(style).0), "index.html");
        assert!(full.contains("Notes from a small team"), "{style}");
        assert!(full.contains("class=\"spot spot-with-picture\""), "{style}");
        let j = Temp::copy("no-greeting", style, |s| without(s, "greeting"));
        let home = text(&site(&j.0), "index.html");
        assert!(!home.contains("Notes from a small team"), "{style}");
        assert!(!home.contains("class=\"band\""), "{style}");
        assert_eq!(home.matches("<h1").count(), 1, "{style}");
        let j = Temp::copy("no-spotlight", style, |s| without(s, "spotlight"));
        let home = text(&site(&j.0), "index.html");
        assert!(
            !home.contains("class=\"spot") && !home.contains("Flamewatch"),
            "{style}"
        );
        let j = Temp::copy("no-about", style, |s| without(s, "about"));
        let authors = text(&site(&j.0), "authors/index.html");
        assert!(
            !authors.contains("about-title") && authors.contains("elsewhere-title"),
            "{style}"
        );
        let j = Temp::copy("no-elsewhere", style, |s| without(s, "elsewhere"));
        let authors = text(&site(&j.0), "authors/index.html");
        assert!(
            !authors.contains("elsewhere-title") && authors.contains("about-title"),
            "{style}"
        );
        let j = Temp::copy("no-description", style, |s| without(s, "description"));
        let s = site(&j.0);
        let home = text(&s, "index.html");
        assert!(
            !home.contains("class=\"lede\"") && !home.contains("class=\"side-line\""),
            "{style}"
        );
    }
}

#[test]
fn two_builds_are_identical_in_each_style() {
    for style in STYLES {
        let a = site(&Temp::copy("again-a", style, |s| s).0);
        let b = site(&Temp::copy("again-b", style, |s| s).0);
        assert_eq!(a.files, b.files, "{style}");
    }
}

#[test]
fn a_thai_journal_keeps_its_approved_words_in_news() {
    let j = Temp::copy("thai", "news", |s| {
        s.replace("language: en", "language: th")
    });
    let home = text(&site(&j.0), "index.html");
    assert!(home.contains("เมนู</summary>"));
    assert!(home.contains(">ล่าสุด</a>"));
}

#[test]
fn a_news_journal_with_no_tales_has_its_name_or_greeting_as_the_main_heading() {
    for (name, greeting) in [("empty-greeting", true), ("empty", false)] {
        let j = Temp::copy(name, "news", |s| {
            if greeting { s } else { without(s, "greeting") }
        });
        // No tales, and so no series files either: a series no tale names is a warning.
        for entry in fs::read_dir(j.0.join("tales"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let _ = fs::remove_file(entry.path());
        }
        let _ = fs::remove_dir_all(j.0.join("series"));
        let strict = Options {
            strict: true,
            ..Options::default()
        };
        let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(
            summary.warnings.is_empty(),
            "{name}: {:?}",
            summary.warnings
        );
        let home = text(&site(&j.0), "index.html");
        assert_eq!(home.matches("<h1").count(), 1, "{name}");
        if greeting {
            assert!(home.contains("<h1 class=\"band-headline\">We write down what we learn, while it is still fresh.</h1>"), "{name}");
        } else {
            assert!(
                home.contains("<h1 class=\"page-title\">The Working Draft</h1>"),
                "{name}"
            );
        }
        assert!(
            !home.contains("class=\"lead") && !home.contains("class=\"feed\""),
            "{name}"
        );
    }
}

#[test]
fn the_thai_table_has_news_and_diary_s_words() {
    let j = Temp::copy("thai-words", "news", |s| {
        s.replace("language: en", "language: th")
    });
    let home = text(&site(&j.0), "index.html");
    assert!(home.contains("<nav class=\"sections\" aria-label=\"หมวด\">"));
    let j = Temp::copy("thai-words", "diary", |s| {
        s.replace("language: en", "language: th")
    });
    let tale = text(
        &site(&j.0),
        "tales/what-i-got-wrong-about-the-cache/index.html",
    );
    assert!(tale.contains("<h2 class=\"label\">ในซีรีส์นี้</h2>"));
}

// ─── The map (rust-09d) ───

#[test]
fn with_scripts_off_the_map_page_holds_the_picture_the_most_linked_tale_s_panel_and_the_list() {
    for style in STYLES {
        let s = site(&styled(style).0);
        let page = text(&s, "graph/index.html");
        // The picture: a dot for each linked tale, the most linked selected, its neighbours ringed.
        assert!(page.contains("<div class=\"map-box\" role=\"group\" aria-label=\"The map of the tales and their links\" aria-describedby=\"map-list-line\">"), "{style}");
        assert_eq!(page.matches("<a class=\"map-dot ").count(), 7, "{style}");
        assert_eq!(
            page.matches("<a class=\"map-dot sel\"").count(),
            1,
            "{style}"
        );
        assert!(
            page.contains(
                "<a class=\"map-dot sel\" href=\"/tales/how-we-read-a-flame-graph/\" data-id=\"t0\""
            ),
            "{style}"
        );
        assert_eq!(
            page.matches("<a class=\"map-dot nb\"").count(),
            4,
            "{style}"
        );
        assert!(page.contains("<line class=\"map-line on\""), "{style}");
        // Its panel, filled in.
        assert!(page.contains("<p class=\"map-title\" data-map=\"title\" aria-live=\"polite\">How we read a flame graph</p>"), "{style}");
        assert!(
            page.contains(
                "href=\"/tales/how-we-read-a-flame-graph/\" data-map=\"read\">Read this tale"
            ),
            "{style}"
        );
        assert!(
            page.contains("<section class=\"map-side\" data-map=\"to-box\" hidden>"),
            "{style}: it links to none"
        );
        assert!(page.contains("<ul data-map=\"from\"><li><a href=\"/tales/the-cache-one-week-later/\">The cache, one week later</a></li>"), "{style}");
        // And the list, which the picture names as holding the same.
        assert!(
            page.contains("<p class=\"section-line\" id=\"map-list-line\">"),
            "{style}"
        );
        assert_eq!(page.matches("<li class=\"part\">").count(), 8, "{style}");
        // The map's script and stylesheet, on this page only.
        assert!(page.contains("<link rel=\"stylesheet\" href=\"/assets/map.css\">\n<script src=\"/assets/map.js\" defer></script>"));
        for file in s
            .files
            .iter()
            .filter(|f| f.path.ends_with(".html") && f.path != "graph/index.html")
        {
            let html = String::from_utf8_lossy(&file.bytes);
            assert!(
                !html.contains("map.js") && !html.contains("map.css"),
                "{style}: {}",
                file.path
            );
        }
        let scripts: Vec<&str> = s
            .files
            .iter()
            .map(|f| f.path.as_str())
            .filter(|p| p.ends_with(".js"))
            .collect();
        assert_eq!(scripts, ["assets/map.js", "assets/mode.js"], "{style}");
    }
}

#[test]
fn a_title_with_markup_is_text_in_the_map() {
    let j = Temp::copy("map-markup", "modern", |s| s);
    let file = j.0.join("tales/how-we-read-a-flame-graph.md");
    let tale = fs::read_to_string(&file).unwrap_or_default();
    j.write(
        "tales/how-we-read-a-flame-graph.md",
        &tale.replacen(
            "title: How we read a flame graph",
            "title: \"<script>alert(1)</script> & a <b>bar</b>\"",
            1,
        ),
    );
    let page = text(&site(&j.0), "graph/index.html");
    assert!(page.contains(
        "aria-label=\"&lt;script&gt;alert(1)&lt;/script&gt; &amp; a &lt;b&gt;bar&lt;/b&gt;\""
    ));
    assert!(page.contains("data-map=\"title\" aria-live=\"polite\">&lt;script&gt;alert(1)&lt;/script&gt; &amp; a &lt;b&gt;bar&lt;/b&gt;</p>"));
    assert!(!page.contains("<script>alert"));
}

#[test]
fn a_journal_with_no_links_or_no_tales_has_no_empty_picture() {
    for style in STYLES {
        // No links: the counts, then the list; no picture, and the map's files are not loaded.
        let j = Temp::copy("map-no-links", style, |s| s);
        for entry in fs::read_dir(j.0.join("tales"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let plain = text.replace("[[", "").replace("]]", "");
            fs::write(entry.path(), plain).unwrap_or_else(|e| panic!("{e}"));
        }
        let strict = Options {
            strict: true,
            ..Options::default()
        };
        let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{style}: {e:?}"));
        assert!(
            summary.warnings.is_empty(),
            "{style}: {:?}",
            summary.warnings
        );
        let page = text(&site(&j.0), "graph/index.html");
        assert!(
            !page.contains("map-box") && !page.contains("map.js"),
            "{style}"
        );
        assert!(
            page.contains("<p class=\"counts\">8 tales · 0 links</p>"),
            "{style}"
        );
        assert_eq!(page.matches("<li class=\"part\">").count(), 8, "{style}");
        // No tales: the counts only.
        let j = Temp::copy("map-no-tales", style, |s| s);
        for entry in fs::read_dir(j.0.join("tales"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let _ = fs::remove_file(entry.path());
        }
        let _ = fs::remove_dir_all(j.0.join("series"));
        let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{style}: {e:?}"));
        assert!(
            summary.warnings.is_empty(),
            "{style}: {:?}",
            summary.warnings
        );
        let page = text(&site(&j.0), "graph/index.html");
        assert!(
            page.contains("<p class=\"counts\">0 tales · 0 links</p>"),
            "{style}"
        );
        assert!(
            !page.contains("map-box") && !page.contains("map-list"),
            "{style}"
        );
    }
}

#[test]
fn a_journal_of_three_hundred_tales_builds_its_map() {
    let j = Temp::copy("map-300", "modern", |s| without(s, "spotlight"));
    for entry in fs::read_dir(j.0.join("tales"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let _ = fs::remove_file(entry.path());
    }
    let _ = fs::remove_dir_all(j.0.join("series"));
    for i in 0..300 {
        // Each links to the two before it and, now and then, to one far back.
        let mut links = Vec::new();
        for back in [1, 2, 37] {
            if i >= back && (back < 3 || i % 5 == 0) {
                links.push(format!("[[tale-{}]]", i - back));
            }
        }
        j.write(
            &format!("tales/tale-{i}.md"),
            &format!(
                "---\ntitle: Tale {i}\ndate: 2025-{:02}-{:02}\nauthor: juno\n---\nWords, and {}.\n",
                1 + i % 12,
                1 + i % 28,
                links.join(" ")
            ),
        );
    }
    let strict = Options {
        strict: true,
        ..Options::default()
    };
    let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
    let page = text(&site(&j.0), "graph/index.html");
    assert_eq!(page.matches("<a class=\"map-dot ").count(), 300);
    assert_eq!(page.matches("<li class=\"part\">").count(), 300);
}

// ─── Thai (rust-09d) ───

/// The Working Draft in `style` with one tale marked Thai (its words are English here; the test
/// is of the marks, not of the language).
fn with_thai_tale(name: &str, style: &str) -> Temp {
    let j = Temp::copy(name, style, |s| s);
    let file = "tales/what-i-got-wrong-about-the-cache.md";
    let text = fs::read_to_string(j.0.join(file)).unwrap_or_default();
    j.write(
        file,
        &text.replacen("---\ntitle:", "---\nlang: th\ntitle:", 1),
    );
    j
}

#[test]
fn a_thai_tale_in_an_english_journal_carries_lang_on_its_page_and_rows_and_nothing_else_moves() {
    for style in STYLES {
        let plain = site(&styled(style).0);
        let thai = site(&with_thai_tale("thai-tale", style).0);
        let tale = text(&thai, "tales/what-i-got-wrong-about-the-cache/index.html");
        assert!(
            tale.contains("<article class=\"tale\" lang=\"th\">"),
            "{style}"
        );
        assert!(
            tale.starts_with("<!doctype html>\n<html lang=\"en\""),
            "{style}"
        );
        // Wherever it is listed, its title (and its description) carry it.
        let listed = "<a href=\"/tales/what-i-got-wrong-about-the-cache/\" lang=\"th\">";
        for path in [
            "tales/index.html",
            "topics/debugging/index.html",
            "authors/juno/index.html",
            "series/debugging-notes/index.html",
            "graph/index.html",
        ] {
            assert!(text(&thai, path).contains(listed), "{style}: {path}");
        }
        assert!(
            text(&thai, "tales/how-we-read-a-flame-graph/index.html").contains(listed),
            "{style}: linked from"
        );
        // Nothing else moves: every other byte of every file, once the marks are taken out.
        for file in &plain.files {
            let other = thai
                .get(&file.path)
                .unwrap_or_else(|| panic!("{}", file.path));
            // The journal has a Thai tale of its own, marked in both builds alike.
            let a = String::from_utf8_lossy(&file.bytes)
                .replace(" lang=\"th\"", "")
                .replace(" data-lang=\"th\"", "");
            let b = String::from_utf8_lossy(&other.bytes)
                .replace(" lang=\"th\"", "")
                .replace(" data-lang=\"th\"", "");
            // The one file the test changed: its line, in its markdown copy.
            let b = if file.path == "tales/what-i-got-wrong-about-the-cache.md" {
                b.replacen("lang: th\n", "", 1)
            } else {
                b
            };
            assert_eq!(a, b, "{style}: {}", file.path);
        }
    }
}

#[test]
fn each_style_s_site_holds_its_thai_font_and_news_and_diary_share_four_files_held_once() {
    let modern = site(&styled("modern").0);
    assert!(modern.get("assets/thai-anuphan/anuphan.woff2").is_some());
    assert!(modern.get("assets/thai-anuphan/OFL.txt").is_some());
    assert!(
        !modern
            .files
            .iter()
            .any(|f| f.path.starts_with("assets/thai-plex/"))
    );
    let plex = |s: &SiteFiles| -> Vec<(String, Vec<u8>)> {
        s.files
            .iter()
            .filter(|f| f.path.starts_with("assets/thai-plex/"))
            .map(|f| (f.path.clone(), f.bytes.clone()))
            .collect()
    };
    let news = site(&styled("news").0);
    let diary = site(&styled("diary").0);
    assert_eq!(plex(&news).len(), 5, "four fonts and the licence");
    assert_eq!(plex(&news), plex(&diary));
    for s in [&news, &diary] {
        assert!(
            !s.files
                .iter()
                .any(|f| f.path.starts_with("assets/thai-anuphan/"))
        );
    }
    // The program holds them once: one entry each in the theme compiled in.
    let list =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/default_theme.rs"))
            .unwrap_or_default();
    for w in ["Regular", "Medium", "SemiBold", "Bold"] {
        assert_eq!(
            list.matches(&format!("\"assets/thai-plex/IBMPlexSansThai-{w}.woff2\""))
                .count(),
            1,
            "{w}"
        );
    }
    // Each Thai face is for Thai's letters only, so a page without them fetches none.
    for (s, sheet) in [
        (&modern, "assets/style-modern/fonts.css"),
        (&news, "assets/style-news/news.css"),
        (&diary, "assets/style-diary/diary.css"),
    ] {
        let css = text(s, sheet);
        let thai_faces = css
            .split("@font-face")
            .filter(|f| f.contains("/assets/thai-"))
            .count();
        let ranged = css
            .split("@font-face")
            .filter(|f| {
                f.contains("/assets/thai-")
                    && f.contains("unicode-range: U+0E01-0E5B, U+200C-200D, U+25CC;")
            })
            .count();
        assert!(
            thai_faces > 0 && thai_faces == ranged,
            "{sheet}: {thai_faces} {ranged}"
        );
    }
    // news's 800 is Plex Sans Thai's Bold: a Thai face at exactly 700 and one at exactly 800, so a
    // browser takes it beside Archivo's own 800 (one face ranged over both was passed over).
    let css = text(&news, "assets/style-news/news.css");
    let bold: Vec<&str> = css
        .split("@font-face")
        .filter(|f| f.contains("IBMPlexSansThai-Bold.woff2"))
        .collect();
    assert_eq!(bold.len(), 2, "{bold:?}");
    for weight in ["700", "800"] {
        assert!(
            bold.iter()
                .any(|f| f.contains(&format!("font-weight: {weight};\n"))
                    && f.contains("unicode-range: U+0E01-0E5B, U+200C-200D, U+25CC;")),
            "{weight}"
        );
    }
    assert!(!css.contains("font-weight: 700 800;"));
}

#[test]
fn a_thai_journal_builds_in_each_style_and_passes_check_strict() {
    for style in STYLES {
        let j = Temp::copy("thai-journal", style, |s| {
            s.replace("language: en", "language: th")
        });
        let strict = Options {
            strict: true,
            ..Options::default()
        };
        let summary = journal::check(&j.0, &strict).unwrap_or_else(|e| panic!("{style}: {e:?}"));
        assert!(
            summary.warnings.is_empty(),
            "{style}: {:?}",
            summary.warnings
        );
        // The tales are in the journal's language now: only <html> carries it.
        let page = text(&site(&j.0), "tales/index.html");
        assert_eq!(page.matches(" lang=\"th\"").count(), 1, "{style}");
        assert!(page.contains("<html lang=\"th\""), "{style}");
    }
}

#[test]
fn the_shared_stylesheet_names_no_style_and_each_style_has_its_own() {
    // rust-09e: modern's values and its own rules left default.css for its folder, as news's and
    // diary's are in theirs, so no style undoes another's rules.
    for style in STYLES {
        let s = site(&styled(style).0);
        let shared = text(&s, "assets/default.css");
        let rules: String = shared
            .split("/*")
            .map(|part| part.split_once("*/").map_or(part, |(_, after)| after))
            .collect();
        assert!(
            !rules.contains("data-style"),
            "{style}: default.css names a style"
        );
    }
    let modern = text(&site(&styled("modern").0), "assets/style-modern/fonts.css");
    assert!(modern.contains(":root[data-style=\"modern\"] {\n  --ground: #ffffff;"));
    assert!(modern.contains(":where(:root[data-style=\"modern\"]) .latest {"));
}
