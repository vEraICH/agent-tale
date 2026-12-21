//! The theme engine (rust-15; D40, D41; `docs/theme.md`): a theme describes itself in
//! `theme.yaml`, a journal chooses its options in `theme:`, every template gets `theme`, the
//! engine writes the security header into every page, and a build checks the pages it writes.
//! Each journal here is made in a temporary folder with the tiny test theme.

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_render::journal::{self, Failure, Options, SiteFiles};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-theme-engine-{name}-{}",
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
    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.0.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
    }
    /// Change the theme's `base.html`: `head` at the end of its head, `body` at the start of its
    /// body.
    fn base(&self, head: &str, body: &str) {
        let base = self.read("theme/templates/base.html");
        let changed = base
            .replacen("</title></head>", &format!("</title>{head}</head>"), 1)
            .replacen("<body>", &format!("<body>{body}"), 1);
        assert_ne!(base, changed);
        self.write("theme/templates/base.html", &changed);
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

const POLICY: &str = "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'";

fn header() -> String {
    format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">")
}

/// A journal with two tales in a series, an author and the test theme, so every one of the ten
/// templates writes a page; and these settings after the title and address.
fn journal(name: &str, settings: &str) -> Temp {
    let j = Temp::new(name);
    j.write(
        "agent-tale.yaml",
        &format!("title: Test Journal\naddress: https://journal.example\n{settings}"),
    );
    j.write(
        "tales/welcome.md",
        "---\ntitle: Welcome\ndate: 2026-04-01\nauthor: ann\nseries: Pair\nseriesOrder: 1\n---\nFirst words.\n",
    );
    j.write(
        "tales/next.md",
        "---\ntitle: Next\ndate: 2026-04-02\nseries: Pair\nseriesOrder: 2\n---\nSee [[welcome]].\n",
    );
    j.write(
        "authors/ann.md",
        "---\nname: Ann\nkind: human\n---\nAnn writes.\n",
    );
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme"),
        &j.0.join("theme"),
    );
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

fn warnings(site: &SiteFiles) -> Vec<String> {
    site.summary
        .warnings
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The errors a build stops with, as the program shows them.
fn errors(j: &Temp) -> Vec<String> {
    match journal::site(&j.0, &Options::default()) {
        Err(Failure::Problems(report)) => report.errors.iter().map(ToString::to_string).collect(),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("the build did not stop"),
    }
}

/// The pages made from the theme's templates.
fn template_pages(site: &SiteFiles) -> Vec<(String, String)> {
    site.files
        .iter()
        .filter(|f| f.path.ends_with(".html"))
        .map(|f| {
            (
                f.path.clone(),
                String::from_utf8_lossy(&f.bytes).into_owned(),
            )
        })
        .collect()
}

/// What the test theme prints of `theme`. A switch prints as `True` or `False`, as every true
/// or false value does in a template; a theme tests it with `{% if %}`.
fn theme_line(html: &str) -> &str {
    html.lines()
        .find_map(|l| l.strip_prefix("theme="))
        .unwrap_or_else(|| panic!("no theme line: {html}"))
}

// ─── 1. A theme describes itself ───

#[test]
fn a_theme_with_no_description_is_refused_with_what_to_fix() {
    let j = journal("no-description", "");
    fs::remove_file(j.0.join("theme/theme.yaml")).unwrap_or_else(|e| panic!("{e}"));
    let errors = errors(&j);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0],
        format!(
            "the theme could not be loaded: {}/theme/theme.yaml: is missing; a theme describes itself in theme.yaml, at the top of its folder, with at least its name, its version and `contract: 1` (see docs/theme.md)",
            j.0.display()
        )
    );
}

#[test]
fn a_description_that_breaks_a_rule_names_its_file_and_key() {
    let j = journal("bad-description", "");
    j.write(
        "theme/theme.yaml",
        "name: Test Theme\nversion: \"1.0\"\ncontract: 2\nsupports: {dark: maybe}\noptions:\n  width: {text: wide}\n",
    );
    let at = format!(
        "the theme could not be loaded: {}/theme/theme.yaml: ",
        j.0.display()
    );
    let errors: Vec<String> = errors(&j)
        .iter()
        .map(|e| e.strip_prefix(&at).unwrap_or(e).to_owned())
        .collect();
    assert_eq!(
        errors,
        [
            "name: must be one word of lowercase letters, digits and -, starting with a letter, such as my-theme",
            "version: must be three numbers, such as 1.0.0",
            "contract: is 2, and this engine knows contract 1 only; the theme needs an engine that knows its contract, or a version written for contract 1",
            "supports.dark: must be true or false",
            "options.width: must be a choice (`choices` and `default`) or a switch (`switch: true` or `switch: false`)",
        ]
    );
}

#[test]
fn a_key_the_description_does_not_have_is_a_warning() {
    let j = journal("description-typo", "");
    let file = j.read("theme/theme.yaml");
    j.write("theme/theme.yaml", &format!("{file}colours: [red]\n"));
    let s = site(&j);
    assert_eq!(
        warnings(&s),
        [format!(
            "{}/theme/theme.yaml: colours: is not a key a theme's description has; it is ignored",
            j.0.display()
        )]
    );
}

#[test]
fn every_template_gets_the_theme_s_name_version_options_and_supports() {
    let j = journal("theme-value", "");
    let s = site(&j);
    let pages = template_pages(&s);
    // A page from each of the ten templates.
    let paths: Vec<&str> = pages.iter().map(|(p, _)| p.as_str()).collect();
    for path in [
        "index.html",
        "tales/welcome/index.html",
        "tales/index.html",
        "topics/index.html",
        "authors/index.html",
        "authors/ann/index.html",
        "series/index.html",
        "series/pair/index.html",
        "graph/index.html",
        "404.html",
    ] {
        assert!(paths.contains(&path), "{path}: {paths:?}");
    }
    for (path, html) in &pages {
        assert_eq!(
            theme_line(html),
            "test-theme|0.1.0|plain|False|False|False|en,th",
            "{path}"
        );
    }
}

// ─── 2. The journal's choices ───

#[test]
fn a_good_value_reaches_every_template() {
    let j = journal("good-value", "theme:\n  style: loud\n  robot: true\n");
    let s = site(&j);
    assert!(warnings(&s).is_empty(), "{:?}", warnings(&s));
    for (path, html) in template_pages(&s) {
        assert_eq!(
            theme_line(&html),
            "test-theme|0.1.0|loud|True|False|False|en,th",
            "{path}"
        );
    }
}

#[test]
fn a_value_outside_an_option_s_list_is_an_error_naming_the_allowed_words() {
    let j = journal("bad-value", "theme:\n  style: shouty\n  robot: \"yes\"\n");
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: theme.robot: is a switch: true or false, not \"yes\"",
            "agent-tale.yaml: theme.style: must be one of plain or loud, not \"shouty\"",
        ]
    );
}

#[test]
fn an_option_the_theme_does_not_have_is_a_warning_and_is_ignored() {
    let j = journal("unknown-option", "theme:\n  colour: red\n");
    let s = site(&j);
    assert_eq!(
        warnings(&s),
        [
            "agent-tale.yaml: theme.colour: the theme test-theme has no option of this name; it is ignored"
        ]
    );
    assert_eq!(
        theme_line(&text(&s, "index.html")),
        "test-theme|0.1.0|plain|False|False|False|en,th"
    );
}

#[test]
fn an_option_left_out_gets_its_default() {
    let j = journal("left-out", "theme:\n  style: loud\n");
    let s = site(&j);
    assert_eq!(
        theme_line(&text(&s, "tales/welcome/index.html")),
        "test-theme|0.1.0|loud|False|False|False|en,th"
    );
}

#[test]
fn extra_is_an_error_that_says_where_its_values_go() {
    let j = journal("extra", "extra:\n  note: gone\n");
    let errors = errors(&j);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("agent-tale.yaml: extra: is no longer a setting. What the journal says goes to one of spotlight, greeting, about or elsewhere; how its theme looks goes to theme:"),
        "{errors:?}"
    );
}

#[test]
fn a_script_the_description_does_not_list_is_an_error() {
    let j = journal("unlisted-script", "");
    j.write("theme/assets/js/app.js", "console.log(1);\n");
    j.write("theme/generated/made.js", "x\n");
    assert_eq!(
        errors(&j),
        [
            format!(
                "the theme could not be loaded: {}/theme/assets/js/app.js: is a script, and theme.yaml does not list it; every script a theme ships is listed in its scripts",
                j.0.display()
            ),
            format!(
                "the theme could not be loaded: {}/theme/generated/made.js: is a script, and theme.yaml does not list it; every script a theme ships is listed in its scripts",
                j.0.display()
            ),
        ]
    );
}

#[test]
fn a_listed_script_that_does_not_exist_is_an_error() {
    let j = journal("missing-script", "");
    let file = j.read("theme/theme.yaml");
    j.write("theme/theme.yaml", &format!("{file}scripts: [gone.js]\n"));
    assert_eq!(
        errors(&j),
        [format!(
            "the theme could not be loaded: {}/theme/theme.yaml: scripts: gone.js is listed, but the theme has no assets/gone.js",
            j.0.display()
        )]
    );
}

#[test]
fn a_listed_script_is_shipped_and_may_be_loaded() {
    let j = journal("listed-script", "");
    let file = j.read("theme/theme.yaml");
    j.write("theme/theme.yaml", &format!("{file}scripts: [js/app.js]\n"));
    j.write("theme/assets/js/app.js", "console.log(1);\n");
    j.base("<script src=\"/assets/js/app.js\" defer></script>", "");
    let s = site(&j);
    assert!(s.get("assets/js/app.js").is_some());
    assert_eq!(s.summary.theme.name, "test-theme");
    assert_eq!(s.summary.theme.version, "0.1.0");
    assert_eq!(s.summary.theme.scripts, 1);
}

// ─── 4. The engine writes the header ───

#[test]
fn every_html_page_of_a_built_site_has_exactly_one_header_with_the_fixed_policy() {
    let j = journal(
        "one-header",
        "redirects:\n  - {from: /posts/welcome, to: /tales/welcome/}\n  - {from: /old/feed.xml, to: /rss.xml}\n",
    );
    let s = site(&j);
    let header = header();
    let html: Vec<&agent_tale_render::OutputFile> = s
        .files
        .iter()
        .filter(|f| f.path.ends_with(".html") || f.path == "old/feed.xml")
        .collect();
    let paths: Vec<&str> = html.iter().map(|f| f.path.as_str()).collect();
    for needed in [
        "404.html",
        "index.html",
        "posts/welcome/index.html",
        "old/feed.xml",
    ] {
        assert!(paths.contains(&needed), "{needed}: {paths:?}");
    }
    for file in html {
        let page = String::from_utf8_lossy(&file.bytes);
        assert_eq!(
            page.matches("Content-Security-Policy").count(),
            1,
            "{}",
            file.path
        );
        // Early in the head: before anything in it but the charset.
        let head = page
            .find("<head>")
            .unwrap_or_else(|| panic!("{}", file.path));
        let at = page
            .find(&header)
            .unwrap_or_else(|| panic!("{}: {page}", file.path));
        let between = &page[head + "<head>".len()..at];
        assert!(
            between.trim().is_empty() || between.trim() == "<meta charset=\"utf-8\">",
            "{}: {between:?}",
            file.path
        );
    }
}

// ─── 5. A theme brings no header of its own ───

#[test]
fn a_theme_that_brings_its_own_header_is_refused_naming_the_template() {
    // Only in the not-found page, so the message must name that template.
    let j = journal("own-header", "");
    let page = j.read("theme/templates/not-found.html");
    j.write(
        "theme/templates/not-found.html",
        &page.replacen(
            "{% block main %}",
            "{% block main %}<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\">",
            1,
        ),
    );
    assert_eq!(
        errors(&j),
        [
            "the theme could not write a page: not-found.html: writes its own Content-Security-Policy; the engine writes the security header into every page, so a theme must not (remove it from the template, or from one it extends or includes)"
        ]
    );
}

#[test]
fn a_page_with_no_head_for_the_header_is_refused_naming_the_template() {
    let j = journal("no-head", "");
    j.write(
        "theme/templates/topics.html",
        "<!doctype html><p>Topics</p>",
    );
    assert_eq!(
        errors(&j),
        [
            "the theme could not write a page: topics.html: writes <p> before <head>; the security header must come first in the page, so only the doctype, comments and <html> may come before <head>"
        ]
    );
}

// ─── 6. The checks of the built pages: one rule each ───

/// The errors for a theme whose `base.html` has `head` and `body` added, each as `line:
/// message`. A mistake in `base.html` is on every page, at the same line: one error for all of
/// them, naming the first page and how many more.
fn caught(name: &str, head: &str, body: &str) -> Vec<String> {
    let j = journal(name, "");
    j.base(head, body);
    let pages = site_pages(name);
    let errors = errors(&j);
    let more = format!(" (and on {} more pages): ", pages - 1);
    errors
        .iter()
        .map(|e| {
            let rest = e
                .strip_prefix("the built page ")
                .and_then(|r| r.split_once(", line "))
                .map(|(_, r)| r)
                .unwrap_or_else(|| panic!("{e}"));
            let (line, message) = rest
                .split_once(more.as_str())
                .unwrap_or_else(|| panic!("not on every page: {e}"));
            format!("{line}: {message}")
        })
        .collect()
}

/// How many pages the test journal's build writes from templates.
fn site_pages(name: &str) -> usize {
    template_pages(&site(&journal(&format!("{name}-count"), ""))).len()
}

#[test]
fn a_script_with_code_or_an_event_attribute_is_caught() {
    assert_eq!(
        caught("inline-script", "<script>alert(1)</script>", ""),
        [
            "3: a <script> with code in it; a theme's code is in its script files, listed in theme.yaml"
        ]
    );
    assert_eq!(
        caught("event", "", "<a href=\"/\" onClick=\"go()\">x</a>"),
        [
            "8: <a> has an event attribute, onclick; a page runs no code of its own: a theme's code is in its script files"
        ]
    );
}

#[test]
fn a_style_block_or_a_style_attribute_is_caught() {
    assert_eq!(
        caught("style-block", "<style>p { color: red }</style>", ""),
        [
            "3: a <style> block; a page has no style of its own: a theme's style is in its stylesheets"
        ]
    );
    assert_eq!(
        caught("style-attribute", "", "<p style=\"color: red\">x</p>"),
        [
            "8: <p> has a style attribute; a page has no style of its own: a theme's style is in its stylesheets"
        ]
    );
}

#[test]
fn a_script_that_is_not_a_listed_file_is_caught() {
    assert_eq!(
        caught(
            "unlisted-src",
            "<script src=\"/assets/site.css\"></script><script src=\"../../tales/welcome.md\"></script>",
            ""
        ),
        [
            "3: loads /assets/site.css, which is not one of the theme's scripts; every script a page runs is listed in theme.yaml",
            "3: loads ../../tales/welcome.md, which is not one of the theme's scripts; every script a page runs is listed in theme.yaml",
        ]
    );
}

#[test]
fn a_stylesheet_script_frame_object_or_font_from_another_site_is_caught() {
    assert_eq!(
        caught(
            "other-site",
            "<link rel=\"stylesheet\" href=\"https://cdn.example/x.css\"><script src=\"//cdn.example/x.js\"></script><link rel=\"preload\" as=\"font\" href=\"https://fonts.example/f.woff2\" crossorigin>",
            "<iframe src=\"https://video.example/v\"></iframe><object data=\"https://cdn.example/x.swf\"></object>",
        ),
        [
            "3: loads a stylesheet from another site: https://cdn.example/x.css",
            "3: loads a script from another site: //cdn.example/x.js",
            "3: loads a font from another site: https://fonts.example/f.woff2",
            "8: loads a frame from another site: https://video.example/v",
            "8: loads an object from another site: https://cdn.example/x.swf",
        ]
    );
}

#[test]
fn a_font_or_stylesheet_imported_by_the_theme_s_stylesheet_from_another_site_is_caught() {
    let j = journal("css-import", "");
    j.write(
        "theme/assets/site.css",
        "@import url(\"https://fonts.example/css2?family=X\");\n@font-face {\n  font-family: X;\n  src: url(https://fonts.example/x.woff2) format(\"woff2\");\n}\n",
    );
    assert_eq!(
        errors(&j),
        [
            "the built stylesheet assets/site.css, line 1: imports a stylesheet from another site: https://fonts.example/css2?family=X",
            "the built stylesheet assets/site.css, line 4: loads a font from another site: https://fonts.example/x.woff2",
        ]
    );
}

#[test]
fn a_base_element_or_a_javascript_address_is_caught() {
    assert_eq!(
        caught("base", "<base href=\"https://elsewhere.example/\">", ""),
        ["3: a <base> element; it would change where every address in the page leads"]
    );
    assert_eq!(
        caught(
            "javascript",
            "",
            "<a href=\"&#106;avascript:alert(1)\">x</a>"
        ),
        [
            "8: <a> has a javascript: address in href; an address leads somewhere, it does not run code"
        ]
    );
}

#[test]
fn check_says_which_theme_was_used_and_how_many_scripts_it_runs() {
    let j = journal("summary", "");
    let summary = journal::check(&j.0, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(summary.theme.name, "test-theme");
    assert_eq!(summary.theme.scripts, 0);
}

// ─── rust-15a: what the review of rust-15 found ───

#[test]
fn a_script_with_a_capital_letter_extension_must_be_listed() {
    for name in ["EVIL.JS", "Mod.Mjs"] {
        let j = journal(&format!("capital-{}", name.len()), "");
        j.write(&format!("theme/assets/{name}"), "x\n");
        assert_eq!(
            errors(&j),
            [format!(
                "the theme could not be loaded: {}/theme/assets/{name}: is a script, and theme.yaml does not list it; every script a theme ships is listed in its scripts",
                j.0.display()
            )]
        );
        // Listed, it loads, and a page may run it.
        let file = j.read("theme/theme.yaml");
        j.write("theme/theme.yaml", &format!("{file}scripts: [{name}]\n"));
        j.base(
            &format!("<script src=\"/assets/{name}\" defer></script>"),
            "",
        );
        assert_eq!(site(&j).summary.theme.scripts, 1);
    }
}

#[test]
fn a_video_or_sound_from_another_site_is_caught() {
    assert_eq!(
        caught(
            "media",
            "",
            "<video src=\"https://cdn.example/v.mp4\"><track src=\"https://cdn.example/v.vtt\"></video><audio><source src=\"//cdn.example/a.ogg\"></audio>",
        ),
        [
            "8: loads a video or sound from another site: https://cdn.example/v.mp4",
            "8: loads a video or sound from another site: https://cdn.example/v.vtt",
            "8: loads a video or sound from another site: //cdn.example/a.ogg",
        ]
    );
}

#[test]
fn a_manifest_from_another_site_is_caught() {
    assert_eq!(
        caught(
            "manifest",
            "<link rel=\"manifest\" href=\"https://cdn.example/app.webmanifest\">",
            ""
        ),
        ["3: loads a manifest from another site: https://cdn.example/app.webmanifest"]
    );
}

#[test]
fn a_ping_to_another_site_is_caught() {
    assert_eq!(
        caught(
            "ping",
            "",
            "<a href=\"/tales/\" ping=\"/count https://count.example/hit\">x</a><map name=\"m\"><area href=\"/\" ping=\"//count.example/\"></map>",
        ),
        [
            "8: <a> pings another site when it is followed, https://count.example/hit: the header cannot stop it",
            "8: <area> pings another site when it is followed, //count.example/: the header cannot stop it",
        ]
    );
}

#[test]
fn an_svg_use_from_another_site_is_caught() {
    assert_eq!(
        caught(
            "use",
            "",
            "<svg><use href=\"https://icons.example/set.svg#a\"/><use xlink:href=\"#own\"/></svg>",
        ),
        ["8: uses a drawing from another site: https://icons.example/set.svg#a"]
    );
}

#[test]
fn a_refresh_that_sends_the_reader_to_another_site_is_caught() {
    assert_eq!(
        caught(
            "refresh",
            "<meta http-equiv=\"Refresh\" content=\"0; URL='https://elsewhere.example/'\">",
            ""
        ),
        [
            "3: a refresh sends the reader to another site, https://elsewhere.example/: the header cannot stop it"
        ]
    );
    // One inside the journal passes.
    let j = journal("refresh-inside", "");
    j.base(
        "<meta http-equiv=\"refresh\" content=\"600; url=/tales/\">",
        "",
    );
    site(&j);
}

#[test]
fn dns_prefetch_or_preconnect_to_another_site_is_caught() {
    assert_eq!(
        caught(
            "prefetch",
            "<link rel=\"dns-prefetch\" href=\"//fonts.example\"><link rel=\"preconnect\" href=\"https://fonts.example\" crossorigin>",
            ""
        ),
        [
            "3: <link rel=\"dns-prefetch\"> reaches out to another site, //fonts.example: the header cannot stop it, and it tells that site a reader came",
            "3: <link rel=\"preconnect\"> reaches out to another site, https://fonts.example: the header cannot stop it, and it tells that site a reader came",
        ]
    );
}

#[test]
fn the_engine_s_own_redirect_pages_still_pass() {
    // Inside the journal, and to a full address: the settings say where (D30).
    let j = journal(
        "redirects-pass",
        "redirects:\n  - {from: /posts/welcome, to: /tales/welcome/}\n  - {from: /away, to: \"https://elsewhere.example/a\"}\n",
    );
    let s = site(&j);
    assert!(text(&s, "away/index.html").contains("url=https://elsewhere.example/a"));
}

#[test]
fn a_picture_from_another_site_in_a_template_is_caught() {
    assert_eq!(
        caught(
            "picture-template",
            "<link rel=\"icon\" href=\"https://cdn.example/favicon.ico\">",
            "<img src=\"https://pixel.example/p.gif\" alt=\"\"><svg><image href=\"https://cdn.example/a.png\"/></svg><video poster=\"https://cdn.example/p.jpg\"></video><input type=\"image\" src=\"https://cdn.example/go.png\" alt=\"go\">",
        ),
        [
            "3: shows a picture from another site, https://cdn.example/favicon.ico; a page loads pictures only from the journal's own site",
            "8: shows a picture from another site, https://pixel.example/p.gif; a page loads pictures only from the journal's own site",
            "8: shows a picture from another site, https://cdn.example/a.png; a page loads pictures only from the journal's own site",
            "8: shows a picture from another site, https://cdn.example/p.jpg; a page loads pictures only from the journal's own site",
            "8: shows a picture from another site, https://cdn.example/go.png; a page loads pictures only from the journal's own site",
        ]
    );
}

#[test]
fn a_picture_from_another_site_in_a_srcset_is_caught() {
    assert_eq!(
        caught(
            "srcset",
            "",
            "<picture><source srcset=\"/images/a.webp 1x, https://cdn.example/a@2x.webp 2x\"><img src=\"/images/a.png\" srcset=\"//cdn.example/b.png 2x\" alt=\"\"></picture>",
        ),
        [
            "8: shows a picture from another site, https://cdn.example/a@2x.webp; a page loads pictures only from the journal's own site",
            "8: shows a picture from another site, //cdn.example/b.png; a page loads pictures only from the journal's own site",
        ]
    );
}

#[test]
fn a_picture_from_another_site_in_a_tale_names_the_tale_and_what_to_do() {
    let j = journal("picture-tale", "");
    j.write(
        "tales/next.md",
        "---\ntitle: Next\ndate: 2026-04-02\nseries: Pair\nseriesOrder: 2\n---\nSee [[welcome]].\n\n![A chart](https://charts.example/c.png)\n\n![Ours](/images/ours.png)\n",
    );
    assert_eq!(
        errors(&j),
        [
            "tales/next.md: shows a picture from another site, https://charts.example/c.png; a page loads pictures only from the journal's own site, so put the picture in the journal (in public/) and link to it there"
        ]
    );
}

#[test]
fn a_url_in_a_theme_s_stylesheet_that_leads_to_another_site_is_caught() {
    let j = journal("css-url", "");
    j.write(
        "theme/assets/site.css",
        "/* url(https://old.example/x.png) */\nbody { background: url(/images/bg.png); }\n.hero {\n  background-image: url(\"https://pixel.example/p.png\");\n}\n.dot { background: url(data:image/png;base64,iVBOR=); }\n",
    );
    assert_eq!(
        errors(&j),
        [
            "the built stylesheet assets/site.css, line 4: loads a picture or file from another site: https://pixel.example/p.png"
        ]
    );
}

#[test]
fn a_picture_from_the_journal_itself_or_data_and_a_link_away_pass() {
    let j = journal("pictures-pass", "");
    j.write(
        "tales/welcome.md",
        "---\ntitle: Welcome\ndate: 2026-04-01\nauthor: ann\nseries: Pair\nseriesOrder: 1\n---\nFirst words, and [a site of someone else's](https://elsewhere.example/).\n\n![Ours](/images/a.png)\n",
    );
    j.base(
        "<link rel=\"icon\" href=\"/assets/favicon.svg\">",
        "<img src=\"https://journal.example/images/b.png\" srcset=\"/images/b@2x.png 2x\" alt=\"\"><img src=\"data:image/gif;base64,R0lGODlhAQABAAAAACw=\" alt=\"\"><a href=\"https://elsewhere.example/\">away</a>",
    );
    site(&j);
}

#[test]
fn a_journal_s_own_pages_in_public_are_named_and_left_as_they_are() {
    let j = journal("own-pages", "");
    let page = "<!doctype html><p onclick=\"x\">mine</p>\n";
    j.write("public/google1234.html", page);
    j.write("public/old/About.HTM", page);
    j.write("public/notes.txt", "not a page\n");
    let s = site(&j);
    assert_eq!(s.summary.own_pages, ["google1234.html", "old/About.HTM"]);
    assert!(warnings(&s).is_empty(), "{:?}", warnings(&s));
    assert_eq!(text(&s, "google1234.html"), page);
}

// ─── 8. The same journal, the same bytes ───

#[test]
fn two_builds_of_the_same_journal_are_identical() {
    let settings =
        "theme:\n  style: loud\nredirects:\n  - {from: /posts/welcome, to: /tales/welcome/}\n";
    let a = site(&journal("same-a", settings));
    let b = site(&journal("same-b", settings));
    assert!(!a.files.is_empty());
    assert_eq!(a.files, b.files);
}

// ─── rust-09b: files that go with a choice (D44) ───

/// The test theme with a folder of files for each of its two styles.
fn with_style_folders(j: &Temp, assets: &str) {
    let file = j.read("theme/theme.yaml");
    j.write(
        "theme/theme.yaml",
        &file.replace(
            "    default: plain\n",
            &format!("    default: plain\n    assets:\n{assets}"),
        ),
    );
    j.write("theme/assets/style-plain/plain.css", "p { margin: 0; }\n");
    j.write("theme/assets/style-plain/font.woff2", "plain font\n");
    j.write("theme/assets/style-loud/loud.css", "p { margin: 1rem; }\n");
}

const BOTH: &str = "      plain: style-plain/\n      loud: style-loud/\n";

#[test]
fn only_the_chosen_word_s_folder_is_in_the_site() {
    let j = journal("assets-plain", "");
    with_style_folders(&j, BOTH);
    let s = site(&j);
    assert!(s.get("assets/style-plain/plain.css").is_some());
    assert!(s.get("assets/style-plain/font.woff2").is_some());
    assert!(s.get("assets/style-loud/loud.css").is_none());
    // Assets named for no choice are published as before.
    assert!(s.get("assets/site.css").is_some());

    let j = journal("assets-loud", "theme:\n  style: loud\n");
    with_style_folders(&j, BOTH);
    let s = site(&j);
    assert!(s.get("assets/style-loud/loud.css").is_some());
    assert!(s.get("assets/style-plain/plain.css").is_none());
    assert!(s.get("assets/style-plain/font.woff2").is_none());

    // A word left out has no folder of its own; the other's folder goes.
    let j = journal("assets-one", "");
    with_style_folders(&j, "      loud: style-loud/\n");
    let s = site(&j);
    assert!(s.get("assets/style-loud/loud.css").is_none());
    assert!(
        s.get("assets/style-plain/plain.css").is_some(),
        "named for no word: published"
    );
}

#[test]
fn a_bad_assets_is_refused_naming_it() {
    let refused = |name: &str, assets: &str| {
        let j = journal(name, "");
        with_style_folders(&j, assets);
        let at = format!(
            "the theme could not be loaded: {}/theme/theme.yaml: ",
            j.0.display()
        );
        errors(&j)
            .iter()
            .map(|e| e.strip_prefix(&at).unwrap_or(e).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        refused("assets-missing", "      plain: style-gone/\n"),
        [
            "options.style.assets.plain: style-gone/ is not a folder of the theme's assets/, or holds no file"
        ]
    );
    assert_eq!(
        refused("assets-word", "      quiet: style-plain/\n"),
        [
            "options.style.assets.quiet: is not one of the option's choices; it must be one of plain or loud"
        ]
    );
    assert_eq!(
        refused("assets-dots", "      plain: ../templates/\n"),
        [
            "options.style.assets.plain: \"../templates/\" is not a folder under assets/: a path such as style-modern/, with its closing /, no .. and no leading /"
        ]
    );
    assert_eq!(
        refused(
            "assets-twice",
            "      plain: [style-plain/, style-plain/]\n"
        ),
        ["options.style.assets.plain.1: style-plain/ is named twice for this word"]
    );
    let j = journal("assets-switch", "");
    let file = j.read("theme/theme.yaml");
    j.write(
        "theme/theme.yaml",
        &file.replace(
            "    switch: false\n",
            "    switch: false\n    assets: {on: x/}\n",
        ),
    );
    let at = format!(
        "the theme could not be loaded: {}/theme/theme.yaml: ",
        j.0.display()
    );
    assert_eq!(
        errors(&j)
            .iter()
            .map(|e| e.strip_prefix(&at).unwrap_or(e).to_owned())
            .collect::<Vec<_>>(),
        ["options.robot.assets: goes with a choice only: a switch has no files of its own"]
    );
}

#[test]
fn a_page_or_stylesheet_pointing_at_a_file_the_site_does_not_hold_stops_the_build() {
    let j = journal("assets-pointer", "");
    with_style_folders(&j, BOTH);
    j.base(
        "<link rel=\"stylesheet\" href=\"/assets/style-loud/loud.css\">",
        "",
    );
    let caught: Vec<String> = errors(&j);
    assert_eq!(caught.len(), 1, "{caught:?}");
    assert!(
        caught[0].ends_with(": points at /assets/style-loud/loud.css, a file of the theme that this site does not hold: it goes with a choice the journal did not make (assets: in theme.yaml)"),
        "{caught:?}"
    );
    // The chosen word's file is fine.
    let j = journal("assets-pointer-fine", "");
    with_style_folders(&j, BOTH);
    j.base(
        "<link rel=\"stylesheet\" href=\"/assets/style-plain/plain.css\">",
        "",
    );
    site(&j);
    // A published stylesheet that points at a file left out.
    let j = journal("assets-css", "");
    with_style_folders(&j, BOTH);
    j.write(
        "theme/assets/site.css",
        "@import \"/assets/style-loud/loud.css\";\n@font-face { src: url(../assets/style-loud/x.woff2); }\n",
    );
    j.write("theme/assets/style-loud/x.woff2", "x\n");
    let caught = errors(&j);
    assert_eq!(
        caught,
        [
            "the built stylesheet assets/site.css, line 1: points at /assets/style-loud/loud.css, a file of the theme that this site does not hold: it goes with a choice the journal did not make (assets: in theme.yaml)",
            "the built stylesheet assets/site.css, line 2: points at ../assets/style-loud/x.woff2, a file of the theme that this site does not hold: it goes with a choice the journal did not make (assets: in theme.yaml)",
        ]
    );
}

// ─── rust-09b: a tale's cover ───

/// The welcome tale with these frontmatter lines added.
fn with_cover(name: &str, lines: &str) -> Temp {
    let j = journal(name, "");
    let file = j.read("tales/welcome.md");
    j.write(
        "tales/welcome.md",
        &file.replacen("author: ann\n", &format!("author: ann\n{lines}"), 1),
    );
    j
}

#[test]
fn a_cover_needs_its_words_its_file_and_the_journal_s_own_site() {
    let each = |name: &str, lines: &str| {
        let j = with_cover(name, lines);
        j.write("public/images/c.png", "a picture\n");
        errors(&j)
    };
    let one = |errors: Vec<String>, end: &str| {
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("tales/welcome.md: "), "{errors:?}");
        assert!(errors[0].ends_with(end), "{errors:?}");
    };
    one(
        each("cover-no-alt", "cover: /images/c.png\n"),
        "coverAlt: is required with a cover: what the picture shows, in words",
    );
    one(
        each("alt-no-cover", "coverAlt: A picture.\n"),
        "coverAlt: says what a cover shows, and the tale has no cover",
    );
    one(
        each(
            "cover-away",
            "cover: \"https://pictures.example/c.png\"\ncoverAlt: A picture.\n",
        ),
        "never another site",
    );
    let j = with_cover(
        "cover-missing",
        "cover: /images/gone.png\ncoverAlt: A picture.\n",
    );
    assert_eq!(
        errors(&j),
        [
            "tales/welcome.md: cover: /images/gone.png is not a file in public/; put the picture there"
        ]
    );
}

#[test]
fn a_cover_reaches_the_tale_s_page_and_its_rows_and_a_withdrawn_tale_gives_none() {
    let j = with_cover(
        "cover-shown",
        "cover: /images/c.png\ncoverAlt: A harbour & a boat.\n",
    );
    j.write("public/images/c.png", "a picture\n");
    let s = site(&j);
    let page = text(&s, "tales/welcome/index.html");
    assert!(
        page.contains("\ncover=/images/c.png|A harbour &amp; a boat.\n"),
        "{page}"
    );
    let home = text(&s, "index.html");
    assert!(
        home.contains("welcome:/images/c.png|A harbour &amp; a boat.;"),
        "{home}"
    );
    assert!(home.contains("next:|;"));
    // A linked tale's row carries it too: next links welcome, so welcome is linked from next.
    let next = text(&s, "tales/next/index.html");
    assert!(next.contains("\ncover=|\n"));
    assert!(
        next.contains("\nlinked_covers=|welcome:/images/c.png;\n"),
        "{next}"
    );
    // Withdrawn: no cover anywhere.
    let j = with_cover(
        "cover-withdrawn",
        "cover: /images/c.png\ncoverAlt: A harbour.\nrevisions:\n  - date: 2026-04-03T10:00:00Z\n    by: ann\n    kind: withdraw\n    reason: No longer true.\n",
    );
    j.write("public/images/c.png", "a picture\n");
    let s = site(&j);
    assert!(text(&s, "tales/welcome/index.html").contains("\ncover=|\n"));
    assert!(text(&s, "index.html").contains("welcome:|;"));
}

// ─── What every page gets, added for the default theme's news and diary (rust-09c) ───

/// What the new values print, at the start of every page's body.
const FACTS: &str = "\nFACTS series=[{% for s in site.series %}{{ s.slug }}:{{ s.name }}:{{ s.href }}:{{ s.count }}:{{ s.current }};{% endfor %}] authors={{ readout.authors }} first={{ readout.first_tale | date(\"ymd\") if readout.first_tale }} last={{ readout.last_tale | date(\"ymd\") if readout.last_tale }}{% if tale %} parts=[{% for p in tale.series.parts %}{{ p.part }}:{{ p.slug }}:{{ p.current }};{% endfor %}] linked={{ tale.linked_from_count }}/{{ tale.linked_from | length }}{% endif %}{% if home %} rows=[{% for r in home.tales %}{{ r.slug }}:{{ r.linked_from_count }};{% endfor %}]{% endif %} END\n";

/// `site.latest`, on a line of its own.
const LATEST: &str = "\nLATEST [{% for r in site.latest %}{{ r.slug }}{% if r.withdrawn %}(w){% endif %};{% endfor %}]\n";

fn latest(site: &SiteFiles, path: &str) -> String {
    let page = text(site, path);
    let start = page
        .find("LATEST [")
        .unwrap_or_else(|| panic!("{path}: {page}"));
    let end = page[start..]
        .find(']')
        .map_or(page.len(), |e| start + e + 1);
    page[start + 7..end].to_owned()
}

fn facts(site: &SiteFiles, path: &str) -> String {
    let page = text(site, path);
    let start = page
        .find("FACTS ")
        .unwrap_or_else(|| panic!("{path}: {page}"));
    let end = page[start..].find(" END").map_or(page.len(), |e| start + e);
    page[start + 6..end].to_owned()
}

/// The journal of `journal`, with three more tales: one in no series by someone with no file,
/// one withdrawn as the series' third part (by an agent named only in the tale), and a draft,
/// the earliest, by a fourth author.
fn with_series_and_counts(name: &str) -> Temp {
    let j = journal(name, "");
    j.write(
        "tales/solo.md",
        "---\ntitle: Solo\ndate: 2026-04-05\nauthor: Bob\n---\nAlone, after [[welcome]].\n",
    );
    j.write(
        "tales/gone.md",
        "---\ntitle: Gone\ndate: 2026-04-03\nagent: Cy\nseries: Pair\nseriesOrder: 3\nrevisions:\n  - date: 2026-04-04T10:00:00Z\n    by: ann\n    kind: withdraw\n    reason: No longer true.\n---\nIt said [[welcome]].\n",
    );
    j.write(
        "tales/early.md",
        "---\ntitle: Early\ndate: 2026-03-01\nauthor: Dee\nseries: Pair\nseriesOrder: 4\ndraft: true\n---\nNot yet.\n",
    );
    j.base("", &format!("{FACTS}{LATEST}"));
    j
}

#[test]
fn every_page_gets_the_series_the_authors_and_the_first_tale() {
    let j = with_series_and_counts("facts");
    let s = site(&j);
    // The withdrawn tale counts and stands in its series as it does in previous and next; the
    // draft does not, outside dev.
    let none =
        "series=[pair:Pair:/series/pair/:3:False;] authors=3 first=2026-04-01 last=2026-04-05";
    for path in [
        "index.html",
        "tales/index.html",
        "topics/index.html",
        "authors/index.html",
        "authors/ann/index.html",
        "series/index.html",
        "graph/index.html",
        "404.html",
        "tales/solo/index.html",
    ] {
        assert!(
            facts(&s, path).starts_with(none),
            "{path}: {}",
            facts(&s, path)
        );
        // The newest first, the withdrawn tale among them as the list of all tales has it.
        assert_eq!(latest(&s, path), "[solo;gone(w);next;welcome;]", "{path}");
    }
    // The current series: its own page, and a tale in it.
    let current = "series=[pair:Pair:/series/pair/:3:True;]";
    for path in [
        "series/pair/index.html",
        "tales/welcome/index.html",
        "tales/gone/index.html",
    ] {
        assert!(
            facts(&s, path).starts_with(current),
            "{path}: {}",
            facts(&s, path)
        );
    }
    // A tale's series, every part in reading order, the tale itself current.
    assert!(
        facts(&s, "tales/next/index.html")
            .contains(" parts=[1:welcome:False;2:next:True;3:gone:False;] "),
        "{}",
        facts(&s, "tales/next/index.html")
    );
    // A tale in no series has no parts.
    assert!(facts(&s, "tales/solo/index.html").contains(" parts=[] "));
    // How many tales link to a tale: the same tales its page lists as linked from.
    let welcome = facts(&s, "tales/welcome/index.html");
    let shown = welcome
        .rsplit("linked=")
        .next()
        .unwrap_or_default()
        .to_owned();
    let (count, listed) = shown.split_once('/').unwrap_or_default();
    assert_eq!(count, listed, "{welcome}");
    assert!(count.parse::<usize>().unwrap_or(0) >= 2, "{welcome}");
    assert!(
        facts(&s, "index.html").ends_with(&format!("rows=[solo:0;gone:0;next:0;welcome:{count};]")),
        "{}",
        facts(&s, "index.html")
    );

    // With drafts shown (dev), the draft counts as dev shows it.
    let dev_latest = journal::site(
        &j.0,
        &Options {
            drafts: true,
            ..Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        latest(&dev_latest, "404.html"),
        "[solo;gone(w);next;welcome;early;]"
    );
    let dev = journal::site(
        &j.0,
        &Options {
            drafts: true,
            ..Options::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(
        facts(&dev, "index.html")
            .starts_with("series=[pair:Pair:/series/pair/:4:False;] authors=4 first=2026-03-01"),
        "{}",
        facts(&dev, "index.html")
    );
}

#[test]
fn a_journal_with_no_series_gets_none_and_its_tales_no_parts() {
    let j = journal("facts-no-series", "");
    for file in ["tales/welcome.md", "tales/next.md"] {
        let text = j.read(file);
        let without: String = text
            .lines()
            .filter(|l| !l.starts_with("series"))
            .map(|l| format!("{l}\n"))
            .collect();
        j.write(file, &without);
    }
    j.base("", FACTS);
    let s = site(&j);
    for path in [
        "index.html",
        "series/index.html",
        "tales/next/index.html",
        "404.html",
    ] {
        assert!(
            facts(&s, path).starts_with("series=[] authors=1 first=2026-04-01 last=2026-04-02"),
            "{path}: {}",
            facts(&s, path)
        );
    }
    assert!(facts(&s, "tales/next/index.html").contains(" parts=[] linked=0/0"));
    assert!(facts(&s, "tales/welcome/index.html").contains(" parts=[] linked=1/1"));
}

#[test]
fn site_latest_holds_the_five_newest_tales_on_every_page() {
    let j = journal("facts-latest", "");
    for day in 3..=9 {
        j.write(
            &format!("tales/day-{day}.md"),
            &format!("---\ntitle: Day {day}\ndate: 2026-04-0{day}\n---\nWords.\n"),
        );
    }
    j.base("", LATEST);
    let s = site(&j);
    for path in [
        "index.html",
        "tales/day-3/index.html",
        "authors/index.html",
        "404.html",
    ] {
        assert_eq!(
            latest(&s, path),
            "[day-9;day-8;day-7;day-6;day-5;]",
            "{path}"
        );
    }
}

// ─── A tale's own language (D36, rust-09d) ───

/// A tale's `lang`, and each listed tale's, on a line of its own.
const LANGS: &str = "\nLANGS [{% if tale %}tale:{{ tale.lang }};{% endif %}{% for r in site.latest %}{{ r.slug }}:{{ r.lang }};{% endfor %}]\n";

fn langs(site: &SiteFiles, path: &str) -> String {
    let page = text(site, path);
    let start = page
        .find("LANGS [")
        .unwrap_or_else(|| panic!("{path}: {page}"));
    let end = page[start..]
        .find(']')
        .map_or(page.len(), |e| start + e + 1);
    page[start + 6..end].to_owned()
}

fn with_lang(name: &str, welcome: &str, next: &str) -> Temp {
    let j = journal(name, "");
    for (file, lang) in [("tales/welcome.md", welcome), ("tales/next.md", next)] {
        if !lang.is_empty() {
            let text = j.read(file);
            j.write(
                file,
                &text.replacen("---\ntitle:", &format!("---\nlang: {lang}\ntitle:"), 1),
            );
        }
    }
    j
}

#[test]
fn a_tale_s_own_language_reaches_its_page_and_rows_only_when_it_differs() {
    let j = with_lang("lang", "th", "EN");
    j.base("", LANGS);
    let s = site(&j);
    // Thai in an English journal: on its page and its rows. English, in any case: nothing.
    assert_eq!(
        langs(&s, "tales/welcome/index.html"),
        "[tale:th;next:;welcome:th;]"
    );
    assert_eq!(
        langs(&s, "tales/next/index.html"),
        "[tale:;next:;welcome:th;]"
    );
    assert_eq!(langs(&s, "index.html"), "[next:;welcome:th;]");
    // In a Thai journal, the Thai tale is in the journal's language, and the other is not.
    let j = with_lang("lang-thai", "th", "en");
    let settings = j.read("agent-tale.yaml");
    j.write("agent-tale.yaml", &format!("{settings}language: th\n"));
    j.base("", LANGS);
    assert_eq!(langs(&site(&j), "index.html"), "[next:en;welcome:;]");
}

#[test]
fn only_what_a_reader_sees_changes_with_a_tale_s_language() {
    let plain = site(&journal("lang-plain", ""));
    let thai = site(&with_lang("lang-th", "th", ""));
    for file in &plain.files {
        let other = thai
            .get(&file.path)
            .unwrap_or_else(|| panic!("{}", file.path));
        if file.path == "tales/welcome.md" {
            // The markdown copy is the file as written: it differs by the line itself.
            let a = String::from_utf8_lossy(&file.bytes);
            let b = String::from_utf8_lossy(&other.bytes);
            assert_eq!(b.replacen("lang: th\n", "", 1), a);
        } else if !file.path.ends_with(".html") {
            // The feed, llms.txt, graph.json, the sitemap: the same bytes.
            assert_eq!(file.bytes, other.bytes, "{}", file.path);
        }
    }
    assert_eq!(plain.files.len(), thai.files.len());
}

#[test]
fn a_bad_lang_is_an_error_that_names_the_tale() {
    let j = with_lang("lang-bad", "th_TH", "");
    assert_eq!(
        errors(&j),
        ["tales/welcome.md: lang: must be a language tag, such as en or th"]
    );
}

#[test]
fn a_folder_two_words_share_is_published_for_either_and_not_for_a_third() {
    // plain and loud share thai/; a third word, quiet, names its own folder only.
    let shared = "      plain: [style-plain/, thai/]\n      loud: [style-loud/, thai/]\n";
    let with = |name: &str, settings: &str, assets: &str| {
        let j = journal(name, settings);
        with_style_folders(&j, assets);
        j.write("theme/assets/thai/thai.woff2", "thai font\n");
        j
    };
    for (name, style) in [("shared-plain", "plain"), ("shared-loud", "loud")] {
        let j = with(name, &format!("theme:\n  style: {style}\n"), shared);
        let s = site(&j);
        assert!(s.get("assets/thai/thai.woff2").is_some(), "{style}");
        assert_eq!(
            s.get("assets/style-plain/plain.css").is_some(),
            style == "plain"
        );
        assert_eq!(
            s.get("assets/style-loud/loud.css").is_some(),
            style == "loud"
        );
    }
    // Named by a word the journal did not choose, and by no chosen one: left out.
    let j = with(
        "shared-none",
        "theme:\n  style: loud\n",
        "      plain: [style-plain/, thai/]\n",
    );
    let s = site(&j);
    assert!(s.get("assets/thai/thai.woff2").is_none());
    assert!(s.get("assets/style-plain/plain.css").is_none());
}
