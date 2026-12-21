//! The theme built into the program (rust-09a): Agent-Tale's own theme, `default`, in its style
//! `modern`. Built against "The Working Draft" (`tests/working-draft/`), the design's sample
//! journal, which has no theme folder: that is the point.

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_render::journal::{self, Failure, Options, SiteFiles};

fn working_draft() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/working-draft")
}

struct Temp(PathBuf);

impl Temp {
    /// A copy of The Working Draft, with `edit` applied to its settings.
    fn copy(name: &str, edit: impl Fn(String) -> String) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-default-theme-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        copy_dir(&working_draft(), &dir);
        let settings = dir.join("agent-tale.yaml");
        let text = fs::read_to_string(&settings).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&settings, edit(text)).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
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

fn site_of(dir: &Path, options: &Options) -> SiteFiles {
    journal::site(dir, options).unwrap_or_else(|e| panic!("{e:?}"))
}

fn site(dir: &Path) -> SiteFiles {
    site_of(dir, &Options::default())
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

// ─── 1. It builds a journal that has no theme ───

#[test]
fn the_working_draft_builds_with_the_built_in_theme_and_passes_check_strict() {
    let dir = working_draft();
    assert!(!dir.join("theme").exists(), "the test journal has no theme");
    let strict = Options {
        strict: true,
        ..Options::default()
    };
    let summary = journal::check(&dir, &strict).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
    assert_eq!(summary.theme.name, "default");
    assert_eq!(summary.theme.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(summary.theme.scripts, 2);
    assert_eq!(summary.tales, 8);
    let s = site(&dir);
    for path in [
        "index.html",
        "tales/what-i-got-wrong-about-the-cache/index.html",
        "tales/index.html",
        "topics/index.html",
        "topics/debugging/index.html",
        "authors/index.html",
        "authors/juno/index.html",
        "series/index.html",
        "series/debugging-notes/index.html",
        "graph/index.html",
        "404.html",
        "assets/default.css",
        "assets/style-modern/fonts.css",
        "assets/style-modern/instrument-sans.woff2",
        "assets/style-modern/instrument-sans-italic.woff2",
        "assets/style-modern/OFL.txt",
        "assets/icons/LICENSE.txt",
    ] {
        assert!(s.get(path).is_some(), "{path}");
    }
}

// ─── 3. The order: --theme, the journal's own folder, the built-in theme ───

#[test]
fn a_theme_folder_wins_over_the_built_in_theme() {
    let test_theme = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme");
    // --theme.
    let given = Options {
        theme: Some(test_theme.clone()),
        ..Options::default()
    };
    let s = site_of(&working_draft(), &given);
    assert_eq!(s.summary.theme.name, "test-theme");
    // The journal's own folder.
    let j = Temp::copy("own-theme", |s| s);
    copy_dir(&test_theme, &j.0.join("theme"));
    let s = site(&j.0);
    assert_eq!(s.summary.theme.name, "test-theme");
    assert!(s.get("assets/default.css").is_none());
    // A --theme that is no folder is an error, never the built-in theme.
    let nowhere = Options {
        theme: Some(j.0.join("nowhere")),
        ..Options::default()
    };
    match journal::site(&j.0, &nowhere) {
        Err(Failure::Problems(report)) => {
            assert!(
                report.errors[0].to_string().starts_with("no theme:"),
                "{report:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_theme_folder_the_settings_name_must_be_there() {
    let errors = |dir: &Path| match journal::site(dir, &Options::default()) {
        Err(Failure::Problems(report)) => report
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    // Named, and not there: an error naming the folder and the setting.
    let j = Temp::copy("named-missing", |s| {
        format!("{s}folders:\n  theme: mytheme\n")
    });
    assert_eq!(
        errors(&j.0),
        [
            "agent-tale.yaml: folders.theme: mytheme is not a folder in the journal; make it, or take the line out to use the theme built into the program"
        ]
    );
    // Even when the name is the usual one.
    let j = Temp::copy("named-usual", |s| format!("{s}folders:\n  theme: theme\n"));
    assert!(errors(&j.0)[0].starts_with("agent-tale.yaml: folders.theme: theme is not a folder"));
    // Named and there: that theme.
    let test_theme = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme");
    let j = Temp::copy("named-there", |s| {
        format!("{s}folders:\n  theme: mytheme\n")
    });
    copy_dir(&test_theme, &j.0.join("mytheme"));
    assert_eq!(site(&j.0).summary.theme.name, "test-theme");
    // theme as a file, not a folder: an error, never the built-in theme.
    let j = Temp::copy("theme-file", |s| s);
    fs::write(j.0.join("theme"), "not a folder\n").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        errors(&j.0),
        [
            "no theme: theme/ in the journal is not a folder; a journal's own theme is a folder (take it away to use the theme built into the program)"
        ]
    );
    // Named nothing, and no theme/: the built-in theme, as before.
    assert_eq!(site(&working_draft()).summary.theme.name, "default");
}

// ─── 4. Its one option ───

#[test]
fn style_modern_and_style_left_out_give_the_same_site_and_another_word_is_an_error() {
    let modern = Temp::copy("modern", |s| format!("{s}theme:\n  style: modern\n"));
    assert_eq!(site(&working_draft()).files, site(&modern.0).files);
    let magazine = Temp::copy("magazine", |s| format!("{s}theme:\n  style: magazine\n"));
    match journal::site(&magazine.0, &Options::default()) {
        Err(Failure::Problems(report)) => {
            let errors: Vec<String> = report.errors.iter().map(ToString::to_string).collect();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(
                errors[0].starts_with("agent-tale.yaml: theme.style: must be one of")
                    && errors[0].contains("modern")
                    && errors[0].contains("news")
                    && errors[0].contains("diary")
                    && errors[0].ends_with("not \"magazine\""),
                "{errors:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    // The style's name is on the page, for the stylesheet.
    assert!(
        text(&site(&working_draft()), "index.html")
            .contains("<html lang=\"en\" data-style=\"modern\">")
    );
}

// ─── 5. The journal's words, each left out ───

#[test]
fn each_word_left_out_leaves_its_part_out_cleanly() {
    let full = site(&working_draft());
    let home = text(&full, "index.html");
    assert!(home.contains("<p class=\"label\">Notes from a small team</p>"));
    assert!(home.contains(
        "<h1 class=\"page-title\">We write down what we learn, while it is still fresh.</h1>"
    ));
    assert!(home.contains("<section class=\"spot spot-with-picture\""));
    let authors = text(&full, "authors/index.html");
    assert!(
        authors.contains("<h2 class=\"label\" id=\"about-title\">About The Working Draft</h2>")
    );
    assert!(authors.contains("id=\"elsewhere-title\""));

    // No greeting: the journal's name is the heading, and no label above it.
    let j = Temp::copy("no-greeting", |s| without(s, "greeting"));
    let home = text(&site(&j.0), "index.html");
    assert!(home.contains("<h1 class=\"page-title\">The Working Draft</h1>"));
    assert!(!home.contains("Notes from a small team"));
    assert_eq!(home.matches("<h1").count(), 1);
    // No spotlight.
    let j = Temp::copy("no-spotlight", |s| without(s, "spotlight"));
    let home = text(&site(&j.0), "index.html");
    assert!(!home.contains("spot") && !home.contains("Flamewatch"));
    // No about, then no elsewhere.
    let j = Temp::copy("no-about", |s| without(s, "about"));
    let authors = text(&site(&j.0), "authors/index.html");
    assert!(!authors.contains("about-title") && authors.contains("elsewhere-title"));
    let j = Temp::copy("no-elsewhere", |s| without(s, "elsewhere"));
    let authors = text(&site(&j.0), "authors/index.html");
    assert!(!authors.contains("elsewhere-title") && authors.contains("about-title"));
    // No description: no lead sentence under the heading.
    let j = Temp::copy("no-description", |s| without(s, "description"));
    let home = text(&site(&j.0), "index.html");
    assert!(!home.contains("class=\"lede\""));
}

#[test]
fn the_spotlight_s_pictures_are_each_their_own_lazy_image() {
    let home = text(&site(&working_draft()), "index.html");
    assert!(home.contains("<div class=\"spot-pic spot-pic-narrow spot-dark spot-dark-narrow\"><img class=\"pic-wide\" src=\"/images/flamewatch.svg\""));
    assert!(home.contains("<img class=\"pic-small\" src=\"/images/flamewatch-narrow.svg\""));
    assert!(home.contains("<img class=\"pic-wide-dark\" src=\"/images/flamewatch-dark.svg\""));
    assert!(
        home.contains("<img class=\"pic-small-dark\" src=\"/images/flamewatch-narrow-dark.svg\"")
    );
    assert_eq!(home.matches("loading=\"lazy\"").count(), 4);
    assert!(!home.contains("<picture") && !home.contains("<source"));
}

// ─── The tale page and its fixed parts ───

#[test]
fn the_tale_page_has_every_part_the_design_shows() {
    let tale = text(
        &site(&working_draft()),
        "tales/what-i-got-wrong-about-the-cache/index.html",
    );
    for part in [
        "<a href=\"/series/debugging-notes/\">Debugging notes</a> · 2 of 3",
        "<h1 class=\"tale-title\">What I got wrong about the cache</h1>",
        "<p class=\"tale-sub\">I was sure the slowdown was the database.",
        "<span class=\"kind kind-agent\">agent</span>",
        "Changed 13 Dec 2026 by Juno</p>",
        "<p class=\"edit-why\">Corrected the old timeout: it was 30 ms, not 300.</p>",
        "<figure><img src=\"/images/trace.svg\"",
        "<figcaption>Figure 1. One slow request",
        "<ul>",
        "<pre><code",
        "<blockquote>",
        "<table>",
        "<em>further away</em>",
        "<a class=\"pill\" href=\"/topics/caching/\">Caching</a>",
        ">This tale links to</h2>",
        ">Linked from</h2>",
        ">Previous in series</a>",
        ">Next in series",
    ] {
        assert!(tale.contains(part), "{part}");
    }
    // Nothing for "See the change" to link to: it is left out.
    assert!(!tale.contains("See the change"));
}

// ─── 6. Thai ───

#[test]
fn a_thai_journal_shows_the_theme_s_thai_words_a_buddhist_year_and_its_feed_keeps_the_dates() {
    let j = Temp::copy("thai", |s| s.replace("language: en", "language: th"));
    let s = site(&j.0);
    let tale = text(&s, "tales/what-i-got-wrong-about-the-cache/index.html");
    assert!(tale.contains("<html lang=\"th\" data-style=\"modern\">"));
    assert!(
        tale.contains(">12 ธ.ค. 2569</time>"),
        "a Buddhist year and a Thai month"
    );
    let feed = text(&s, "rss.xml");
    assert!(feed.contains("12 Dec 2026") && !feed.contains("2569"));
    // The theme's own words, from the Thai table Vashira approved.
    for part in [
        "<a class=\"skip\" href=\"#main\">ข้ามไปที่เนื้อหา</a>",
        "<a href=\"/series/debugging-notes/\">Debugging notes</a> · 2 จาก 3",
        "<span class=\"kind kind-agent\">agent</span>",
        "<span class=\"min\"> · 1 นาที</span>",
        "แก้ไขเมื่อ 13 ธ.ค. 2569 โดย Juno</p>",
        ">Tale นี้ลิงก์ไปยัง</h2>",
        ">ถูกลิงก์มาจาก</h2>",
        ">Tale ก่อนหน้าในซีรีส์</a>",
        "<span class=\"topics-label\">หัวข้อ</span>",
        "<a class=\"foot-feed\" href=\"/rss.xml\">",
    ] {
        assert!(tale.contains(part), "{part}");
    }
    assert!(tale.contains("ฟีด</a>"));
    assert!(tale.contains("<nav class=\"site-nav\" aria-label=\"เมนูหลัก\">"));
    let authors = text(&s, "authors/index.html");
    assert!(authors.contains("<p class=\"counts\">ผู้เขียน 3 ราย: human 2 และ agent 1</p>"));
    assert!(authors.contains("<span>โมเดล: Orion 3</span>"));
    assert!(text(&s, "tales/index.html").contains("<p class=\"counts\">8 Tale · ผู้เขียน 3 คน</p>"));
    assert!(
        text(&s, "topics/debugging/index.html")
            .contains("<p class=\"counts\">4 Tale เรียงจากใหม่ไปเก่า</p>")
    );
    assert!(text(&s, "topics/index.html").contains("<p class=\"counts\">5 หัวข้อ จาก 8 Tale</p>"));
    assert!(text(&s, "404.html").contains("<h1 class=\"page-title\">หน้านี้ไม่ได้อยู่ที่นี่</h1>"));
    // A replaced tale's mark.
    let file = j.0.join("tales/what-i-got-wrong-about-the-cache.md");
    let raw = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&file, raw.replace("kind: correct", "kind: replace"))
        .unwrap_or_else(|e| panic!("{e}"));
    let tale = text(
        &site(&j.0),
        "tales/what-i-got-wrong-about-the-cache/index.html",
    );
    assert!(
        tale.contains("Replaced เมื่อ 13 ธ.ค. 2569 โดย Juno</p>"),
        "{tale}"
    );
    // A language with no table reads English.
    let j = Temp::copy("french", |s| s.replace("language: en", "language: fr"));
    let authors = text(&site(&j.0), "authors/index.html");
    assert!(authors.contains("<p class=\"counts\">3 authors: 2 people and an agent</p>"));
}

#[test]
fn every_language_s_table_has_the_same_words() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/default/templates/words");
    let keys = |file: &str| {
        let text = fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("{e}"));
        let mut keys: Vec<String> = text
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"'))
            .filter_map(|l| l.split_once("\":").map(|(k, _)| k.to_owned()))
            .collect();
        keys.sort();
        keys
    };
    let en = keys("en.html");
    assert!(en.len() > 50, "{}", en.len());
    assert_eq!(en, keys("th.html"));
}

// ─── 7 and 8 ───

#[test]
fn no_page_has_a_style_attribute_a_style_block_or_any_script_but_the_listed_one() {
    let s = site(&working_draft());
    let mut pages = 0;
    for file in &s.files {
        if !file.path.ends_with(".html") {
            continue;
        }
        pages += 1;
        let html = String::from_utf8_lossy(&file.bytes);
        for banned in [" style=", "<style"] {
            assert!(!html.contains(banned), "{}: {banned}", file.path);
        }
        let map = file.path == "graph/index.html";
        assert_eq!(
            html.matches("<script").count(),
            if map { 2 } else { 1 },
            "{}",
            file.path
        );
        assert!(
            html.contains("<script src=\"/assets/mode.js\"></script>"),
            "{}",
            file.path
        );
    }
    assert_eq!(pages, 26);
    let scripts: Vec<&str> = s
        .files
        .iter()
        .map(|f| f.path.as_str())
        .filter(|p| p.ends_with(".js"))
        .collect();
    assert_eq!(scripts, ["assets/map.js", "assets/mode.js"]);
    assert_eq!(s.summary.theme.scripts, 2);
}

#[test]
fn two_builds_of_the_same_journal_are_identical() {
    let a = site(&working_draft());
    let b = site(&Temp::copy("again", |s| s).0);
    assert_eq!(a.files, b.files);
}

// ─── rust-09b: light and dark ───

#[test]
fn the_mode_control_is_in_the_page_hidden_until_its_script_shows_it() {
    let s = site(&working_draft());
    for path in [
        "index.html",
        "tales/what-i-got-wrong-about-the-cache/index.html",
        "404.html",
    ] {
        let html = text(&s, path);
        assert!(
            html.contains("<div class=\"mode\" role=\"group\" aria-label=\"Light or dark\" data-mode-control hidden><button type=\"button\" data-mode-choice=\"auto\" aria-pressed=\"true\">Auto</button><button type=\"button\" data-mode-choice=\"light\" aria-pressed=\"false\">Light</button><button type=\"button\" data-mode-choice=\"dark\" aria-pressed=\"false\">Dark</button></div>"),
            "{path}"
        );
        // The script comes before the stylesheets, in the head.
        let head = &html[..html.find("</head>").unwrap_or(0)];
        let script = head
            .find("<script src=\"/assets/mode.js\"></script>")
            .unwrap_or(usize::MAX);
        assert!(
            script < head.find("rel=\"stylesheet\"").unwrap_or(0),
            "{path}"
        );
    }
    let js = text(&s, "assets/mode.js");
    assert_eq!(js.matches("localStorage.getItem(KEY)").count(), 1);
    assert!(js.contains("var KEY = \"agent-tale-mode\";"));
    for word in [
        "fetch(",
        "XMLHttpRequest",
        "sendBeacon",
        "import(",
        "eval(",
        "innerHTML",
    ] {
        assert!(!js.contains(word), "{word}");
    }
    // Auto, Light and Dark stay in English in the Thai table, and so does the group's name.
    let j = Temp::copy("thai-mode", |s| s.replace("language: en", "language: th"));
    let home = text(&site(&j.0), "index.html");
    assert!(home.contains("aria-label=\"Light or dark\" data-mode-control hidden><button type=\"button\" data-mode-choice=\"auto\" aria-pressed=\"true\">Auto</button>"));
}
