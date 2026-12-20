//! A journal on disk: read it, check it, write its site. The `agent-tale` program calls these;
//! `dev`, and later the door, call the same code.
//!
//! ```text
//! my-journal/
//!   agent-tale.yaml    settings
//!   tales/             the tales, as markdown (sub-folders allowed)
//!   authors/           one file per author
//!   series/            one sub-folder per series
//!   public/            files copied as they are
//!   theme/             the journal's theme
//!   _site/             the built site
//! ```
//!
//! Every folder can be renamed in the settings (`folders:`), and must stay inside the journal.
//! A folder given by the person running the program (`--theme`, `--out`) may be anywhere.
//! Nothing is followed out of the journal through a link: such a link is reported and skipped.
//! The output folder is never read as input.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use agent_tale_core::journal::{self as core_journal, real_or_planned, slashes};
use agent_tale_core::{SETTINGS_FILE, Settings, find_files_inside, parse_settings};

pub use agent_tale_core::journal::{Failure, Problem, Report};

use crate::inspect::{self, Rules};
use crate::pages::{Journal, OutputFile, build_pages};
use crate::redirect::redirect_page;
use crate::site::{Link, LinkGroup, Site};
use crate::theme::Theme;

/// The file a build leaves at the top of its output folder. A folder holding it may be emptied
/// by the next build; a folder holding anything else, without it, is not touched.
pub const SITE_MARKER: &str = ".agent-tale-site";
const MARKER_TEXT: &str =
    "This folder was written by `agent-tale build`, which replaces its contents on every build.\n";

/// How to read and write a journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// The theme's folder, instead of the journal's own (`theme/`). May be anywhere.
    pub theme: Option<PathBuf>,
    /// The output folder, instead of the journal's own (`_site/`). May be anywhere.
    pub out: Option<PathBuf>,
    /// Every warning is an error.
    pub strict: bool,
    /// Show draft tales, each marked as a draft (`dev`). `build` never does.
    pub drafts: bool,
}

/// What a check, or a build, did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The warnings (none with `strict`: they would be errors).
    pub warnings: Vec<Problem>,
    /// Tales built: published ones, each with its page.
    pub tales: usize,
    /// Pages: the `.html` files, redirects' pages not included.
    pub pages: usize,
    /// Redirects: the small pages written at old addresses (`redirects:` in the settings).
    pub redirects: usize,
    /// Every file the site holds, the journal's own `public/` files included.
    pub files: usize,
    /// Where the site is (or would be) written.
    pub out: PathBuf,
    /// The theme it was built with.
    pub theme: ThemeUsed,
    /// The journal's own pages in `public/` (`.html` and `.htm`), by their path in the site:
    /// copied as they are, so they go out without the security header.
    pub own_pages: Vec<String>,
}

/// Which theme a build used, for the line `check` writes about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeUsed {
    pub name: String,
    pub version: String,
    /// How many script files it runs: those its `theme.yaml` lists.
    pub scripts: usize,
}

/// A journal's whole site, in memory: every file by its address in the site, sorted, with its
/// bytes, the journal's own `public/` files included. `build` writes it to a folder; `dev`
/// serves it as it is. Nothing else makes a site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteFiles {
    pub files: Vec<OutputFile>,
    pub summary: Summary,
}

impl SiteFiles {
    /// The file at `path` (`tales/a/index.html`), if the site has one.
    pub fn get(&self, path: &str) -> Option<&OutputFile> {
        self.files
            .binary_search_by(|f| f.path.as_str().cmp(path))
            .ok()
            .map(|i| &self.files[i])
    }
}

/// Read and check a journal, and make its site in memory. Nothing is written.
pub fn site(dir: &Path, options: &Options) -> Result<SiteFiles, Failure> {
    let prepared = prepare(dir, options)?;
    let summary = prepared.summary();
    let mut files = prepared.files;
    files.extend(
        prepared
            .public
            .into_iter()
            .map(|(path, bytes)| OutputFile { path, bytes }),
    );
    files.extend(prepared.redirects);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(SiteFiles { files, summary })
}

/// Read and check a journal, and write nothing.
pub fn check(dir: &Path, options: &Options) -> Result<Summary, Failure> {
    site(dir, options).map(|s| s.summary)
}

/// Read and check a journal, then write its site: the same files [`site`] makes, and the
/// marker. Any error stops it before anything is written or removed.
pub fn build(dir: &Path, options: &Options) -> Result<Summary, Failure> {
    let site = site(dir, options)?;
    let fail = |message: String| {
        Failure::Problems(Report {
            errors: vec![Problem::new(message)],
            warnings: site.summary.warnings.clone(),
        })
    };
    let out = empty_out(&site.summary.out).map_err(&fail)?;
    for file in &site.files {
        write_inside(&out, &file.path, &file.bytes).map_err(&fail)?;
    }
    write_inside(&out, SITE_MARKER, MARKER_TEXT.as_bytes()).map_err(&fail)?;
    Ok(site.summary)
}

/// A journal read, checked and built in memory.
struct Prepared {
    warnings: Vec<Problem>,
    files: Vec<OutputFile>,
    /// The journal's `public/` files: their path in the site, and their bytes.
    public: Vec<(String, Vec<u8>)>,
    /// The redirects' pages.
    redirects: Vec<OutputFile>,
    out: PathBuf,
    tales: usize,
    theme: ThemeUsed,
}

/// Whether a file of the site is a page, by its name: `.html` or `.htm`, whatever its letters.
fn is_page_name(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".html") || lower.ends_with(".htm")
}

impl Prepared {
    fn summary(&self) -> Summary {
        let mut paths: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        paths.extend(self.public.iter().map(|(p, _)| p.as_str()));
        paths.sort_unstable();
        paths.dedup();
        let redirects: Vec<&str> = self.redirects.iter().map(|f| f.path.as_str()).collect();
        let pages = paths
            .iter()
            .filter(|p| p.ends_with(".html") && !redirects.contains(p))
            .count();
        paths.extend(redirects);
        Summary {
            warnings: self.warnings.clone(),
            tales: self.tales,
            pages,
            redirects: self.redirects.len(),
            files: paths.len() + 1,
            out: self.out.clone(),
            theme: self.theme.clone(),
            own_pages: self
                .public
                .iter()
                .map(|(p, _)| p.clone())
                .filter(|p| is_page_name(p))
                .collect(),
        }
    }
}

fn prepare(dir: &Path, options: &Options) -> Result<Prepared, Failure> {
    let mut report = Report::default();
    let stop = |report: Report| Failure::Problems(report);
    let opened = core_journal::open(
        dir,
        options.theme.as_deref(),
        options.out.as_deref(),
        &mut report,
    )?;
    let settings = &opened.settings;
    let folders = &settings.folders;
    let (root, public_dir, theme_dir, out, out_real) = (
        &opened.root,
        &opened.public,
        &opened.theme,
        opened.out.clone(),
        &opened.out_real,
    );

    // The theme, first match wins: --theme, the journal's own folder, the one built into the
    // program. A theme folder the person or the settings name must be there, and theme/ must be a
    // folder if it is anything: only a journal that names none and has no theme/ gets the
    // built-in theme. Then the journal's choices for its options.
    let (loaded, shown) = if theme_dir.is_dir() {
        (
            Some(Theme::load(theme_dir)),
            theme_dir.display().to_string(),
        )
    } else if options.theme.is_some() {
        report.errors.push(Problem::new(format!(
            "no theme: {} (given with --theme) is not a folder",
            theme_dir.display()
        )));
        (None, String::new())
    } else if folders.theme_named {
        // The settings name the theme's folder: it must be there. A typing mistake never changes
        // a journal's whole look in silence.
        report.errors.push(Problem::at(
            SETTINGS_FILE,
            format!(
                "folders.theme: {} is not a folder in the journal; make it, or take the line out to use the theme built into the program",
                folders.theme
            ),
        ));
        (None, String::new())
    } else if fs::symlink_metadata(theme_dir).is_ok() {
        report.errors.push(Problem::new(format!(
            "no theme: {}/ in the journal is not a folder; a journal's own theme is a folder (take it away to use the theme built into the program)",
            folders.theme
        )));
        (None, String::new())
    } else {
        (
            Some(Theme::built_in()),
            crate::default_theme::LABEL.to_owned(),
        )
    };
    let theme = match loaded {
        Some(Ok(mut theme)) => {
            for skipped in theme.skipped() {
                report.warnings.push(Problem::at(
                    format!("{shown}/{skipped}"),
                    "is a link that leads outside the theme's folder; it was skipped",
                ));
            }
            for warning in theme.warnings() {
                report
                    .warnings
                    .push(Problem::new(format!("{shown}/{warning}")));
            }
            said_but_not_shown(&theme, settings, &mut report);
            let chosen = theme.choose(&settings.theme);
            for (list, issues) in [
                (&mut report.errors, &chosen.errors),
                (&mut report.warnings, &chosen.warnings),
            ] {
                list.extend(
                    issues
                        .iter()
                        .map(|i| Problem::at(SETTINGS_FILE, i.describe())),
                );
            }
            Some(theme)
        }
        Some(Err(e)) => {
            report.errors.extend(
                e.0.iter()
                    .map(|why| Problem::new(format!("the theme could not be loaded: {why}"))),
            );
            None
        }
        None => None,
    };

    // The tales, the authors and the series.
    let core_journal::Contents {
        tales,
        graph,
        authors,
        series,
    } = core_journal::read(&opened, None, &mut report);
    let skipped_link = |report: &mut Report, base: &Path, label: &str, path: &Path| {
        let relative = path.strip_prefix(base).unwrap_or(path);
        report.warnings.push(Problem::at(
            format!("{label}/{}", slashes(relative)),
            "is a link that leads outside the journal (or nowhere); it was skipped",
        ));
    };

    // The journal's own files.
    let mut public: Vec<(String, Vec<u8>)> = Vec::new();
    if public_dir.is_dir() {
        let found = find_files_inside(public_dir, root, Some(out_real));
        for path in &found.skipped {
            skipped_link(&mut report, public_dir, &folders.public, path);
        }
        for path in found.files {
            let relative = slashes(path.strip_prefix(public_dir).unwrap_or(&path));
            match fs::read(&path) {
                Ok(bytes) => public.push((relative, bytes)),
                Err(e) => report.errors.push(Problem::at(
                    format!("{}/{relative}", folders.public),
                    format!("could not be read: {e}"),
                )),
            }
        }
    }
    let public_paths: Vec<String> = public.iter().map(|(p, _)| p.clone()).collect();

    // The site, in memory.
    let site = site_from(settings);
    let Some(theme) = theme else {
        return Err(stop(report));
    };
    let journal = Journal {
        tales: &tales,
        graph: &graph,
        authors: &authors,
        series: &series,
        public: &public_paths,
        drafts: options.drafts,
    };
    let built = match build_pages(journal, &site, &theme) {
        Ok(built) => built,
        Err(e) => {
            report.errors.push(Problem::new(format!(
                "the theme could not write a page: {e}"
            )));
            return Err(stop(report));
        }
    };
    report
        .warnings
        .extend(built.warnings.iter().map(|w| Problem::new(w.clone())));
    let files = built.files;

    // A journal's file where the build writes a page: an error naming both.
    for (relative, _) in &public {
        if relative.ends_with(".html") && files.iter().any(|f| f.path == *relative) {
            report.errors.push(Problem::at(
                format!("{}/{relative}", folders.public),
                format!("the build writes a page at /{relative}; rename or remove this file"),
            ));
        }
    }
    if public.iter().any(|(p, _)| p == SITE_MARKER) {
        report.errors.push(Problem::at(
            format!("{}/{SITE_MARKER}", folders.public),
            "has the name of the file the build marks its output folder with",
        ));
    }

    // The spotlight's pictures are files of the journal.
    if let Some(spot) = &settings.spotlight {
        for (key, picture) in [
            ("picture", &spot.picture),
            ("picture_dark", &spot.picture_dark),
            ("picture_narrow", &spot.picture_narrow),
            ("picture_narrow_dark", &spot.picture_narrow_dark),
        ] {
            if let Some(picture) = picture
                && !public
                    .iter()
                    .any(|(p, _)| *p == picture.trim_start_matches('/'))
            {
                report.errors.push(Problem::at(
                    SETTINGS_FILE,
                    format!(
                        "spotlight.{key}: {picture} is not a file in {}/; put the picture there",
                        folders.public
                    ),
                ));
            }
        }
    }

    // The share picture must be in the site.
    if let Some(image) = &settings.share_image {
        let path = image.trim_start_matches('/');
        let present = files.iter().any(|f| f.path == path) || public.iter().any(|(p, _)| p == path);
        if !present {
            report.warnings.push(Problem::at(
                SETTINGS_FILE,
                format!("share_image: {image} is not in the built site"),
            ));
        }
    }

    let redirects = redirect_pages(settings, &site, &files, &public, &mut report);

    // What the header would block in a reader's browser, said to the owner first.
    let shown_text = own_texts(&tales, &graph, &authors, settings, options);
    inspect_built(&files, &redirects, &shown_text, &theme, &site, &mut report);

    if options.strict {
        let warnings = std::mem::take(&mut report.warnings);
        report.errors.extend(warnings);
    }
    if !report.errors.is_empty() {
        return Err(stop(report));
    }
    let tales_built = files
        .iter()
        .filter(|f| f.path.starts_with("tales/") && f.path.ends_with(".md"))
        .count();
    let description = theme.description();
    Ok(Prepared {
        warnings: report.warnings,
        files,
        public,
        redirects,
        out,
        tales: tales_built,
        theme: ThemeUsed {
            name: description.name.clone(),
            version: description.version.clone(),
            scripts: description.scripts.len(),
        },
    })
}

/// Text a journal wrote that its pages show, as HTML: its file as the journal names it
/// (`tales/a.md`, `authors/ann.md`), and the page that shows it (a tale's own), or `None` for
/// text many pages show (an author's words).
struct OwnText {
    file: String,
    page: Option<String>,
    html: String,
}

/// Every tale whose text a page shows, and every author's words. A tale: published (or a draft, when drafts are shown), the one
/// file the graph took for its slug, and not withdrawn.
fn own_texts(
    tales: &[agent_tale_core::Tale],
    graph: &agent_tale_core::Graph,
    authors: &agent_tale_core::Authors,
    settings: &Settings,
    options: &Options,
) -> Vec<OwnText> {
    let mut texts: Vec<OwnText> = tales
        .iter()
        .filter_map(|tale| {
            let fm = tale.frontmatter.as_ref().ok()?;
            let shown = (!fm.draft || options.drafts) && fm.withdrawn().is_none();
            graph
                .node(&tale.slug)
                .filter(|n| shown && n.file_path == tale.file)?;
            let body = tale.body.as_ref()?;
            // Wikilinks do not change a picture's address, so none is resolved.
            let html = crate::render(body, &|_| None, &crate::Options::default()).html;
            Some(OwnText {
                file: format!("{}/{}", settings.folders.tales, tale.file),
                page: Some(format!("tales/{}/index.html", tale.slug)),
                html,
            })
        })
        .collect();
    // An author's words show on their page, the authors page and beside their tales.
    texts.extend(authors.all().iter().map(|a| OwnText {
        file: format!("{}/{}", settings.folders.authors, a.file),
        page: None,
        html: crate::render(&a.body, &|_| None, &crate::Options::default()).html,
    }));
    texts
}

/// A warning for each word the journal says that its theme does not show (D42: a journal can
/// change its theme and lose nothing but the showing), and for a language the theme has no words
/// in, when it names its languages.
fn said_but_not_shown(theme: &Theme, settings: &Settings, report: &mut Report) {
    let d = theme.description();
    let supports = &d.supports;
    let name = &d.name;
    for (key, said, shown, what) in [
        (
            "spotlight",
            settings.spotlight.is_some(),
            supports.spotlight,
            "a spotlight",
        ),
        (
            "greeting",
            settings.greeting.is_some(),
            supports.greeting,
            "a greeting",
        ),
        (
            "about",
            settings.about.is_some(),
            supports.about,
            "what a journal is (about)",
        ),
        (
            "elsewhere",
            !settings.elsewhere.is_empty(),
            supports.elsewhere,
            "a journal's other places (elsewhere)",
        ),
    ] {
        if said && !shown {
            report.warnings.push(Problem::at(
                SETTINGS_FILE,
                format!(
                    "{key}: the theme {name} does not show {what}, so readers will not see it; it is kept for a theme that does"
                ),
            ));
        }
    }
    let language = agent_tale_core::primary_language(&settings.language);
    let languages = &supports.languages;
    if !languages.is_empty()
        && !languages
            .iter()
            .any(|l| *l == settings.language || agent_tale_core::primary_language(l) == language)
    {
        report.warnings.push(Problem::at(
            SETTINGS_FILE,
            format!(
                "language: the theme {name} has its own words in {} only, not in {}; its pages show its words in those",
                languages.join(", "),
                settings.language
            ),
        ));
    }
}

/// A finding of the checks: in a page or a stylesheet, at a line, and what it is.
type Found = (&'static str, usize, String);

/// The checks of every page the build writes, and of the theme's stylesheets
/// ([`crate::inspect`]): each finding is an error, with its page and line. A journal's own files
/// (`public/`) are its owner's, and are not read.
fn inspect_built(
    files: &[OutputFile],
    redirects: &[OutputFile],
    texts: &[OwnText],
    theme: &Theme,
    site: &Site,
    report: &mut Report,
) {
    let scripts = theme.script_addresses();
    let unpublished = theme.unpublished_addresses();
    let rules = Rules {
        scripts: &scripts,
        site_url: &site.url,
        redirect: false,
        unpublished: &unpublished,
    };
    // A picture from another site in a tale's or an author's own text is that file's to fix:
    // said once, naming the file, and not again for the pages that show it.
    let mut from_texts: Vec<(Option<&str>, String)> = Vec::new();
    for text in texts {
        let page = text.page.as_deref();
        for f in inspect::page(&text.html, page.unwrap_or("index.html"), &rules) {
            let Some(address) = f.picture else {
                continue;
            };
            if from_texts.iter().any(|(p, a)| *p == page && *a == address) {
                continue;
            }
            report.errors.push(Problem::at(
                text.file.clone(),
                format!(
                    "shows a picture from another site, {address}; a page loads pictures only from the journal's own site, so put the picture in the journal (in public/) and link to it there"
                ),
            ));
            from_texts.push((page, address));
        }
    }
    let redirect_rules = Rules {
        redirect: true,
        ..rules
    };
    let stylesheets = theme.stylesheet_paths();
    // Each finding, with every page it is found in at the same line.
    let mut seen: Vec<(Found, Vec<&String>)> = Vec::new();
    let pages = files.iter().map(|f| (f, f.path.ends_with(".html")));
    // A redirect's page is a page whatever its address ends in (`old/feed.xml`).
    for (file, is_page) in pages.chain(redirects.iter().map(|f| (f, true))) {
        let is_style = !is_page && stylesheets.contains(&file.path);
        if !is_page && !is_style {
            continue;
        }
        let text = String::from_utf8_lossy(&file.bytes);
        let is_redirect = redirects.iter().any(|r| std::ptr::eq(r, file));
        let found = if is_page {
            let rules = if is_redirect { &redirect_rules } else { &rules };
            inspect::page(&text, &file.path, rules)
        } else {
            inspect::stylesheet(&text, &file.path, &rules)
        };
        let found = found.into_iter().filter(|f| {
            !f.picture.as_ref().is_some_and(|address| {
                from_texts
                    .iter()
                    .any(|(p, a)| p.is_none_or(|p| p == file.path) && a == address)
            })
        });
        let what = if is_page { "page" } else { "stylesheet" };
        for f in found {
            let key = (what, f.line, f.message);
            match seen.iter_mut().find(|(k, _)| *k == key) {
                Some((_, paths)) => paths.push(&file.path),
                None => seen.push((key, vec![&file.path])),
            }
        }
    }
    // One mistake in a template shared by every page is one error, not one a page.
    for ((what, line, message), paths) in seen {
        let more = match paths.len() - 1 {
            0 => String::new(),
            1 => " (and on 1 more page)".to_owned(),
            n => format!(" (and on {n} more pages)"),
        };
        report.errors.push(Problem::new(format!(
            "the built {what} {}, line {line}{more}: {message}",
            paths[0]
        )));
    }
}

/// Each redirect's page (D30), after the checks only the build can make: a redirect never
/// replaces a page the build writes, a journal's own file, or another redirect's page (an error
/// naming both); and one that goes to an address inside the site that nothing answers is a
/// warning.
fn redirect_pages(
    settings: &Settings,
    site: &Site,
    files: &[OutputFile],
    public: &[(String, Vec<u8>)],
    report: &mut Report,
) -> Vec<OutputFile> {
    // `a` is `b`, or one is inside the other as a folder; without regard to case, since a file
    // system that ignores it (macOS, Windows) writes `Tales/Welcome/` into `tales/welcome/`.
    let overlaps = |a: &str, b: &str| {
        let (a, b) = (a.to_lowercase(), b.to_lowercase());
        let (a, b) = (a.as_str(), b.as_str());
        a == b
            || a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'))
            || b.strip_prefix(a).is_some_and(|rest| rest.starts_with('/'))
    };
    let address = |path: &str| match path {
        "index.html" => "/".to_owned(),
        _ => path
            .strip_suffix("/index.html")
            .map_or_else(|| format!("/{path}"), |folder| format!("/{folder}/")),
    };
    let problem = |i: usize, key: &str, message: String| {
        Problem::at(SETTINGS_FILE, format!("redirects.{i}.{key}: {message}"))
    };
    let mut pages: Vec<OutputFile> = Vec::new();
    for (i, redirect) in settings.redirects.iter().enumerate() {
        let path = redirect.file();
        let from = &redirect.from;
        // One problem for each: the first of a page, a journal's file, another redirect.
        let mut clear = true;
        if let Some(page) = files.iter().find(|f| overlaps(&path, &f.path)) {
            report.errors.push(problem(
                i,
                "from",
                format!(
                    "{from} collides with {}, which the build writes; a redirect never replaces real content",
                    address(&page.path)
                ),
            ));
            clear = false;
        } else if let Some((own, _)) = public.iter().find(|(p, _)| overlaps(&path, p)) {
            report.errors.push(problem(
                i,
                "from",
                format!(
                    "{from} collides with {}/{own}, the journal's own file; a redirect never replaces real content",
                    settings.folders.public
                ),
            ));
            clear = false;
        } else if let Some(j) = settings.redirects[..i]
            .iter()
            .position(|r| overlaps(&path, &r.file()))
        {
            report.errors.push(problem(
                i,
                "from",
                format!(
                    "{from} collides with redirects.{j} ({}): one's page would be written at or inside the other's",
                    settings.redirects[j].from
                ),
            ));
            clear = false;
        }
        if clear {
            pages.push(OutputFile {
                path,
                bytes: redirect_page(&redirect.to, site).into_bytes(),
            });
        }
    }

    // A redirect to nowhere.
    for (i, redirect) in settings.redirects.iter().enumerate() {
        let Some(target) = redirect.to.strip_prefix('/') else {
            continue;
        };
        let target = target.split('#').next().unwrap_or_default();
        let candidates = if target.is_empty() || target.ends_with('/') {
            vec![format!("{target}index.html")]
        } else {
            vec![target.to_owned(), format!("{target}/index.html")]
        };
        let answered = candidates
            .iter()
            .any(|c| files.iter().any(|f| f.path == *c) || public.iter().any(|(p, _)| p == c));
        if answered {
            continue;
        }
        let another = settings
            .redirects
            .iter()
            .position(|r| candidates.contains(&r.file()));
        let message = match another {
            Some(j) => format!(
                "{} is itself redirected by redirects.{j}; send it to where that one goes",
                redirect.to
            ),
            None => format!(
                "{} is not a page or file of the built site (a redirect to nowhere)",
                redirect.to
            ),
        };
        report.warnings.push(problem(i, "to", message));
    }
    pages
}

/// The site's settings, as the pages read them.
fn site_from(settings: &Settings) -> Site {
    let link = |l: &agent_tale_core::SettingsLink| Link::new(&l.label, &l.to);
    Site {
        title: settings.title.clone(),
        url: settings.address.clone().unwrap_or_default(),
        description: settings.description.clone().unwrap_or_default(),
        language: settings.language.clone(),
        menu: settings.menu.iter().map(link).collect(),
        footer_groups: settings
            .footer
            .iter()
            .map(|g| LinkGroup {
                label: g.title.clone(),
                links: g.links.iter().map(link).collect(),
            })
            .collect(),
        licence: settings.licence.clone().unwrap_or_default(),
        build: settings.build.clone(),
        share_image: settings.share_image.clone(),
        share_image_alt: settings.share_image_alt.clone(),
        spotlight: settings.spotlight.clone(),
        greeting: settings.greeting.clone(),
        about: settings.about.clone(),
        elsewhere: settings.elsewhere.clone(),
        calendar: settings.calendar,
    }
}

/// Make the output folder ready and empty: create it, or empty it when it is empty already or
/// holds the marker of an earlier build. Anything else is refused. A link inside it is removed
/// as a link: never followed.
fn empty_out(out: &Path) -> Result<PathBuf, String> {
    match fs::symlink_metadata(out) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Err(e) => return Err(format!("{}: {e}", out.display())),
        Ok(meta) if !meta.is_dir() && !out.is_dir() => {
            return Err(format!(
                "the output folder {} is a file, not a folder",
                out.display()
            ));
        }
        Ok(_) => {
            let entries: Vec<PathBuf> = fs::read_dir(out)
                .map_err(|e| format!("{}: {e}", out.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .collect();
            let marked = fs::symlink_metadata(out.join(SITE_MARKER)).is_ok_and(|m| m.is_file());
            if !entries.is_empty() && !marked {
                return Err(format!(
                    "the output folder {} already holds files that a build did not write (it has no {SITE_MARKER} file), so it is left as it is; choose an empty folder, or one an earlier build wrote",
                    out.display()
                ));
            }
            for entry in entries {
                let meta = fs::symlink_metadata(&entry)
                    .map_err(|e| format!("{}: {e}", entry.display()))?;
                let removed = if meta.is_dir() {
                    fs::remove_dir_all(&entry)
                } else {
                    fs::remove_file(&entry)
                };
                removed.map_err(|e| format!("{}: {e}", entry.display()))?;
            }
        }
    }
    out.canonicalize()
        .map_err(|e| format!("{}: {e}", out.display()))
}

/// Write `bytes` at `relative` under `root` (real), refusing any path that would land outside it.
fn write_inside(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    let path = Path::new(relative);
    if !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!(
            "refused to write {relative:?}: not a plain path inside the output folder"
        ));
    }
    let target = root.join(path);
    let parent = target.parent().unwrap_or(root);
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let real_parent = parent
        .canonicalize()
        .map_err(|e| format!("{}: {e}", parent.display()))?;
    if !real_parent.starts_with(root) {
        return Err(format!(
            "refused to write {relative:?}: it leads outside the output folder"
        ));
    }
    fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))
}

/// One file a build reads, as it is now: where it is, its size and when it last changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub path: PathBuf,
    pub len: u64,
    pub modified: Option<std::time::SystemTime>,
}

/// Every file a build of this journal reads, as it is now: the settings file, the tales, authors,
/// series and public folders, and the theme (the journal's own, or `options.theme`). The same
/// rules as a build: links out of the journal are not followed, and the output folder is left
/// out. Sorted by path, so two looks compare. Files and folders appearing or disappearing change
/// it. When the settings cannot be read, the usual folder names are looked at.
pub fn look(dir: &Path, options: &Options) -> Vec<Seen> {
    let Ok(root) = dir.canonicalize() else {
        return Vec::new();
    };
    let settings_path = root.join(SETTINGS_FILE);
    let folders = fs::read(&settings_path)
        .ok()
        .and_then(|raw| parse_settings(&String::from_utf8_lossy(&raw)).settings)
        .map(|s| s.folders)
        .unwrap_or_default();
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| root.join(&folders.out));
    let out_real = real_or_planned(&out);
    let mut paths = vec![settings_path];
    for name in [
        &folders.tales,
        &folders.authors,
        &folders.series,
        &folders.public,
    ] {
        let folder = root.join(name);
        if folder.is_dir() {
            paths.extend(find_files_inside(&folder, &root, Some(&out_real)).files);
        }
    }
    let theme = options
        .theme
        .clone()
        .unwrap_or_else(|| root.join(&folders.theme));
    if let Ok(theme_real) = theme.canonicalize() {
        paths.extend(find_files_inside(&theme, &theme_real, None).files);
    }
    let mut seen: Vec<Seen> = paths
        .into_iter()
        .filter_map(|path| {
            let meta = fs::metadata(&path).ok()?;
            Some(Seen {
                len: meta.len(),
                modified: meta.modified().ok(),
                path,
            })
        })
        .collect();
    seen.sort_by(|a, b| a.path.cmp(&b.path));
    seen.dedup_by(|a, b| a.path == b.path);
    seen
}
