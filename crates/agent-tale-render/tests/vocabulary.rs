//! The journal's vocabulary (rust-16, D42): `spotlight`, `greeting`, `about`, `elsewhere` and
//! `calendar`, read from the settings, given to every template, and said when the theme does not
//! show them. Each journal here is made in a temporary folder with the tiny test theme, which
//! prints `site`'s words on one line (`words=`).

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_render::journal::{self, Failure, Options, SiteFiles};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-vocabulary-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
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

/// The theme's `supports`, when a test needs the theme to show the words.
const SHOWS_ALL: &str = "supports:\n  spotlight: true\n  greeting: true\n  about: true\n  elsewhere: true\n  languages: [en, th]\n";

/// A journal with one tale, an author and the test theme, and these settings after the title
/// and address. `shows`: the theme's `supports`, written in place of its own.
fn journal(name: &str, settings: &str, shows: &str) -> Temp {
    let j = Temp::new(name);
    j.write(
        "agent-tale.yaml",
        &format!("title: Test Journal\naddress: https://journal.example\n{settings}"),
    );
    j.write(
        "tales/welcome.md",
        "---\ntitle: Welcome\ndate: 2026-04-04\nauthor: ann\n---\nFirst words.\n",
    );
    j.write(
        "authors/ann.md",
        "---\nname: Ann\nkind: human\n---\nAnn writes.\n",
    );
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme"),
        &j.0.join("theme"),
    );
    if !shows.is_empty() {
        let file = fs::read_to_string(j.0.join("theme/theme.yaml")).unwrap_or_default();
        let at = file.find("supports:").unwrap_or(file.len());
        let rest = file[at..]
            .find("\noptions:")
            .map_or("", |o| &file[at + o + 1..]);
        j.write("theme/theme.yaml", &format!("{}{shows}{rest}", &file[..at]));
    }
    j
}

fn site(j: &Temp) -> SiteFiles {
    journal::site(&j.0, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn text(site: &SiteFiles, path: &str) -> String {
    let file = site
        .get(path)
        .unwrap_or_else(|| panic!("no {path} in the site"));
    String::from_utf8(file.bytes.clone()).unwrap_or_else(|e| panic!("{e}"))
}

fn field(html: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    html.lines()
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("no {name}= in {html}"))
        .to_owned()
}

fn warnings(site: &SiteFiles) -> Vec<String> {
    site.summary
        .warnings
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn errors(j: &Temp) -> Vec<String> {
    match journal::site(&j.0, &Options::default()) {
        Err(Failure::Problems(report)) => report.errors.iter().map(ToString::to_string).collect(),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("the build did not stop"),
    }
}

const WORDS: &str = "spotlight:
  title: <b>Tracker</b>
  link: {label: See it, to: \"https://tracker.example/\"}
greeting: {headline: \"Hi & welcome\"}
about:
  title: About us
  text: |
    First paragraph,
    still the first.

    Second.
elsewhere:
  - {label: GitHub, name: someone, to: \"https://github.com/someone\"}
  - {label: Feed, to: /rss.xml}
";

#[test]
fn every_word_reaches_every_template_as_text() {
    let j = journal("words", WORDS, SHOWS_ALL);
    let s = site(&j);
    assert!(warnings(&s).is_empty(), "{:?}", warnings(&s));
    assert_eq!(
        field(&text(&s, "tales/welcome/index.html"), "words"),
        "|gregorian|&lt;b&gt;Tracker&lt;/b&gt;|https://tracker.example/|Hi &amp; welcome|First paragraph, still the first./Second.|GitHub:someone:https://github.com/someone;Feed::/rss.xml;"
    );
    // Markup in a value is text: escaped, never a tag.
    for file in &s.files {
        if file.path.ends_with(".html") {
            assert!(
                !String::from_utf8_lossy(&file.bytes).contains("<b>Tracker"),
                "{}",
                file.path
            );
        }
    }
}

#[test]
fn a_spotlight_picture_must_be_a_file_of_the_journal() {
    let settings = "spotlight:\n  title: T\n  link: {label: Go, to: /}\n  picture: /images/board.png\n  picture_dark: /images/board-night.png\n  picture_alt: A board.\n";
    let j = journal("picture-missing", settings, SHOWS_ALL);
    j.write("public/images/board.png", "a picture\n");
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: spotlight.picture_dark: /images/board-night.png is not a file in public/; put the picture there"
        ]
    );
    j.write("public/images/board-night.png", "a picture\n");
    site(&j);
    // The narrow pictures, each a file of the journal too.
    let narrow = format!(
        "{}  picture_narrow: /images/board-narrow.png\n  picture_narrow_dark: /images/board-narrow-night.png\n",
        settings.trim_end_matches("  picture_alt: A board.\n")
    ) + "  picture_alt: A board.\n";
    j.write(
        "agent-tale.yaml",
        &format!("title: Test Journal\naddress: https://journal.example\n{narrow}"),
    );
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: spotlight.picture_narrow: /images/board-narrow.png is not a file in public/; put the picture there",
            "agent-tale.yaml: spotlight.picture_narrow_dark: /images/board-narrow-night.png is not a file in public/; put the picture there",
        ]
    );
    j.write("public/images/board-narrow.png", "a picture\n");
    j.write("public/images/board-narrow-night.png", "a picture\n");
    site(&j);
}

#[test]
fn a_word_the_theme_does_not_show_is_a_warning_not_an_error() {
    // The test theme shows none of the four.
    let j = journal("not-shown", WORDS, "");
    let s = site(&j);
    assert_eq!(
        warnings(&s),
        [
            "agent-tale.yaml: spotlight: the theme test-theme does not show a spotlight, so readers will not see it; it is kept for a theme that does",
            "agent-tale.yaml: greeting: the theme test-theme does not show a greeting, so readers will not see it; it is kept for a theme that does",
            "agent-tale.yaml: about: the theme test-theme does not show what a journal is (about), so readers will not see it; it is kept for a theme that does",
            "agent-tale.yaml: elsewhere: the theme test-theme does not show a journal's other places (elsewhere), so readers will not see it; it is kept for a theme that does",
        ]
    );
    // Shown, or not said: no warning.
    assert!(warnings(&site(&journal("shown", WORDS, SHOWS_ALL))).is_empty());
    assert!(warnings(&site(&journal("unsaid", "", ""))).is_empty());
}

#[test]
fn a_language_the_theme_has_no_words_in_is_a_warning() {
    let s = site(&journal("french", "language: fr\n", ""));
    assert_eq!(
        warnings(&s),
        [
            "agent-tale.yaml: language: the theme test-theme has its own words in en, th only, not in fr; its pages show its words in those"
        ]
    );
    // A tag the theme has, or its first part.
    assert!(warnings(&site(&journal("thai", "language: th-TH\n", ""))).is_empty());
}

#[test]
fn a_thai_journal_shows_the_buddhist_era_and_thai_months_and_machines_get_the_dates_as_they_are() {
    let j = journal("thai-dates", "language: th\n", "");
    let s = site(&j);
    let tale = text(&s, "tales/welcome/index.html");
    assert_eq!(field(&tale, "date"), "4 เม.ย. 2569");
    assert_eq!(field(&tale, "iso"), "2026-04-04T00:00:00.000Z");
    assert!(field(&tale, "words").starts_with("|buddhist|"));
    let feed = text(&s, "rss.xml");
    assert!(feed.contains("Sat, 04 Apr 2026"), "{feed}");
    assert!(!feed.contains("2569") && !feed.contains("เม.ย."));
    let sitemap = text(&s, "sitemap.xml");
    assert!(sitemap.contains("2026-04-04"), "{sitemap}");
    assert!(!sitemap.contains("2569"));
    // Each calendar, set or left out.
    for (settings, date) in [
        ("", "4 Apr 2026"),
        ("calendar: buddhist\n", "4 Apr 2569"),
        ("language: th\ncalendar: gregorian\n", "4 เม.ย. 2026"),
    ] {
        let s = site(&journal("calendars", settings, ""));
        assert_eq!(
            field(&text(&s, "tales/welcome/index.html"), "date"),
            date,
            "{settings}"
        );
    }
    assert_eq!(
        errors(&journal("julian", "calendar: julian\n", "")),
        ["agent-tale.yaml: calendar: must be gregorian or buddhist, not \"julian\""]
    );
}

#[test]
fn a_picture_from_another_site_in_an_author_s_words_names_the_author_file() {
    let j = journal("author-picture", "", "");
    j.write(
        "authors/ann.md",
        "---\nname: Ann\nkind: human\n---\nAnn writes.\n\n![Ann](https://pictures.example/ann.png)\n",
    );
    assert_eq!(
        errors(&j),
        [
            "authors/ann.md: shows a picture from another site, https://pictures.example/ann.png; a page loads pictures only from the journal's own site, so put the picture in the journal (in public/) and link to it there"
        ]
    );
}

#[test]
fn two_builds_of_a_journal_with_every_word_are_identical() {
    let settings = format!("{WORDS}language: th\n");
    let a = site(&journal("same-a", &settings, SHOWS_ALL));
    let b = site(&journal("same-b", &settings, SHOWS_ALL));
    assert_eq!(a.files, b.files);
}
