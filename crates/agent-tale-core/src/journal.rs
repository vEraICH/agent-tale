//! A journal on disk, opened and read the one way every program does it: `agent-tale build`,
//! `check` and `dev`, and the door.
//!
//! [`open`] reads the settings and finds each folder, refusing any that leads outside the
//! journal. [`read`] reads the tales, the authors and the series, without following a link out of
//! the journal and without entering the output folder, and reports what it found the way `build`
//! does. Nothing here needs a theme, and nothing is written.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::author::Authors;
use crate::files::{read_authors_inside, read_tales_inside};
use crate::graph::{ErrorKind, Graph};
use crate::secrets::find_secrets;
use crate::series_file::{SeriesFiles, read_series_files};
use crate::settings::{SETTINGS_FILE, Settings, parse_settings};
use crate::tale::Tale;

/// One problem: the file it is in (from the journal's folder) and the line, when known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub message: String,
}

impl Problem {
    /// A problem with no file.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            file: None,
            line: None,
            message: message.into(),
        }
    }

    /// A problem in a file.
    pub fn at(file: impl Into<String>, message: impl Into<String>) -> Self {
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

/// Why a journal could not be opened or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The folder is not a journal (no settings file), or does not exist.
    NotAJournal(String),
    /// The journal has problems.
    Problems(Report),
}

/// A journal opened: its folder, its settings, and where each of its parts is.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The journal's folder, real (canonicalised).
    pub root: PathBuf,
    pub settings: Settings,
    pub tales: PathBuf,
    pub authors: PathBuf,
    pub series: PathBuf,
    pub public: PathBuf,
    /// The theme: the journal's own folder, or the one given.
    pub theme: PathBuf,
    /// The output folder, as given or from the settings.
    pub out: PathBuf,
    /// The output folder's real path (or where it would be): never read as input.
    pub out_real: PathBuf,
}

/// Open the journal in `dir`: read its settings, and find each folder. `theme` and `out` are
/// folders given by the person (anywhere); the settings' own folders must stay inside the
/// journal. Settings warnings, and secrets in the settings, go into `report`. A bad settings
/// file, a folder leading out, or an output folder that holds the journal stops here.
pub fn open(
    dir: &Path,
    theme: Option<&Path>,
    out: Option<&Path>,
    report: &mut Report,
) -> Result<Opened, Failure> {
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
    let stop = |report: &mut Report| Failure::Problems(std::mem::take(report));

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
    let raw = match fs::read(&settings_real) {
        Ok(raw) => raw,
        Err(e) => {
            report
                .errors
                .push(Problem::at(SETTINGS_FILE, e.to_string()));
            return Err(stop(report));
        }
    };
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
    secrets(report, SETTINGS_FILE, &String::from_utf8_lossy(&raw));

    let folders = settings.folders.clone();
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
    let tales = folder("tales", &folders.tales);
    let authors = folder("authors", &folders.authors);
    let series = folder("series", &folders.series);
    let public = folder("public", &folders.public);
    let theme = match theme {
        Some(theme) => theme.to_path_buf(),
        None => folder("theme", &folders.theme),
    };
    let out = match out {
        Some(out) => out.to_path_buf(),
        None => folder("out", &folders.out),
    };
    if !report.errors.is_empty() {
        return Err(stop(report));
    }
    let out_real = real_or_planned(&out);
    let inputs = [&root, &tales, &authors, &series, &public, &theme];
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
    Ok(Opened {
        root,
        settings,
        tales,
        authors,
        series,
        public,
        theme,
        out,
        out_real,
    })
}

/// What a journal holds, read.
#[derive(Debug, Clone)]
pub struct Contents {
    pub tales: Vec<Tale>,
    pub graph: Graph,
    pub authors: Authors,
    pub series: SeriesFiles,
}

/// Read the tales, the authors and the series, and put what is wrong into `report`: a tale's
/// frontmatter that fails and two tales with one slug are errors; a broken wikilink, a bad author
/// or series file (left out), a link out of the journal (skipped) and anything that looks like a
/// secret are warnings. With `instead`, that tale is read in place of the file with the same path
/// in the tales folder (or added): how the door checks a tale before it writes it.
/// Whether `address` (`/images/a.png`) is a file in the journal's public folder, and not a link
/// that leads out of it.
fn is_public_file(opened: &Opened, address: &str) -> bool {
    let path = opened.public.join(address.trim_start_matches('/'));
    let (Ok(real), Ok(public)) = (path.canonicalize(), opened.public.canonicalize()) else {
        return false;
    };
    real.is_file() && real.starts_with(public)
}

pub fn read(opened: &Opened, instead: Option<Tale>, report: &mut Report) -> Contents {
    let folders = &opened.settings.folders;
    let shown = |base: &str, file: &str| format!("{base}/{file}");
    let skipped_link = |report: &mut Report, base: &Path, label: &str, path: &Path| {
        let relative = path.strip_prefix(base).unwrap_or(path);
        report.warnings.push(Problem::at(
            format!("{label}/{}", slashes(relative)),
            "is a link that leads outside the journal (or nowhere); it was skipped",
        ));
    };
    let mut tales = if opened.tales.is_dir() {
        match read_tales_inside(&opened.tales, &opened.root, Some(&opened.out_real)) {
            Ok((tales, skipped)) => {
                for path in &skipped {
                    skipped_link(report, &opened.tales, &folders.tales, path);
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
        if instead.is_none() {
            report.warnings.push(Problem::at(
                &folders.tales,
                "there is no tales folder, so the journal has no tales",
            ));
        }
        Vec::new()
    };
    if let Some(tale) = instead {
        match tales.iter_mut().find(|t| t.file == tale.file) {
            Some(old) => *old = tale,
            None => tales.push(tale),
        }
    }
    for tale in &tales {
        secrets(report, &shown(&folders.tales, &tale.file), &tale.raw);
        // A cover is a file of the journal's own: in public/, and not a link out of it.
        if let Ok(fm) = &tale.frontmatter
            && let Some(cover) = &fm.cover
            && !is_public_file(opened, cover)
        {
            report.errors.push(Problem::at(
                shown(&folders.tales, &tale.file),
                format!(
                    "cover: {cover} is not a file in {}/; put the picture there",
                    folders.public
                ),
            ));
        }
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

    let authors = if opened.authors.is_dir() {
        match read_authors_inside(&opened.authors, &opened.root, Some(&opened.out_real)) {
            Ok(read) => {
                for path in &read.skipped {
                    skipped_link(report, &opened.authors, &folders.authors, path);
                }
                for (file, text) in &read.files {
                    secrets(report, &shown(&folders.authors, file), text);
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
                Authors::default()
            }
        }
    } else {
        Authors::default()
    };
    let series = if opened.series.is_dir() {
        match read_series_files(&opened.series) {
            Ok(series) => {
                for problem in series.problems() {
                    report.warnings.push(Problem::new(format!(
                        "{}/{}",
                        folders.series,
                        problem.describe()
                    )));
                }
                for file in series.all() {
                    if let Ok(text) = fs::read_to_string(opened.series.join(&file.file)) {
                        secrets(report, &shown(&folders.series, &file.file), &text);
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
    Contents {
        tales,
        graph,
        authors,
        series,
    }
}

/// A warning for each thing in `text` that looks like a secret.
pub fn secrets(report: &mut Report, file: &str, text: &str) {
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
pub fn real_or_planned(path: &Path) -> PathBuf {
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

/// A path with `/` between its parts, whatever the system's separator.
pub fn slashes(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}
