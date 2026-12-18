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

use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use agent_tale_core::{
    ErrorKind, Graph, SETTINGS_FILE, SeriesFiles, Settings, find_files_inside, find_secrets,
    parse_settings, read_authors_inside, read_series_files, read_tales_inside,
};

use crate::pages::{Journal, OutputFile, build_pages};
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

/// One problem: the file it is in (from the journal's folder) and the line, when known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub message: String,
}

impl Problem {
    fn new(message: impl Into<String>) -> Self {
        Self {
            file: None,
            line: None,
            message: message.into(),
        }
    }

    fn at(file: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            file: Some(file.into()),
            line: None,
            message: message.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => write!(f, "{file}:{line}: {}", self.message),
            (Some(file), None) => write!(f, "{file}: {}", self.message),
            _ => f.write_str(&self.message),
        }
    }
}

/// Everything a check found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

/// Why a journal could not be read or built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The folder is not a journal (no settings file), or does not exist: the command was
    /// pointed at the wrong place.
    NotAJournal(String),
    /// The journal has problems. Nothing was written.
    Problems(Report),
}

/// What a check, or a build, did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The warnings (none with `strict`: they would be errors).
    pub warnings: Vec<Problem>,
    /// Tales built: published ones, each with its page.
    pub tales: usize,
    /// Pages: the `.html` files.
    pub pages: usize,
    /// Every file the site holds, the journal's own `public/` files included.
    pub files: usize,
    /// Where the site is (or would be) written.
    pub out: PathBuf,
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
    out: PathBuf,
    tales: usize,
}

impl Prepared {
    fn summary(&self) -> Summary {
        let mut paths: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        paths.extend(self.public.iter().map(|(p, _)| p.as_str()));
        paths.sort_unstable();
        paths.dedup();
        Summary {
            warnings: self.warnings.clone(),
            tales: self.tales,
            pages: paths.iter().filter(|p| p.ends_with(".html")).count(),
            files: paths.len() + 1,
            out: self.out.clone(),
        }
    }
}

fn prepare(dir: &Path, options: &Options) -> Result<Prepared, Failure> {
    let root = dir
        .canonicalize()
        .map_err(|_| Failure::NotAJournal(format!("{}: there is no folder here", dir.display())))?;
    let settings_path = root.join(SETTINGS_FILE);
    if !settings_path.is_file() {
        return Err(Failure::NotAJournal(format!(
            "{} holds no {SETTINGS_FILE}, so it is not a journal; a journal's settings file sits at the top of its folder",
            dir.display()
        )));
    }
    let mut report = Report::default();
    let stop = |report: Report| Failure::Problems(report);

    // The settings. A bad settings file stops here.
    let settings_real = settings_path
        .canonicalize()
        .map_err(|e| Failure::NotAJournal(format!("{SETTINGS_FILE}: {e}")))?;
    if !settings_real.starts_with(&root) {
        report.errors.push(Problem::at(
            SETTINGS_FILE,
            "is a link that leads outside the journal, so it is not read",
        ));
        return Err(stop(report));
    }
    let raw = fs::read(&settings_real).map_err(|e| {
        Failure::Problems(Report {
            errors: vec![Problem::at(SETTINGS_FILE, e.to_string())],
            warnings: Vec::new(),
        })
    })?;
    let read = parse_settings(&String::from_utf8_lossy(&raw));
    report.errors.extend(
        read.errors
            .iter()
            .map(|i| Problem::at(SETTINGS_FILE, i.describe())),
    );
    report.warnings.extend(
        read.warnings
            .iter()
            .map(|i| Problem::at(SETTINGS_FILE, i.describe())),
    );
    let Some(settings) = read.settings else {
        return Err(stop(report));
    };
    secrets(&mut report, SETTINGS_FILE, &String::from_utf8_lossy(&raw));

    // The folders, each inside the journal.
    let folders = &settings.folders;
    let mut folder = |key: &str, name: &str| -> PathBuf {
        match inside(&root, name) {
            Ok(path) => path,
            Err(why) => {
                report.errors.push(Problem::at(
                    SETTINGS_FILE,
                    format!("folders.{key}: {name} {why}"),
                ));
                root.join(name)
            }
        }
    };
    let tales_dir = folder("tales", &folders.tales);
    let authors_dir = folder("authors", &folders.authors);
    let series_dir = folder("series", &folders.series);
    let public_dir = folder("public", &folders.public);
    let theme_dir = match &options.theme {
        Some(theme) => theme.clone(),
        None => folder("theme", &folders.theme),
    };
    let out = match &options.out {
        Some(out) => out.clone(),
        None => folder("out", &folders.out),
    };
    if !report.errors.is_empty() {
        return Err(stop(report));
    }

    // The output folder must not be the journal, hold it, or hold any input.
    let out_real = real_or_planned(&out);
    let inputs = [
        &root,
        &tales_dir,
        &authors_dir,
        &series_dir,
        &public_dir,
        &theme_dir,
    ];
    if inputs
        .iter()
        .any(|input| real_or_planned(input).starts_with(&out_real))
    {
        report.errors.push(Problem::new(format!(
            "the output folder {} is the journal's folder, or holds the journal or one of its folders; choose a folder of its own",
            out.display()
        )));
        return Err(stop(report));
    }

    // The theme.
    let theme = if theme_dir.is_dir() {
        match Theme::load(&theme_dir) {
            Ok(theme) => {
                for skipped in theme.skipped() {
                    report.warnings.push(Problem::at(
                        format!("{}/{skipped}", theme_dir.display()),
                        "is a link that leads outside the theme's folder; it was skipped",
                    ));
                }
                Some(theme)
            }
            Err(e) => {
                report
                    .errors
                    .push(Problem::new(format!("the theme could not be loaded: {e}")));
                None
            }
        }
    } else {
        report.errors.push(Problem::new(format!(
            "no theme: {} is not a folder; give one with --theme, or put the journal's theme in {}/",
            theme_dir.display(),
            folders.theme
        )));
        None
    };

    // The tales.
    let shown = |base: &str, file: &str| format!("{base}/{file}");
    let skipped_link = |report: &mut Report, base: &Path, label: &str, path: &Path| {
        let relative = path.strip_prefix(base).unwrap_or(path);
        report.warnings.push(Problem::at(
            format!("{label}/{}", slashes(relative)),
            "is a link that leads outside the journal (or nowhere); it was skipped",
        ));
    };
    let tales = if tales_dir.is_dir() {
        match read_tales_inside(&tales_dir, &root, Some(&out_real)) {
            Ok((tales, skipped)) => {
                for path in &skipped {
                    skipped_link(&mut report, &tales_dir, &folders.tales, path);
                }
                tales
            }
            Err(e) => {
                report
                    .errors
                    .push(Problem::at(&folders.tales, e.to_string()));
                Vec::new()
            }
        }
    } else {
        report.warnings.push(Problem::at(
            &folders.tales,
            "there is no tales folder, so the journal has no tales",
        ));
        Vec::new()
    };
    for tale in &tales {
        secrets(&mut report, &shown(&folders.tales, &tale.file), &tale.raw);
    }
    let graph = Graph::from_tales(&tales, "posts");
    for e in graph.errors() {
        let problem = Problem::at(shown(&folders.tales, &e.file), e.message.clone());
        match e.kind {
            ErrorKind::BrokenLink => report.warnings.push(problem),
            ErrorKind::Frontmatter | ErrorKind::Parse | ErrorKind::DuplicateSlug => {
                report.errors.push(problem);
            }
        }
    }

    // The authors and the series: a bad file is left out, with a warning.
    let authors = if authors_dir.is_dir() {
        match read_authors_inside(&authors_dir, &root, Some(&out_real)) {
            Ok(read) => {
                for path in &read.skipped {
                    skipped_link(&mut report, &authors_dir, &folders.authors, path);
                }
                for (file, text) in &read.files {
                    secrets(&mut report, &shown(&folders.authors, file), text);
                }
                for problem in read.authors.problems() {
                    report.warnings.push(Problem::new(format!(
                        "{}/{}",
                        folders.authors,
                        problem.describe()
                    )));
                }
                read.authors
            }
            Err(e) => {
                report
                    .errors
                    .push(Problem::at(&folders.authors, e.to_string()));
                agent_tale_core::Authors::default()
            }
        }
    } else {
        agent_tale_core::Authors::default()
    };
    let series = if series_dir.is_dir() {
        match read_series_files(&series_dir) {
            Ok(series) => {
                for problem in series.problems() {
                    report.warnings.push(Problem::new(format!(
                        "{}/{}",
                        folders.series,
                        problem.describe()
                    )));
                }
                for file in series.all() {
                    if let Ok(text) = fs::read_to_string(series_dir.join(&file.file)) {
                        secrets(&mut report, &shown(&folders.series, &file.file), &text);
                    }
                }
                series
            }
            Err(e) => {
                report
                    .errors
                    .push(Problem::at(&folders.series, e.to_string()));
                SeriesFiles::default()
            }
        }
    } else {
        SeriesFiles::default()
    };

    // The journal's own files.
    let mut public: Vec<(String, Vec<u8>)> = Vec::new();
    if public_dir.is_dir() {
        let found = find_files_inside(&public_dir, &root, Some(&out_real));
        for path in &found.skipped {
            skipped_link(&mut report, &public_dir, &folders.public, path);
        }
        for path in found.files {
            let relative = slashes(path.strip_prefix(&public_dir).unwrap_or(&path));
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
    let site = site_from(&settings);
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
    Ok(Prepared {
        warnings: report.warnings,
        files,
        public,
        out,
        tales: tales_built,
    })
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
        extra: settings.extra.clone(),
    }
}

/// A warning for each thing in `text` that looks like a secret.
fn secrets(report: &mut Report, file: &str, text: &str) {
    for secret in find_secrets(text) {
        report.warnings.push(Problem {
            file: Some(file.to_owned()),
            line: Some(secret.line),
            message: secret.describe(),
        });
    }
}

/// `name` under `root`, if it stays inside: through a link too. A folder that does not exist yet
/// is checked by its nearest existing parent.
fn inside(root: &Path, name: &str) -> Result<PathBuf, &'static str> {
    let path = root.join(name);
    if !real_or_planned(&path).starts_with(root) {
        return Err("leads outside the journal through a link");
    }
    Ok(path)
}

/// The real path of `path`, or, when it does not exist yet, of its nearest existing parent with
/// the rest added.
fn real_or_planned(path: &Path) -> PathBuf {
    let path = absolute(path);
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut at = path.as_path();
    loop {
        if let Ok(real) = at.canonicalize() {
            let mut out = real;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                at = parent;
            }
            _ => return path,
        }
    }
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| path.to_path_buf(), |cwd| cwd.join(path))
    }
}

fn slashes(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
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
