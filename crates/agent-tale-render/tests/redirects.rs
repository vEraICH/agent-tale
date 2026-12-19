//! Redirects for old addresses (D30): what the build writes at each, the checks only the build
//! can make, and that a redirect's page is in nothing a machine reads.

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_render::journal::{self, Failure, Options, SiteFiles};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-redirects-{name}-{}",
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

/// A journal with two tales, a public file and the test theme, and these settings after the
/// title and address.
fn journal(name: &str, settings: &str) -> Temp {
    let j = Temp::new(name);
    j.write(
        "agent-tale.yaml",
        &format!("title: Test Journal\naddress: https://journal.example\nlanguage: th\n{settings}"),
    );
    j.write(
        "tales/welcome.md",
        "---\ntitle: Welcome\ndate: 2026-04-01\n---\nFirst words.\n",
    );
    j.write(
        "tales/next.md",
        "---\ntitle: Next\ndate: 2026-04-02\n---\nSee [[welcome]].\n",
    );
    j.write("public/robots-extra.txt", "a file of the journal's own\n");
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

/// The errors a build stops with, as the program shows them.
fn errors(j: &Temp) -> Vec<String> {
    match journal::site(&j.0, &Options::default()) {
        Err(Failure::Problems(report)) => report.errors.iter().map(ToString::to_string).collect(),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("the build did not stop"),
    }
}

const SETTINGS: &str = "redirects:
  - from: /posts/welcome
    to: /tales/welcome/
  - from: /old/feed.xml
    to: /rss.xml
  - from: /elsewhere
    to: https://elsewhere.example/a?b=1#c
  - from: /about.html
    to: /tales/next/#top
";

const POLICY: &str = "default-src 'self'; img-src 'self' https: data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'";

#[test]
fn the_page_for_a_tale_s_old_address() {
    let j = journal("tale", SETTINGS);
    let s = site(&j);
    assert_eq!(
        text(&s, "posts/welcome/index.html"),
        format!(
            "<!DOCTYPE html>
<html lang=\"th\">
<head>
<meta charset=\"utf-8\">
<meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<meta name=\"robots\" content=\"noindex\">
<meta http-equiv=\"refresh\" content=\"0; url=https://journal.example/tales/welcome/\">
<link rel=\"canonical\" href=\"https://journal.example/tales/welcome/\">
<title>This page has moved</title>
</head>
<body>
<p>This page has moved to <a href=\"https://journal.example/tales/welcome/\">https://journal.example/tales/welcome/</a>.</p>
</body>
</html>
"
        )
    );
}

#[test]
fn an_address_with_an_extension_is_written_as_it_is_and_a_full_address_kept_as_written() {
    let j = journal("shapes", SETTINGS);
    let s = site(&j);
    let feed = text(&s, "old/feed.xml");
    assert!(feed.contains("content=\"0; url=https://journal.example/rss.xml\""));
    assert!(s.get("old/feed.xml/index.html").is_none());
    let away = text(&s, "elsewhere/index.html");
    assert!(away.contains("content=\"0; url=https://elsewhere.example/a?b=1#c\""));
    assert!(away.contains("<link rel=\"canonical\" href=\"https://elsewhere.example/a?b=1#c\">"));
    let about = text(&s, "about.html");
    assert!(about.contains("href=\"https://journal.example/tales/next/#top\""));
    // The `.xml` one is warned about: a browser does not follow an HTML page served as XML.
    let warnings: Vec<String> = s.summary.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("agent-tale.yaml: redirects.1.from: /old/feed.xml ends in .xml"),
        "{warnings:?}"
    );
}

#[test]
fn without_the_site_s_address_the_page_points_inside_the_site() {
    let j = journal("no-address", "");
    j.write(
        "agent-tale.yaml",
        "title: Test Journal\nredirects:\n  - {from: /posts/welcome, to: /tales/welcome/}\n",
    );
    let page = text(&site(&j), "posts/welcome/index.html");
    assert!(page.contains("content=\"0; url=/tales/welcome/\""));
    assert!(page.contains("<link rel=\"canonical\" href=\"/tales/welcome/\">"));
    assert!(page.contains("<html lang=\"en\">"));
}

#[test]
fn the_summary_counts_redirects_apart_from_pages() {
    let plain = journal("count-plain", "");
    let with = journal("count-with", SETTINGS);
    let (a, b) = (site(&plain).summary, site(&with).summary);
    assert_eq!(a.redirects, 0);
    assert_eq!(b.redirects, 4);
    assert_eq!(b.pages, a.pages);
    assert_eq!(b.files, a.files + 4);
    assert_eq!(b.tales, a.tales);
}

#[test]
fn a_redirect_s_page_is_in_nothing_a_machine_reads() {
    let j = journal("machines", SETTINGS);
    let s = site(&j);
    for path in ["sitemap.xml", "llms.txt", "rss.xml", "graph.json"] {
        let file = text(&s, path);
        for absent in ["posts/welcome", "old/feed", "elsewhere", "about.html"] {
            assert!(!file.contains(absent), "{absent} in {path}");
        }
    }
    // Nothing else the build writes changes with redirects.
    let plain = site(&journal("machines-plain", ""));
    let redirects = [
        "posts/welcome/index.html",
        "old/feed.xml",
        "elsewhere/index.html",
        "about.html",
    ];
    let others: Vec<_> = s
        .files
        .iter()
        .filter(|f| !redirects.contains(&f.path.as_str()))
        .collect();
    assert_eq!(others, plain.files.iter().collect::<Vec<_>>());
}

#[test]
fn the_same_bytes_on_every_build() {
    let j = journal("again", SETTINGS);
    assert_eq!(site(&j).files, site(&j).files);
    let out = j.0.join("out");
    let options = Options {
        out: Some(out.clone()),
        ..Options::default()
    };
    journal::build(&j.0, &options).unwrap_or_else(|e| panic!("{e:?}"));
    let first = fs::read(out.join("posts/welcome/index.html")).unwrap_or_else(|e| panic!("{e}"));
    journal::build(&j.0, &options).unwrap_or_else(|e| panic!("{e:?}"));
    let second = fs::read(out.join("posts/welcome/index.html")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(first, second);
    assert_eq!(
        first,
        site(&j)
            .get("posts/welcome/index.html")
            .map(|f| f.bytes.clone())
            .unwrap_or_default()
    );
}

#[test]
fn a_redirect_never_replaces_a_page_the_build_writes() {
    for (from, names) in [
        ("/tales/welcome", "/tales/welcome/"),
        ("/tales/welcome/", "/tales/welcome/"),
        ("/tales", "/tales/"),
        ("/tales/welcome.md", "/tales/welcome.md"),
        ("/rss.xml", "/rss.xml"),
        ("/rss.xml/old", "/rss.xml"),
        ("/404.html", "/404.html"),
        ("/assets/site.css", "/assets/site.css"),
        // Capitals: a file system that ignores case would write these over the real pages.
        ("/Tales/Welcome", "/tales/welcome/"),
        ("/TALES/welcome/", "/tales/welcome/"),
        ("/RSS.xml", "/rss.xml"),
        ("/Tales", "/tales/"),
    ] {
        let j = journal(
            "page",
            &format!("redirects:\n  - {{from: {from}, to: /}}\n"),
        );
        assert_eq!(
            errors(&j),
            [format!(
                "agent-tale.yaml: redirects.0.from: {from} collides with {names}, which the build writes; a redirect never replaces real content"
            )],
            "{from}"
        );
    }
}

#[test]
fn a_redirect_never_replaces_a_journal_s_own_file() {
    let j = journal(
        "public",
        "redirects:\n  - {from: /robots-extra.txt, to: /}\n  - {from: /robots-extra.txt/x, to: /}\n",
    );
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: redirects.0.from: /robots-extra.txt collides with public/robots-extra.txt, the journal's own file; a redirect never replaces real content",
            "agent-tale.yaml: redirects.1.from: /robots-extra.txt/x collides with public/robots-extra.txt, the journal's own file; a redirect never replaces real content",
        ]
    );
    let j = journal(
        "public-case",
        "redirects:\n  - {from: /Robots-Extra.TXT, to: /}\n",
    );
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: redirects.0.from: /Robots-Extra.TXT collides with public/robots-extra.txt, the journal's own file; a redirect never replaces real content"
        ]
    );
    // A journal's own file in a folder a redirect would be written over.
    let j = journal("public-folder", "redirects:\n  - {from: /files, to: /}\n");
    j.write("public/files/index.html", "<p>mine</p>\n");
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: redirects.0.from: /files collides with public/files/index.html, the journal's own file; a redirect never replaces real content"
        ]
    );
}

#[test]
fn two_redirects_never_write_one_page() {
    // The same address with and without a final `/` is the settings' own check.
    let j = journal(
        "twice",
        "redirects:\n  - {from: /a, to: /}\n  - {from: /a/, to: /}\n",
    );
    assert_eq!(
        errors(&j),
        ["agent-tale.yaml: redirects.1.from: /a/ is already redirected by redirects.0"]
    );
    // Two addresses whose pages land on one file, or one inside the other: the build's.
    let j = journal(
        "overlap",
        "redirects:\n  - {from: /a, to: /}\n  - {from: /a/index.html, to: /}\n  - {from: /old.html, to: /}\n  - {from: /old.html/x, to: /}\n",
    );
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: redirects.1.from: /a/index.html collides with redirects.0 (/a): one's page would be written at or inside the other's",
            "agent-tale.yaml: redirects.3.from: /old.html/x collides with redirects.2 (/old.html): one's page would be written at or inside the other's",
        ]
    );
    let j = journal(
        "overlap-case",
        "redirects:\n  - {from: /Old.html, to: /}\n  - {from: /old.HTML/x, to: /}\n  - {from: /a, to: /}\n  - {from: /A/Index.html, to: /}\n",
    );
    assert_eq!(
        errors(&j),
        [
            "agent-tale.yaml: redirects.1.from: /old.HTML/x collides with redirects.0 (/Old.html): one's page would be written at or inside the other's",
            "agent-tale.yaml: redirects.3.from: /A/Index.html collides with redirects.2 (/a): one's page would be written at or inside the other's",
        ]
    );
}

#[test]
fn a_redirect_to_nowhere_is_a_warning() {
    let j = journal(
        "nowhere",
        "redirects:\n  - {from: /a, to: /tales/gone/}\n  - {from: /b, to: /tales/welcome}\n  - {from: /c, to: /robots-extra.txt}\n  - {from: /d, to: /a/}\n  - {from: /e, to: /#top}\n  - {from: /f, to: /tales/gone.md}\n",
    );
    let s = site(&j);
    let warnings: Vec<String> = s.summary.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "agent-tale.yaml: redirects.0.to: /tales/gone/ is not a page or file of the built site (a redirect to nowhere)",
            "agent-tale.yaml: redirects.3.to: /a/ is itself redirected by redirects.0; send it to where that one goes",
            "agent-tale.yaml: redirects.5.to: /tales/gone.md is not a page or file of the built site (a redirect to nowhere)",
        ]
    );
    // It is still written; with --strict it stops the build.
    assert!(s.get("a/index.html").is_some());
    let strict = Options {
        strict: true,
        ..Options::default()
    };
    assert!(journal::site(&j.0, &strict).is_err());
}

#[test]
fn hostile_addresses_stop_the_build_at_the_settings() {
    for (from, to) in [
        ("/a", "/tales/x/\\\"><script>alert(1)</script>"),
        ("/a", "javascript:alert(1)"),
        ("/a", "//evil.example/"),
        ("/a", "http://elsewhere.example/"),
        ("/a", "data:text/html,hi"),
        ("/a", "https://elsewhere.example/\\\"onload=\\\"x"),
        ("/../../outside", "/"),
        ("//evil.example/a", "/"),
        ("/a\\\\..\\\\..\\\\b", "/"),
        ("/.agent-tale-site", "/"),
        ("javascript:alert(1)", "/"),
        ("/ol\u{202E}d", "/"),
        ("/a", "/tales/\u{200B}x/"),
        ("/old", "/old/"),
    ] {
        let j = journal(
            "hostile",
            &format!("redirects:\n  - from: \"{from}\"\n    to: \"{to}\"\n"),
        );
        let e = errors(&j);
        assert_eq!(e.len(), 1, "{from} {to}: {e:?}");
        assert!(e[0].starts_with("agent-tale.yaml: redirects.0."), "{e:?}");
        assert!(!j.0.join("_site").exists());
    }
}
