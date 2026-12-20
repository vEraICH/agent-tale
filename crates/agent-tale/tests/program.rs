//! The `agent-tale` program, run as a real program against small journals in the standard
//! layout, each made in a temporary folder with the tiny test theme.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_agent-tale");

/// A temporary folder, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("agent-tale-program-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
    }
    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }
    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap_or(&self.0)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
    }
    fn has(&self, relative: &str) -> bool {
        fs::symlink_metadata(self.path(relative)).is_ok()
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

const SETTINGS: &str = "title: Test Journal\naddress: https://journal.example\nmenu:\n  - { label: Tales, to: /tales/ }\n";

/// A good journal: two tales (b links a), an author, a series, a public file, the theme.
fn journal(name: &str) -> Temp {
    let j = Temp::new(name);
    j.write("agent-tale.yaml", SETTINGS);
    j.write(
        "tales/a.md",
        "---\ntitle: A\ndate: 2026-04-01\nauthor: ann\nseries: Pair\nseriesOrder: 1\n---\nFirst.\n",
    );
    j.write(
        "tales/deeper/b.md",
        "---\ntitle: B\ndate: 2026-04-02\nseries: Pair\nseriesOrder: 2\n---\nSee [[a]].\n",
    );
    j.write(
        "authors/ann.md",
        "---\nname: Ann\nkind: human\n---\nAnn writes.\n",
    );
    j.write("series/pair/series.md", "---\nname: Pair\n---\n");
    j.write("public/images/x.txt", "a picture, in words\n");
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../agent-tale-render/tests/fixtures/theme"),
        &j.path("theme"),
    );
    j
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Run {
    let out = Command::new(BIN)
        .args(args)
        .env_remove("NO_COLOR")
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap_or_default()
}

/// Every file under `dir`, by path, with its bytes.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{e}"))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, fs::read(&path).unwrap_or_default()));
            }
        }
    }
    walk(dir, dir, &mut out);
    out.sort();
    out
}

// ─── A good journal ───

#[test]
fn a_good_journal_builds_into_its_own_site_folder() {
    let j = journal("good");
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("Built 2 tales into "), "{}", r.stderr);
    assert!(r.stderr.contains("with no warnings"), "{}", r.stderr);
    assert!(
        !r.stderr.contains('\u{1b}'),
        "no colour when standard error is not a terminal"
    );
    for file in [
        "_site/index.html",
        "_site/tales/a/index.html",
        "_site/tales/b/index.html",
        "_site/tales/a.md",
        "_site/404.html",
        "_site/graph.json",
        "_site/rss.xml",
        "_site/sitemap.xml",
        "_site/llms.txt",
        "_site/robots.txt",
        "_site/assets/site.css",
        "_site/assets/graph.css",
        "_site/images/x.txt",
        "_site/.agent-tale-site",
    ] {
        assert!(j.has(file), "{file}");
    }
    // Built again: the same bytes, the old site replaced.
    let first = tree(&j.path("_site"));
    j.write("_site/stale.html", "left over");
    let again = run(&["build", s(&j.0)]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert!(!j.has("_site/stale.html"));
    assert_eq!(first, tree(&j.path("_site")));
}

#[test]
fn the_summary_counts_redirects_apart_from_pages() {
    let j = journal("redirects");
    let r = run(&["build", s(&j.0)]);
    let pages = r
        .stderr
        .split("Built 2 tales into ")
        .nth(1)
        .and_then(|rest| rest.split(" pages (").next())
        .unwrap_or_default()
        .to_owned();
    let files = r
        .stderr
        .split(" pages (")
        .nth(1)
        .and_then(|rest| rest.split(" files)").next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_default();
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}redirects:\n  - {{from: /posts/a, to: /tales/a/}}\n  - {{from: /posts/b, to: /tales/b/}}\n"),
    );
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let wanted = format!(
        "Built 2 tales into {pages} pages and 2 redirects ({} files) in ",
        files + 2
    );
    assert!(r.stderr.contains(&wanted), "{wanted}\n{}", r.stderr);
    assert!(j.has("_site/posts/a/index.html"));
    let checked = run(&["check", s(&j.0)]);
    // One line on the theme, just before the summary.
    assert!(
        checked.stderr.contains(&format!(
            "Theme: test-theme 0.1.0, which runs no script files.\nChecked 2 tales, {pages} pages and 2 redirects: no warnings."
        )),
        "{}",
        checked.stderr
    );
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}redirects:\n  - {{from: /posts/a, to: /tales/a/}}\n"),
    );
    let one = run(&["build", s(&j.0)]);
    assert!(
        one.stderr.contains(" pages and 1 redirect ("),
        "{}",
        one.stderr
    );
}

#[test]
fn check_reports_and_writes_nothing() {
    let j = journal("check");
    let r = run(&["check", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("Checked 2 tales and "), "{}", r.stderr);
    assert!(!j.has("_site"));
}

#[test]
fn the_journal_folder_defaults_to_the_current_one() {
    let j = journal("cwd");
    let out = Command::new(BIN)
        .arg("check")
        .current_dir(&j.0)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// ─── Errors: exit 1, the file named, the output folder untouched ───

/// An output folder from an earlier build, with a file in it that must survive a failed build.
fn earlier_site(j: &Temp) {
    j.write("_site/.agent-tale-site", "earlier\n");
    j.write("_site/kept.html", "from before");
}

fn fails(j: &Temp, args: &[&str], expected: &str) -> Run {
    earlier_site(j);
    let r = run(args);
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(
        r.stderr.contains(expected),
        "expected {expected:?} in:\n{}",
        r.stderr
    );
    assert!(
        r.stderr.contains("The build stopped") || r.stderr.contains("The check found"),
        "{}",
        r.stderr
    );
    assert_eq!(
        j.read("_site/kept.html"),
        "from before",
        "the output folder was touched"
    );
    r
}

#[test]
fn a_bad_settings_file_stops_the_build() {
    let j = journal("bad-settings");
    j.write("agent-tale.yaml", "description: no title\n");
    fails(
        &j,
        &["build", s(&j.0)],
        "error: agent-tale.yaml: title: is required",
    );
}

#[test]
fn a_tale_whose_frontmatter_fails_stops_the_build() {
    let j = journal("bad-tale");
    j.write("tales/broken.md", "---\ntitle: Broken\n---\nNo date.\n");
    fails(&j, &["build", s(&j.0)], "error: tales/broken.md:");
}

#[test]
fn two_tales_with_one_slug_stop_the_build() {
    let j = journal("twins");
    j.write(
        "tales/other/a.md",
        "---\ntitle: Another A\ndate: 2026-04-03\n---\nTwin.\n",
    );
    fails(&j, &["build", s(&j.0)], "error: tales/other/a.md:");
}

#[test]
fn with_no_theme_folder_the_built_in_theme_builds_the_journal() {
    let j = journal("no-theme");
    fs::remove_dir_all(j.path("theme")).unwrap_or_else(|e| panic!("{e}"));
    let r = run(&["check", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("Theme: default 0.1.0, which runs no script files."),
        "{}",
        r.stderr
    );
    // A folder given with --theme must be one: it never falls back to the built-in theme.
    fails(
        &j,
        &["build", s(&j.0), "--theme", s(&j.path("nowhere"))],
        "error: no theme:",
    );
}

#[test]
fn a_theme_template_that_fails_to_load_stops_the_build() {
    let j = journal("bad-template");
    j.write("theme/templates/tale.html", "{% if %}");
    fails(
        &j,
        &["build", s(&j.0)],
        "error: the theme could not be loaded",
    );
}

#[test]
fn a_public_file_where_the_build_writes_a_page_stops_the_build() {
    let j = journal("public-page");
    j.write("public/tales/index.html", "mine");
    fails(
        &j,
        &["build", s(&j.0)],
        "error: public/tales/index.html: the build writes a page at /tales/index.html",
    );
}

#[test]
fn strict_turns_a_warning_into_an_error() {
    let j = journal("strict");
    j.write(
        "tales/c.md",
        "---\ntitle: C\ndate: 2026-04-04\n---\nSee [[nowhere]].\n",
    );
    let lenient = run(&["build", s(&j.0)]);
    assert_eq!(lenient.code, 0, "{}", lenient.stderr);
    assert!(
        lenient
            .stderr
            .contains("warning: tales/c.md: Broken wikilink"),
        "{}",
        lenient.stderr
    );
    fails(
        &j,
        &["build", s(&j.0), "--strict"],
        "error: tales/c.md: Broken wikilink",
    );
    let check = run(&["check", s(&j.0), "--strict"]);
    assert_eq!(check.code, 1);
}

// ─── Wrong use: exit 2 ───

#[test]
fn wrong_use_exits_2_with_a_one_line_hint() {
    let j = journal("usage");
    for args in [
        vec![],
        vec!["serve"],
        vec!["build", "--fast"],
        vec!["build", s(&j.0), "--theme"],
        vec!["check", "--out", "x"],
    ] {
        let r = run(&args);
        assert_eq!(r.code, 2, "{args:?}: {}", r.stderr);
        assert_eq!(r.stderr.lines().count(), 1, "{args:?}: {}", r.stderr);
        assert!(
            r.stderr.ends_with("(see agent-tale --help)\n"),
            "{}",
            r.stderr
        );
    }
    // A folder with no settings file is not a journal: said plainly, and parent folders are not
    // searched.
    let r = run(&["check", s(&j.path("tales"))]);
    assert_eq!(r.code, 2);
    assert!(
        r.stderr
            .contains("holds no agent-tale.yaml, so it is not a journal"),
        "{}",
        r.stderr
    );
    let r = run(&["build", s(&j.path("missing"))]);
    assert_eq!(r.code, 2);
}

#[test]
fn help_and_version() {
    let help = run(&["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.stdout.contains("agent-tale build [journal folder]"));
    assert!(help.stdout.contains(
        "Exit codes: 0 done, 1 the journal has problems, 2 the command was used wrongly."
    ));
    assert!(
        help.stdout
            .contains("agent-tale dev   [journal folder] [--theme <folder>] [--port <number>]")
    );
    let not_a_journal = run(&["dev", s(&std::env::temp_dir())]);
    assert_eq!(not_a_journal.code, 2, "{}", not_a_journal.stderr);
    assert!(not_a_journal.stderr.contains("is not a journal"));
    let version = run(&["--version"]);
    assert_eq!(version.code, 0);
    assert_eq!(
        version.stdout,
        format!("agent-tale {}\n", env!("CARGO_PKG_VERSION"))
    );
}

/// `--version` needs no journal: not in the current folder, and not one named after it.
#[test]
fn the_version_needs_no_journal() {
    let empty = std::env::temp_dir().join(format!("agent-tale-version-{}", std::process::id()));
    let _ = fs::remove_dir_all(&empty);
    fs::create_dir_all(&empty).unwrap_or_else(|e| panic!("{e}"));
    for args in [
        vec!["--version"],
        vec!["-V"],
        vec!["--version", "/no/such/journal"],
    ] {
        let out = Command::new(BIN)
            .args(&args)
            .current_dir(&empty)
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("agent-tale {}\n", env!("CARGO_PKG_VERSION")),
            "{args:?}"
        );
        assert!(out.stderr.is_empty(), "{args:?}");
    }
    assert!(
        fs::read_dir(&empty).is_ok_and(|mut d| d.next().is_none()),
        "it wrote nothing"
    );
    let _ = fs::remove_dir_all(&empty);
}

// ─── Settings and paths ───

#[test]
fn an_unknown_settings_key_is_a_warning_that_names_it() {
    let j = journal("unknown-key");
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}adress: https://typo.example\n"),
    );
    let r = run(&["check", s(&j.0)]);
    assert_eq!(r.code, 0);
    assert!(
        r.stderr
            .contains("warning: agent-tale.yaml: adress: is not a setting Agent-Tale knows"),
        "{}",
        r.stderr
    );
}

#[test]
fn a_folder_in_the_settings_cannot_leave_the_journal() {
    let j = journal("escape");
    for (folders, expected) in [
        (
            "{tales: ../elsewhere}",
            "folders.tales: must be a folder inside the journal",
        ),
        (
            "{out: /tmp/somewhere}",
            "folders.out: must be a folder inside the journal",
        ),
        (
            "{public: public/../../x}",
            "folders.public: must be a folder inside the journal",
        ),
    ] {
        j.write(
            "agent-tale.yaml",
            &format!("{SETTINGS}folders: {folders}\n"),
        );
        fails(&j, &["build", s(&j.0)], expected);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_leaves_through_a_link_is_refused() {
    use std::os::unix::fs::symlink;
    let j = journal("escape-link");
    let outside = Temp::new("escape-link-outside");
    outside.write("t.md", "---\ntitle: T\ndate: 2026-01-01\n---\n");
    symlink(&outside.0, j.path("linked")).unwrap_or_else(|e| panic!("{e}"));
    for key in ["tales", "out", "theme"] {
        j.write(
            "agent-tale.yaml",
            &format!("{SETTINGS}folders: {{{key}: linked}}\n"),
        );
        fails(
            &j,
            &["build", s(&j.0)],
            &format!("folders.{key}: linked leads outside the journal through a link"),
        );
    }
    assert!(!outside.has("index.html"));
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_journal_is_reported_and_skipped() {
    use std::os::unix::fs::symlink;
    let j = journal("link-out");
    let outside = Temp::new("link-out-outside");
    outside.write("stolen.md", "---\ntitle: Stolen\ndate: 2026-01-01\n---\n");
    outside.write("secret.txt", "not for the site");
    symlink(outside.path("stolen.md"), j.path("tales/stolen.md")).unwrap_or_else(|e| panic!("{e}"));
    symlink(outside.path("secret.txt"), j.path("public/secret.txt"))
        .unwrap_or_else(|e| panic!("{e}"));
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("warning: tales/stolen.md: is a link that leads outside the journal"),
        "{}",
        r.stderr
    );
    assert!(
        r.stderr
            .contains("warning: public/secret.txt: is a link that leads outside the journal"),
        "{}",
        r.stderr
    );
    assert!(!j.has("_site/tales/stolen/index.html"));
    assert!(!j.has("_site/secret.txt"));
}

#[test]
fn the_output_folder_is_never_read_as_input() {
    let j = journal("out-inside");
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}folders: {{out: public/built}}\n"),
    );
    assert_eq!(run(&["build", s(&j.0)]).code, 0);
    let again = run(&["build", s(&j.0)]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert!(!j.has("public/built/built"), "the build copied itself");
}

// ─── The output folder ───

#[test]
fn an_output_folder_that_is_not_ours_is_left_alone() {
    let j = journal("not-ours");
    let elsewhere = Temp::new("not-ours-out");
    elsewhere.write("my-notes.txt", "important");
    let r = run(&["build", s(&j.0), "--out", s(&elsewhere.0)]);
    assert_eq!(r.code, 1, "{}", r.stderr);
    assert!(
        r.stderr.contains(
            "already holds files that a build did not write (it has no .agent-tale-site file)"
        ),
        "{}",
        r.stderr
    );
    assert_eq!(elsewhere.read("my-notes.txt"), "important");
    assert!(!elsewhere.has("index.html"));
    // An empty folder is fine, and a marked one is replaced.
    let empty = Temp::new("empty-out");
    assert_eq!(run(&["build", s(&j.0), "--out", s(&empty.0)]).code, 0);
    assert!(empty.has(".agent-tale-site") && empty.has("index.html"));
    assert_eq!(run(&["build", s(&j.0), "--out", s(&empty.0)]).code, 0);
}

#[test]
fn the_output_folder_cannot_be_the_journal_or_hold_it() {
    let j = journal("out-journal");
    for out in [
        j.0.clone(),
        j.0.parent().map(Path::to_path_buf).unwrap_or_default(),
        j.path("tales"),
    ] {
        let r = run(&["build", s(&j.0), "--out", s(&out)]);
        assert_eq!(r.code, 1, "{out:?}: {}", r.stderr);
        assert!(
            r.stderr.contains("choose a folder of its own"),
            "{}",
            r.stderr
        );
    }
    assert!(j.has("agent-tale.yaml") && j.has("tales/a.md"));
}

#[cfg(unix)]
#[test]
fn a_link_inside_the_output_folder_is_removed_not_followed() {
    use std::os::unix::fs::symlink;
    let j = journal("out-link");
    let outside = Temp::new("out-link-outside");
    outside.write("keep/me.txt", "still here");
    j.write("_site/.agent-tale-site", "earlier\n");
    symlink(&outside.0, j.path("_site/link")).unwrap_or_else(|e| panic!("{e}"));
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(!j.has("_site/link"));
    assert_eq!(outside.read("keep/me.txt"), "still here");
}

// ─── public/ ───

#[test]
fn the_journal_s_own_robots_txt_wins_with_a_message() {
    let j = journal("robots");
    j.write("public/robots.txt", "User-agent: *\nDisallow: /private/\n");
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("robots.txt: the journal has its own file at this address, so the engine's is not written"), "{}", r.stderr);
    assert_eq!(
        j.read("_site/robots.txt"),
        "User-agent: *\nDisallow: /private/\n"
    );
}

// ─── Secrets ───

#[test]
fn a_secret_in_a_tale_is_named_by_file_and_line_but_never_printed() {
    let j = journal("secret");
    // Made up: not a real credential.
    let fake = format!("ghp_{}", "FAKE0".repeat(8));
    j.write(
        "tales/oops.md",
        &format!("---\ntitle: Oops\ndate: 2026-04-05\n---\nLine one.\n\nMy token: {fake}\n"),
    );
    let r = run(&["build", s(&j.0)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(
        r.stderr.contains(
            "warning: tales/oops.md:7: this looks like a GitHub token (ghp_…, 44 characters)"
        ),
        "{}",
        r.stderr
    );
    assert!(!r.stderr.contains(&fake));
    assert_eq!(run(&["check", s(&j.0), "--strict"]).code, 1);
    // A journal with none is silent about it.
    let clean = journal("no-secret");
    assert!(!run(&["check", s(&clean.0)]).stderr.contains("looks like"));
}

// ─── The share picture ───

#[test]
fn the_share_picture_goes_in_every_page_but_the_not_found_page() {
    let j = journal("share");
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}share_image: /share.png\nshare_image_alt: A card.\n"),
    );
    let r = run(&["build", s(&j.0)]);
    assert!(
        r.stderr
            .contains("warning: agent-tale.yaml: share_image: /share.png is not in the built site"),
        "{}",
        r.stderr
    );
    j.write("public/share.png", "png");
    let r = run(&["build", s(&j.0)]);
    assert!(!r.stderr.contains("share_image"), "{}", r.stderr);
    for page in [
        "index.html",
        "tales/a/index.html",
        "graph/index.html",
        "authors/ann/index.html",
    ] {
        let html = j.read(&format!("_site/{page}"));
        assert!(
            html.contains("image=https://journal.example/share.png|A card.|summary_large_image"),
            "{page}: {html}"
        );
    }
    assert!(j.read("_site/404.html").contains("image=||\n"));
    // Without the site's address there is no share picture: it needs an absolute address.
    j.write(
        "agent-tale.yaml",
        "title: T
share_image: /share.png
",
    );
    assert_eq!(run(&["build", s(&j.0)]).code, 0);
    assert!(j.read("_site/index.html").contains("image=||\n"));
}

#[test]
fn build_and_check_name_the_journal_s_own_pages_that_go_out_without_the_header() {
    let j = journal("own-pages");
    let r = run(&["check", s(&j.0)]);
    assert!(!r.stderr.contains("own pages"), "{}", r.stderr);
    j.write("public/google1234.html", "google-site-verification\n");
    for command in ["check", "build"] {
        let r = run(&[command, s(&j.0)]);
        assert_eq!(r.code, 0, "{}", r.stderr);
        assert!(
            r.stderr.contains(
                "1 of the journal's own pages in public/ goes out as it is, without the security header: google1234.html.\n"
            ),
            "{}",
            r.stderr
        );
    }
    j.write("public/b/c.html", "x\n");
    let r = run(&["check", "--strict", s(&j.0)]);
    assert_eq!(
        r.code, 0,
        "not a warning, so --strict lets it pass: {}",
        r.stderr
    );
    assert!(r.stderr.contains(
        "2 of the journal's own pages in public/ go out as they are, without the security header: b/c.html, google1234.html.\n"
    ));
}
