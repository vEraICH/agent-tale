//! The page templates: built in, and replaceable one by one from a folder.

use std::fmt;
use std::fs;
use std::path::Path;

use minijinja::{AutoEscape, Environment};

/// The built-in templates, by name.
const BUILT_IN: [(&str, &str); 5] = [
    ("base.html", include_str!("../templates/base.html")),
    ("header.html", include_str!("../templates/header.html")),
    ("footer.html", include_str!("../templates/footer.html")),
    ("flask.html", include_str!("../templates/flask.html")),
    ("tale.html", include_str!("../templates/tale.html")),
];

/// Something went wrong reading or writing a page.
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

/// The templates a site is written with. Every value is escaped as HTML, except the tale's
/// body, which the renderer has already made safe.
pub struct Templates {
    pub(crate) env: Environment<'static>,
}

impl Templates {
    /// The built-in templates.
    pub fn built_in() -> Self {
        let mut env = Environment::new();
        env.set_formatter(|out, state, value| {
            // minijinja also writes `/` as `&#x2f;`. Every attribute here is in double quotes,
            // so `& < > " '` are all that need escaping, and addresses stay readable.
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
        for (name, source) in BUILT_IN {
            // The built-in templates are tested; a broken one is a bug in this crate.
            if let Err(e) = env.add_template(name, source) {
                unreachable!("built-in template {name}: {e}");
            }
        }
        Self { env }
    }

    /// The built-in templates, with every `.html` file in `dir` replacing the one of the same
    /// name (or adding a new one, for a template to include). This is how a journal's owner
    /// restyles it.
    pub fn with_overrides(dir: &Path) -> Result<Self, Error> {
        let mut templates = Self::built_in();
        let entries = fs::read_dir(dir).map_err(|e| Error(format!("{}: {e}", dir.display())))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|x| x != "html") || !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let source =
                fs::read_to_string(&path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
            templates.env.add_template_owned(name, source)?;
        }
        Ok(templates)
    }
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
