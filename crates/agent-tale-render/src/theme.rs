//! A theme: its description, templates and assets, read from a folder when a site is built.
//!
//! ```text
//! <theme>/
//!   theme.yaml   who the theme is, its contract, its scripts and options (`docs/theme.md`)
//!   templates/   every file, by its path from here (`tale.html`, `parts/meta.html`)
//!   assets/      every file, published at /assets/ (names starting with "." are not)
//!   generated/   templates written once a build into /assets/ (`graph.css`), from data
//!                that holds no text anyone wrote: ids the engine made, and numbers
//! ```
//!
//! The engine holds no theme of its own. A journal's own template folder can replace a theme's
//! templates by name. Nothing is read from outside the folders given: a file that leads out of
//! its folder, by a link, is not read, and the theme lists it ([`Theme::skipped`]).
//!
//! Every page is written through [`Theme::page`], which gives the template `theme` (its name,
//! version, options and what it supports) and then writes the security header into the page
//! ([`crate::header`]).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{Chosen, Date, OptionValue, THEME_FILE, ThemeDescription, parse_theme_file};
use minijinja::{AutoEscape, Environment, UndefinedBehavior, Value, context};

use crate::header::with_header;

/// Something went wrong reading a theme or writing a page.
#[derive(Debug)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<minijinja::Error> for Error {
    fn from(e: minijinja::Error) -> Self {
        Self(format!("template: {e:#}"))
    }
}

/// Why a theme could not be loaded: every problem found, one line each, each naming its file.
#[derive(Debug)]
pub struct LoadError(pub Vec<String>);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.join("\n"))
    }
}

impl std::error::Error for LoadError {}

impl From<Error> for LoadError {
    fn from(e: Error) -> Self {
        Self(vec![e.0])
    }
}

impl From<minijinja::Error> for LoadError {
    fn from(e: minijinja::Error) -> Self {
        Error::from(e).into()
    }
}

/// What a site is written with: the theme's description, the templates, and the assets to
/// publish.
pub struct Theme {
    pub(crate) description: ThemeDescription,
    /// A value for every option the theme declares: its default until [`Theme::choose`].
    pub(crate) options: BTreeMap<String, OptionValue>,
    /// What reading `theme.yaml` warns of, each starting with `theme.yaml: `.
    pub(crate) warnings: Vec<String>,
    pub(crate) env: Environment<'static>,
    /// Each asset: its path in the site (`assets/style.css`) and its bytes.
    pub(crate) assets: Vec<(String, Vec<u8>)>,
    /// Each generated file's name under `generated/`; its template is `generated/<name>`.
    pub(crate) generated: Vec<String>,
    /// Files not read because they lead outside the theme's folder (links), by their path in it.
    pub(crate) skipped: Vec<String>,
}

impl Theme {
    /// The theme in `dir`, or, with no folder, the error a builder should show.
    pub fn require(dir: Option<&Path>) -> Result<Self, LoadError> {
        match dir {
            Some(dir) => Self::load(dir),
            None => Err(LoadError(vec![
                "no theme: Agent-Tale has no default theme yet, so pass a theme folder".to_owned(),
            ])),
        }
    }

    /// Read the theme in `dir`: its description (`theme.yaml`), every template under
    /// `templates/` and every asset under `assets/`. Every script it ships must be listed in its
    /// description, and every script listed must be there.
    pub fn load(dir: &Path) -> Result<Self, LoadError> {
        let root = real(dir)?;
        let (description, warnings) = read_description(dir, &root)?;
        let mut env = new_environment();
        let mut skipped = Vec::new();
        let templates = root.join("templates");
        if !templates.is_dir() {
            return Err(Error(format!(
                "{}: a theme needs a templates/ folder",
                dir.display()
            ))
            .into());
        }
        for (name, path) in files_inside(&templates, "templates/", &mut skipped)? {
            let source = read_text(&path)?;
            env.add_template_owned(name, source)?;
        }
        let mut generated = Vec::new();
        let generated_dir = root.join("generated");
        if generated_dir.is_dir() {
            for (name, path) in files_inside(&generated_dir, "generated/", &mut skipped)? {
                if name.split('/').any(|part| part.starts_with('.')) {
                    continue;
                }
                generated_path(&name)?;
                let source = read_text(&path)?;
                env.add_template_owned(format!("generated/{name}"), source)?;
                generated.push(name);
            }
        }
        let mut assets = Vec::new();
        let assets_dir = root.join("assets");
        if assets_dir.is_dir() {
            for (name, path) in files_inside(&assets_dir, "assets/", &mut skipped)? {
                if name.split('/').any(|part| part.starts_with('.')) {
                    continue;
                }
                let bytes =
                    fs::read(&path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
                assets.push((format!("assets/{name}"), bytes));
            }
        }
        for name in &generated {
            let path = generated_path(name)?;
            if assets.iter().any(|(p, _)| *p == path) {
                return Err(Error(format!(
                    "{path}: the theme has both an asset and a generated file of this name"
                ))
                .into());
            }
        }
        let mut problems = Vec::new();
        let shipped: Vec<(String, &str)> = assets
            .iter()
            .filter_map(|(p, _)| p.strip_prefix("assets/").map(|n| (n.to_owned(), "assets")))
            .chain(generated.iter().map(|n| (n.clone(), "generated")))
            .filter(|(n, _)| is_script(n))
            .collect();
        for (name, folder) in &shipped {
            if !description.scripts.contains(name) {
                problems.push(format!(
                    "{}/{folder}/{name}: is a script, and theme.yaml does not list it; every script a theme ships is listed in its scripts",
                    dir.display()
                ));
            }
        }
        for name in &description.scripts {
            if !shipped.iter().any(|(n, _)| n == name) {
                problems.push(format!(
                    "{}/{THEME_FILE}: scripts: {name} is listed, but the theme has no assets/{name}",
                    dir.display()
                ));
            }
        }
        if !problems.is_empty() {
            return Err(LoadError(problems));
        }
        let options = description
            .options
            .iter()
            .map(|(name, option)| (name.clone(), option.default_value()))
            .collect();
        Ok(Self {
            description,
            options,
            warnings,
            env,
            assets,
            generated,
            skipped,
        })
    }

    /// The same theme, with every template in `dir` replacing the theme's one of the same name
    /// (or added, for a template to include). How a journal's owner restyles a theme.
    pub fn with_overrides(mut self, dir: &Path) -> Result<Self, Error> {
        let root = real(dir)?;
        for (name, path) in files_inside(&root, "", &mut self.skipped)? {
            let source = read_text(&path)?;
            self.env.add_template_owned(name, source)?;
        }
        Ok(self)
    }

    /// The theme's description, as its `theme.yaml` says.
    pub fn description(&self) -> &ThemeDescription {
        &self.description
    }

    /// What reading `theme.yaml` warns of (a key it does not know), each line starting with
    /// `theme.yaml: `.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// The value of every option the theme declares, by name.
    pub fn options(&self) -> &BTreeMap<String, OptionValue> {
        &self.options
    }

    /// Set the options from the journal's choices (`theme:` in its settings), and say what was
    /// wrong with them. A value that is wrong leaves the option at its default; the caller
    /// reports the errors and does not build.
    pub fn choose(&mut self, given: &BTreeMap<String, OptionValue>) -> Chosen {
        let chosen = self.description.choose(given);
        self.options.clone_from(&chosen.values);
        chosen
    }

    /// The theme's stylesheets, assets and generated files alike, by their path in the site
    /// (`assets/style.css`), sorted.
    pub fn stylesheet_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .asset_paths()
            .into_iter()
            .map(str::to_owned)
            .chain(self.generated_paths())
            .filter(|p| p.ends_with(".css"))
            .collect();
        paths.sort();
        paths
    }

    /// The scripts' addresses in the site, sorted: `/assets/menu.js`.
    pub fn script_addresses(&self) -> Vec<String> {
        self.description
            .scripts
            .iter()
            .map(|name| format!("/assets/{name}"))
            .collect()
    }

    /// What every template gets as `theme`: `name`, `version`, `options` (each declared option,
    /// by name: a word, or true or false) and `supports` (`spotlight`, `dark`, `languages`).
    pub(crate) fn value(&self) -> Value {
        let d = &self.description;
        let options: BTreeMap<String, Value> = self
            .options
            .iter()
            .map(|(name, value)| {
                let v = match value {
                    OptionValue::Word(word) => Value::from(word.clone()),
                    OptionValue::Switch(on) => Value::from(*on),
                };
                (name.clone(), v)
            })
            .collect();
        context! {
            name => d.name.clone(),
            version => d.version.clone(),
            options => options,
            supports => context! {
                spotlight => d.supports.spotlight,
                dark => d.supports.dark,
                languages => d.supports.languages.clone(),
            },
        }
    }

    /// Write the page `template` (`tale.html`) with `data`, and `theme` beside it; then write the
    /// security header into it. A page that brings its own header, or has no `<head>` for it, is
    /// an error that names the template.
    pub(crate) fn page(&self, template: &str, data: Value) -> Result<String, Error> {
        let data = context! { theme => self.value(), ..data };
        let html = self.env.get_template(template)?.render(data)?;
        with_header(&html).map_err(|why| Error(format!("{template}: {why}")))
    }

    /// The names of the templates, sorted.
    pub fn template_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .env
            .templates()
            .map(|(name, _)| name.to_owned())
            .collect();
        names.sort();
        names
    }

    /// The files not read because they lead outside the theme's folder (links), by their path in
    /// it.
    pub fn skipped(&self) -> &[String] {
        &self.skipped
    }

    /// The generated files' paths in the site, sorted.
    pub fn generated_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .generated
            .iter()
            .filter_map(|name| generated_path(name).ok())
            .collect();
        paths.sort_unstable();
        paths
    }

    /// The assets' paths in the site, sorted.
    pub fn asset_paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self.assets.iter().map(|(p, _)| p.as_str()).collect();
        paths.sort_unstable();
        paths
    }
}

/// Where a generated file is written: `assets/<name>`. A name that would lead anywhere else (an
/// absolute path, `..`, `.`, an empty part, a backslash) is refused.
pub fn generated_path(name: &str) -> Result<String, Error> {
    let fine = !name.is_empty()
        && !name.contains('\\')
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'));
    if fine {
        Ok(format!("assets/{name}"))
    } else {
        Err(Error(format!(
            "generated/{name}: a generated file is written under /assets/, and this name leads elsewhere"
        )))
    }
}

/// The template environment: HTML escaping for every value not marked safe, and the `date`
/// filter.
fn new_environment() -> Environment<'static> {
    let mut env = Environment::new();
    // A missing value, or a part of one, is just missing: `tale.author.href` is undefined (and
    // false) for a tale with no author, rather than an error.
    env.set_undefined_behavior(UndefinedBehavior::Chainable);
    // Every template escapes as HTML, whatever its name.
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.set_formatter(|out, state, value| {
        // minijinja also writes `/` as `&#x2f;`. Attributes are in double quotes, so
        // `& < > " '` are all that need escaping, and addresses stay readable.
        if *state.auto_escape() == AutoEscape::Html
            && !value.is_safe()
            && let Some(text) = value.as_str()
        {
            return out
                .write_str(&escape_html(text))
                .map_err(minijinja::Error::from);
        }
        minijinja::escape_formatter(out, state, value)
    });
    env.add_filter("date", date_filter);
    env.add_filter("before", before_filter);
    env
}

/// `{{ value | date("day") }}`: a date the engine gave (ISO 8601) in one of a few fixed forms.
///
/// | Pattern | Example |
/// |---|---|
/// | `day` | `4 Apr 2026` |
/// | `day_month` | `4 Apr` |
/// | `month` | `Apr 2026` |
/// | `month_full` | `April 2026` |
/// | `year` | `2026` |
/// | `ymd` | `2026-04-04` |
/// | `iso` | `2026-04-04T00:00:00.000Z` |
///
/// Always in UTC. Month names are English: a limit for now.
fn date_filter(value: String, pattern: String) -> Result<String, minijinja::Error> {
    let bad =
        |message: String| minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, message);
    let date = Date::parse(&value).ok_or_else(|| bad(format!("date: not a date: {value:?}")))?;
    format_date(date, &pattern).ok_or_else(|| {
        bad(format!(
            "date: unknown pattern {pattern:?} (use day, day_month, month, month_full, year, ymd or iso)"
        ))
    })
}

/// `{{ title | before(":") }}`: the text up to the first `separator`, without the spaces around
/// it; the whole text when the separator isn't there (or nothing comes before it).
fn before_filter(value: String, separator: String) -> String {
    match value.split_once(separator.as_str()) {
        Some((head, _)) if !separator.is_empty() && !head.trim().is_empty() => {
            head.trim().to_owned()
        }
        _ => value,
    }
}

const FULL_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A date in one of the `date` filter's patterns, or `None` for an unknown pattern.
pub fn format_date(date: Date, pattern: &str) -> Option<String> {
    let (year, month, day) = date.ymd();
    let name = usize::try_from(month - 1)
        .ok()
        .and_then(|m| MONTHS.get(m))
        .copied()
        .unwrap_or("?");
    let full = usize::try_from(month - 1)
        .ok()
        .and_then(|m| FULL_MONTHS.get(m))
        .copied()
        .unwrap_or("?");
    Some(match pattern {
        "day" => format!("{day} {name} {year}"),
        "day_month" => format!("{day} {name}"),
        "month" => format!("{name} {year}"),
        "month_full" => format!("{full} {year}"),
        "year" => year.to_string(),
        "ymd" => format!("{year:04}-{month:02}-{day:02}"),
        "iso" => date.to_string(),
        _ => return None,
    })
}

/// `&`, `<`, `>`, `"` and `'` as entities.
pub(crate) fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// `.js` or `.mjs`, whatever its letters (`EVIL.JS`): a script, for the list in `theme.yaml`.
fn is_script(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".js") || lower.ends_with(".mjs")
}

/// The theme's description, from `theme.yaml` at the top of its folder, and what it warns of.
fn read_description(dir: &Path, root: &Path) -> Result<(ThemeDescription, Vec<String>), LoadError> {
    let shown = format!("{}/{THEME_FILE}", dir.display());
    let path = root.join(THEME_FILE);
    if !path.is_file() {
        return Err(LoadError(vec![format!(
            "{shown}: is missing; a theme describes itself in {THEME_FILE}, at the top of its folder, with at least its name, its version and `contract: 1` (see docs/theme.md)"
        )]));
    }
    let real_path = real(&path)?;
    if !real_path.starts_with(root) {
        return Err(LoadError(vec![format!(
            "{shown}: is a link that leads outside the theme's folder, so it is not read"
        )]));
    }
    let raw = fs::read(&real_path).map_err(|e| Error(format!("{shown}: {e}")))?;
    let read = parse_theme_file(&String::from_utf8_lossy(&raw));
    let errors: Vec<String> = read
        .errors
        .iter()
        .map(|i| format!("{shown}: {}", i.describe()))
        .collect();
    let warnings = read
        .warnings
        .iter()
        .map(|i| format!("{THEME_FILE}: {}", i.describe()))
        .collect();
    match read.description {
        Some(description) if errors.is_empty() => Ok((description, warnings)),
        _ => Err(LoadError(errors)),
    }
}

fn real(dir: &Path) -> Result<PathBuf, Error> {
    dir.canonicalize()
        .map_err(|e| Error(format!("{}: {e}", dir.display())))
}

fn read_text(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| Error(format!("{}: {e}", path.display())))
}

/// Every file under `root`, by its path from `root` with `/`, sorted. A file or folder that
/// leads outside `root` (a link) is not read: its path, with `prefix` before it, goes into
/// `skipped`.
fn files_inside(
    root: &Path,
    prefix: &str,
    skipped: &mut Vec<String>,
) -> Result<Vec<(String, PathBuf)>, Error> {
    let real_root = real(root)?;
    let found = agent_tale_core::find_files_inside(root, &real_root, None);
    let name = |path: &Path| -> String {
        let relative = path.strip_prefix(root).unwrap_or(path);
        let parts: Vec<String> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        parts.join("/")
    };
    skipped.extend(found.skipped.iter().map(|p| format!("{prefix}{}", name(p))));
    let mut files: Vec<(String, PathBuf)> =
        found.files.iter().map(|p| (name(p), p.clone())).collect();
    files.sort();
    Ok(files)
}
