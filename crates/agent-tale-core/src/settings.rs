//! A journal's settings: `agent-tale.yaml`, at the top of its folder. Its presence is what makes a
//! folder a journal.
//!
//! Problems are reported as a tale's are: the key's path and a plain message. A key this file
//! does not know is a warning that names it, so a typo like `adress` does not pass silently.
//! Every folder named here must stay inside the journal: a relative path with no `..` (whether
//! it leads out through a link is checked where the folders are opened).

use std::collections::BTreeMap;

use saphyr::{LoadableYamlNode, YamlOwned};

use crate::frontmatter::{Issue, PathSegment};
use crate::js::utf16_len;
use crate::theme_file::OptionValue;

mod vocabulary;

pub use vocabulary::{
    About, Calendar, ELSEWHERE_LIMIT, Greeting, Place, Spotlight, primary_language,
};

/// The settings file's name.
pub const SETTINGS_FILE: &str = "agent-tale.yaml";

/// A journal's settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub title: String,
    /// The site's address, with no `/` at the end: `https://journal.example`.
    pub address: Option<String>,
    pub description: Option<String>,
    /// `en` unless set.
    pub language: String,
    /// A label for this build, for a theme to show.
    pub build: Option<String>,
    /// The share picture's address inside the site: `/share.png`.
    pub share_image: Option<String>,
    pub share_image_alt: Option<String>,
    pub menu: Vec<SettingsLink>,
    pub footer: Vec<SettingsGroup>,
    pub licence: Option<String>,
    pub folders: Folders,
    /// The journal's vocabulary (D42): what it says, for every theme to show.
    pub spotlight: Option<Spotlight>,
    pub greeting: Option<Greeting>,
    pub about: Option<About>,
    pub elsewhere: Vec<Place>,
    /// The era a date is shown in: as set, or Buddhist for Thai and the common era otherwise.
    pub calendar: Calendar,
    /// The journal's choices for its theme's options (`theme:`), by name, as written: a word or
    /// on/off. Checked against the theme when it is loaded ([`crate::ThemeDescription::choose`]).
    pub theme: BTreeMap<String, OptionValue>,
    /// Old addresses, each with where it went: the build writes a small page at each.
    pub redirects: Vec<Redirect>,
}

/// An old address kept alive (D30): a reader who comes to `from` is sent on to `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    /// An address inside the site: `/posts/welcome`.
    pub from: String,
    /// An address inside the site (`/tales/welcome/`, a fragment allowed) or a full `https://`
    /// address.
    pub to: String,
}

impl Redirect {
    /// Where its page is written, inside the site: `posts/welcome/index.html` for
    /// `/posts/welcome` (static hosts serve it for that address with or without a final `/`),
    /// and a `from` that ends in an extension as it is: `old/feed.xml`.
    pub fn file(&self) -> String {
        let path = self.from.trim_start_matches('/');
        if extension(&self.from).is_some() {
            path.to_owned()
        } else {
            format!("{}/index.html", path.trim_end_matches('/'))
        }
    }
}

/// The extension a site address ends in, if it ends in one: `xml` for `/old/feed.xml`. One to
/// five letters and digits, at least one a letter, after the last part's last dot; so
/// `/posts/v1.2` and `/posts/x/` have none.
fn extension(address: &str) -> Option<&str> {
    let last = address.rsplit('/').next()?;
    let (_, ext) = last.rsplit_once('.')?;
    let fine = (1..=5).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.chars().any(|c| c.is_ascii_alphabetic());
    fine.then_some(ext)
}

/// At most this many redirects.
pub const REDIRECTS_LIMIT: usize = 1_000;

/// A link: what it says, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsLink {
    pub label: String,
    pub to: String,
}

/// A group of links in the footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsGroup {
    pub title: String,
    pub links: Vec<SettingsLink>,
}

/// Where the parts of a journal are, each relative to its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    pub tales: String,
    pub authors: String,
    pub series: String,
    pub public: String,
    pub theme: String,
    pub out: String,
    /// Whether the settings file names the theme's folder itself (`folders: { theme: … }`). Then
    /// the folder must be there: a journal that names its theme never falls back to the theme
    /// built into the program in silence.
    pub theme_named: bool,
}

impl Default for Folders {
    fn default() -> Self {
        Self {
            tales: "tales".into(),
            authors: "authors".into(),
            series: "series".into(),
            public: "public".into(),
            theme: "theme".into(),
            out: "_site".into(),
            theme_named: false,
        }
    }
}

/// What reading the settings found: the settings (when there are no errors), the errors, and the
/// warnings (keys it does not know).
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRead {
    pub settings: Option<Settings>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

const KEYS: [&str; 19] = [
    "title",
    "address",
    "description",
    "language",
    "build",
    "share_image",
    "share_image_alt",
    "menu",
    "footer",
    "licence",
    "folders",
    "extra",
    "redirects",
    "theme",
    "spotlight",
    "greeting",
    "about",
    "elsewhere",
    "calendar",
];
const FOLDER_KEYS: [&str; 6] = ["tales", "authors", "series", "public", "theme", "out"];

/// The error `extra` gives since rust-16 (D40, D42).
const EXTRA_GONE: &str = "is no longer a setting. What the journal says goes to one of spotlight, greeting, about or elsewhere; how its theme looks goes to theme:, if the theme has the option (see docs/journal.md)";

/// Read and check `agent-tale.yaml`'s text.
pub fn parse_settings(raw: &str) -> SettingsRead {
    let mut r = Reader::default();
    let data = match YamlOwned::load_from_str(raw) {
        Ok(mut docs) if docs.len() == 1 => docs.remove(0),
        Ok(docs) if docs.is_empty() => YamlOwned::Mapping(saphyr::MappingOwned::new()),
        Ok(_) => {
            r.error(&[], "holds more than one YAML document");
            return r.finish(None);
        }
        Err(e) => {
            r.error(&[], &format!("could not be read as YAML: {e}"));
            return r.finish(None);
        }
    };
    // A file with keys but no values (`title:` alone) is still a mapping; only a bare value or
    // a list is not.
    let data = if matches!(data, YamlOwned::Value(saphyr::ScalarOwned::Null)) {
        YamlOwned::Mapping(saphyr::MappingOwned::new())
    } else {
        data
    };
    let Some(map) = data.as_mapping() else {
        r.error(
            &[],
            "must be a list of keys and values, starting with `title:`",
        );
        return r.finish(None);
    };
    for key in map.keys() {
        match key.as_str() {
            Some(k) if KEYS.contains(&k) => {}
            Some(k) => r.warn(&[k], "is not a setting Agent-Tale knows; it is ignored"),
            None => r.warn(&[], "has a key that is not text; it is ignored"),
        }
    }
    let get = |key: &str| data.as_mapping_get(key);

    let title = match get("title") {
        None => {
            r.error(&["title"], "is required");
            String::new()
        }
        Some(v) => r.text(&["title"], v, 100),
    };
    let address = get("address").map(|v| {
        let text = r.text(&["address"], v, 2048);
        r.address(&text)
    });
    let description = get("description").map(|v| r.text(&["description"], v, 300));
    let language = get("language").map_or_else(
        || "en".to_owned(),
        |v| {
            let text = r.text(&["language"], v, 35);
            let fine = !text.is_empty()
                && text
                    .split('-')
                    .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()));
            if !fine {
                r.error(&["language"], "must be a language tag, such as en or th");
            }
            text
        },
    );
    let build = get("build").map(|v| r.text(&["build"], v, 100));
    let share_image = get("share_image").map(|v| {
        let text = r.text(&["share_image"], v, 2048);
        if !is_site_address(&text) || text.ends_with('/') {
            r.error(
                &["share_image"],
                "must be an address inside the site, such as /share.png (a site address, not a file path)",
            );
        }
        text
    });
    let share_image_alt = get("share_image_alt").map(|v| r.text(&["share_image_alt"], v, 200));
    let menu = get("menu").map_or_else(Vec::new, |v| r.links(&["menu"], v));
    let footer = get("footer").map_or_else(Vec::new, |v| r.groups(v));
    let licence = get("licence").map(|v| r.text(&["licence"], v, 300));
    let folders = get("folders").map_or_else(Folders::default, |v| r.folders(v));
    if get("extra").is_some() {
        r.error(&["extra"], EXTRA_GONE);
    }
    let spotlight = get("spotlight").and_then(|v| r.spotlight(v));
    let greeting = get("greeting").and_then(|v| r.greeting(v));
    let about = get("about").and_then(|v| r.about(v));
    let elsewhere = get("elsewhere").map_or_else(Vec::new, |v| r.elsewhere(v));
    let calendar = get("calendar")
        .and_then(|v| r.calendar(v))
        .unwrap_or_else(|| Calendar::for_language(&language));
    let theme = get("theme").map_or_else(BTreeMap::new, |v| r.theme(v));
    let redirects = get("redirects").map_or_else(Vec::new, |v| r.redirects(v, address.as_deref()));

    let settings = Settings {
        title,
        address,
        description,
        language,
        build,
        share_image,
        share_image_alt,
        menu,
        footer,
        licence,
        folders,
        spotlight,
        greeting,
        about,
        elsewhere,
        calendar,
        theme,
        redirects,
    };
    r.finish(Some(settings))
}

/// An address inside the site: starts with `/` but not `//`, and holds no `..`, `\` or white
/// space.
fn is_site_address(text: &str) -> bool {
    text.starts_with('/')
        && !text.starts_with("//")
        && !text.contains('\\')
        && !text.chars().any(char::is_whitespace)
        && !text.split(['/', '?', '#']).any(|part| part == "..")
}

/// Why `text` is not an address inside the site for a redirect, if it is not: it starts with `/`,
/// and has no `//`, no part that starts with a dot (`..`, `.`, a hidden file), no query, no
/// scheme, no `\\`, no `%`, no white space, no control character and none of `"` `'` `<` `>`
/// `` ` ``. A fragment is allowed when `fragment` is.
fn site_address_problem(text: &str, fragment: bool) -> Option<&'static str> {
    let (path, after) = match text.split_once('#') {
        Some((path, after)) => (path, Some(after)),
        None => (text, None),
    };
    let unsafe_char = |c: char| {
        c.is_control()
            || c.is_whitespace()
            || matches!(c, '\\' | '%' | '"' | '\'' | '<' | '>' | '`')
    };
    if !text.starts_with('/') {
        return Some("must start with /");
    }
    if text.starts_with("//") {
        return Some("must not start with //, which browsers read as another site");
    }
    if after.is_some() && !fragment {
        return Some("must not have a fragment (#…)");
    }
    if text.contains('?') {
        return Some("must not have a query (?…)");
    }
    if text.chars().any(unsafe_char) {
        return Some(
            "must not hold white space, a control character, %, \\, or any of \" ' < > `: write the address's characters as they are",
        );
    }
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    if trimmed.contains("//") {
        return Some("must not have an empty part (//)");
    }
    if trimmed.split('/').skip(1).any(|part| part.starts_with('.')) {
        return Some("must not have a part that starts with a dot, such as .. or .hidden");
    }
    if after.is_some_and(|f| f.contains('#')) {
        return Some("must have at most one #");
    }
    None
}

/// The first character in `text` that does not show, if there is one: a soft hyphen, a zero-width
/// space or joiner, a mark that turns text right to left (U+202E and its kin), a word joiner, an
/// invisible operator or a byte order mark. An address holding one reads as another.
fn hidden_char(text: &str) -> Option<char> {
    text.chars().find(|&c| {
        matches!(
            c,
            '\u{00AD}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
    })
}

/// The message for a character that does not show.
fn hidden_problem(c: char) -> String {
    format!(
        "must not hold U+{:04X}, a character that does not show: write the address's characters as they are",
        u32::from(c)
    )
}

/// Whether a redirect from `from` to `to` would send the reader back to the page itself: the same
/// address inside the site, with or without a final `/`, a fragment or the site's own address in
/// front, and without regard to case (a host that ignores case serves both from one file).
fn sends_to_itself(from: &str, to: &str, address: Option<&str>) -> bool {
    let lower = to.to_lowercase();
    let mut path = lower.as_str();
    if let Some(site) = address.map(str::to_lowercase)
        && let Some(rest) = lower.strip_prefix(site.as_str())
        && (rest.is_empty() || rest.starts_with(['/', '#']))
    {
        path = &lower[site.len()..];
    }
    if path.is_empty() || path.starts_with('#') {
        path = "/";
    }
    if !path.starts_with('/') {
        return false;
    }
    let path = path.split('#').next().unwrap_or_default();
    let page = |p: &str| p.trim_end_matches('/').to_owned();
    page(path) == page(&from.to_lowercase())
}

/// A folder's path: relative, plain names only, `/` between them.
fn is_plain_relative(text: &str) -> bool {
    !text.is_empty()
        && !text.contains('\\')
        && !text.starts_with('/')
        && !(text.len() >= 2 && text.as_bytes()[1] == b':')
        && text
            .trim_end_matches('/')
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Why `to` is not where a redirect may go, if it is not: an address inside the site, or a full
/// `https://` address.
fn target_problem(to: &str) -> Option<String> {
    const SHAPE: &str = "must be an address inside the site (such as /tales/welcome/) or a full https:// address (such as https://example.com/)";
    if let Some(c) = hidden_char(to) {
        return Some(hidden_problem(c));
    }
    if to.starts_with('/') {
        return site_address_problem(to, true)
            .map(|p| format!("{p} (an address inside the site, such as /tales/welcome/)"));
    }
    let lower = to.to_ascii_lowercase();
    if lower.starts_with("http://") {
        return Some(
            "must use https://, not http://: a reader sent to http:// leaves this site for a page anyone on the way can read or change".to_owned(),
        );
    }
    if !lower.starts_with("https://") {
        return Some(SHAPE.to_owned());
    }
    let shaped = !to.chars().any(|c| {
        c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '\'' | '<' | '>' | '`')
    });
    let fine = shaped
        && url::Url::parse(to).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        });
    (!fine).then(|| {
        format!("{SHAPE}; this one is not a full https:// address with a host, no user name or password, and no white space or quotes")
    })
}

#[derive(Default)]
struct Reader {
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}

fn path(keys: &[&str]) -> Vec<PathSegment> {
    keys.iter()
        .map(|k| match k.parse::<usize>() {
            Ok(i) => PathSegment::Index(i),
            Err(_) => PathSegment::Key((*k).to_owned()),
        })
        .collect()
}

impl Reader {
    fn error(&mut self, keys: &[&str], message: &str) {
        self.errors.push(Issue {
            path: path(keys),
            message: message.to_owned(),
        });
    }

    fn warn(&mut self, keys: &[&str], message: &str) {
        self.warnings.push(Issue {
            path: path(keys),
            message: message.to_owned(),
        });
    }

    fn finish(self, settings: Option<Settings>) -> SettingsRead {
        let settings = if self.errors.is_empty() {
            settings
        } else {
            None
        };
        SettingsRead {
            settings,
            errors: self.errors,
            warnings: self.warnings,
        }
    }

    fn text(&mut self, keys: &[&str], value: &YamlOwned, max: usize) -> String {
        match value.as_str() {
            Some(s) => {
                if utf16_len(s) > max {
                    self.error(
                        keys,
                        &format!("must be at most {max} characters long (an emoji counts as two)"),
                    );
                }
                s.to_owned()
            }
            None => {
                self.error(
                    keys,
                    "must be text (a number or a date must be in quotes, such as \"20261217.1\")",
                );
                String::new()
            }
        }
    }

    fn address(&mut self, text: &str) -> String {
        let parsed = url::Url::parse(text).ok().filter(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host().is_some()
                && u.path() == "/"
                && u.query().is_none()
                && u.fragment().is_none()
                && u.username().is_empty()
                && u.password().is_none()
        });
        if parsed.is_none() {
            self.error(
                &["address"],
                "must be the site's address, such as https://journal.example, with no path after it",
            );
        }
        text.trim_end_matches('/').to_owned()
    }

    fn unknown_keys(&mut self, keys: &[&str], value: &YamlOwned, known: &[&str]) {
        if let Some(map) = value.as_mapping() {
            for key in map.keys().filter_map(YamlOwned::as_str) {
                if !known.contains(&key) {
                    let mut at = keys.to_vec();
                    at.push(key);
                    self.warn(&at, "is not a setting Agent-Tale knows; it is ignored");
                }
            }
        }
    }

    fn links(&mut self, keys: &[&str], value: &YamlOwned) -> Vec<SettingsLink> {
        let Some(items) = value.as_vec() else {
            self.error(keys, "must be a list of links, each with `label` and `to`");
            return Vec::new();
        };
        let mut links = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let index = i.to_string();
            let mut at = keys.to_vec();
            at.push(&index);
            if item.as_mapping().is_none() {
                self.error(&at, "must be a link with `label` and `to`");
                continue;
            }
            self.unknown_keys(&at, item, &["label", "to"]);
            let mut field = |name: &str, max: usize| {
                let mut here = at.clone();
                here.push(name);
                match item.as_mapping_get(name) {
                    Some(v) => self.text(&here, v, max),
                    None => {
                        self.error(&here, "is required");
                        String::new()
                    }
                }
            };
            let label = field("label", 100);
            let to = field("to", 2048);
            let fine = is_site_address(&to)
                || to.starts_with('#')
                || url::Url::parse(&to)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "mailto"));
            if !to.is_empty() && !fine {
                let mut here = at.clone();
                here.push("to");
                self.error(
                    &here,
                    "must be an address inside the site (such as /tales/) or a full URL (such as https://example.com)",
                );
            }
            links.push(SettingsLink { label, to });
        }
        links
    }

    fn groups(&mut self, value: &YamlOwned) -> Vec<SettingsGroup> {
        let Some(items) = value.as_vec() else {
            self.error(
                &["footer"],
                "must be a list of groups, each with `title` and `links`",
            );
            return Vec::new();
        };
        let mut groups = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let index = i.to_string();
            if item.as_mapping().is_none() {
                self.error(
                    &["footer", &index],
                    "must be a group with `title` and `links`",
                );
                continue;
            }
            self.unknown_keys(&["footer", &index], item, &["title", "links"]);
            let title = match item.as_mapping_get("title") {
                Some(v) => self.text(&["footer", &index, "title"], v, 100),
                None => {
                    self.error(&["footer", &index, "title"], "is required");
                    String::new()
                }
            };
            let links = match item.as_mapping_get("links") {
                Some(v) => self.links(&["footer", &index, "links"], v),
                None => {
                    self.error(&["footer", &index, "links"], "is required");
                    Vec::new()
                }
            };
            groups.push(SettingsGroup { title, links });
        }
        groups
    }

    fn folders(&mut self, value: &YamlOwned) -> Folders {
        let mut folders = Folders::default();
        if value.as_mapping().is_none() {
            self.error(
                &["folders"],
                "must be a list of folder names, such as `tales: content/posts`",
            );
            return folders;
        }
        self.unknown_keys(&["folders"], value, &FOLDER_KEYS);
        for key in FOLDER_KEYS {
            let Some(v) = value.as_mapping_get(key) else {
                continue;
            };
            let text = self.text(&["folders", key], v, 1024);
            if !is_plain_relative(&text) {
                self.error(
                    &["folders", key],
                    "must be a folder inside the journal, such as content/posts: no `..`, and not starting with `/`",
                );
                continue;
            }
            let text = text.trim_end_matches('/').to_owned();
            match key {
                "tales" => folders.tales = text,
                "authors" => folders.authors = text,
                "series" => folders.series = text,
                "public" => folders.public = text,
                "theme" => {
                    folders.theme = text;
                    folders.theme_named = true;
                }
                _ => folders.out = text,
            }
        }
        folders
    }

    fn redirects(&mut self, value: &YamlOwned, address: Option<&str>) -> Vec<Redirect> {
        let Some(items) = value.as_vec() else {
            self.error(
                &["redirects"],
                "must be a list of redirects, each with `from` and `to`",
            );
            return Vec::new();
        };
        if items.len() > REDIRECTS_LIMIT {
            self.error(
                &["redirects"],
                &format!(
                    "has {} entries; at most {REDIRECTS_LIMIT} are allowed",
                    items.len()
                ),
            );
            return Vec::new();
        }
        let mut redirects = Vec::new();
        // Each `from`, without a final `/`, and the entry it was first seen in.
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for (i, item) in items.iter().enumerate() {
            let index = i.to_string();
            if item.as_mapping().is_none() {
                self.error(
                    &["redirects", &index],
                    "must be a redirect with `from` and `to`",
                );
                continue;
            }
            self.unknown_keys(&["redirects", &index], item, &["from", "to"]);
            let mut field = |name: &str| match item.as_mapping_get(name) {
                Some(v) => Some(self.text(&["redirects", &index, name], v, 2048)),
                None => {
                    self.error(&["redirects", &index, name], "is required");
                    None
                }
            };
            let (Some(from), Some(to)) = (field("from"), field("to")) else {
                continue;
            };
            let from_problem = if from == "/" {
                Some("must not be / (the home page is the site's own)".to_owned())
            } else if let Some(c) = hidden_char(&from) {
                Some(hidden_problem(c))
            } else {
                site_address_problem(&from, false).map(str::to_owned)
            };
            if let Some(problem) = from_problem {
                self.error(
                    &["redirects", &index, "from"],
                    &format!("{problem} (an old address inside the site, such as /posts/welcome)"),
                );
            } else {
                // Without regard to case: a host that ignores it writes both into one folder.
                let key = from.strip_suffix('/').unwrap_or(&from).to_lowercase();
                if let Some(first) = seen.get(&key) {
                    self.error(
                        &["redirects", &index, "from"],
                        &format!("{from} is already redirected by redirects.{first}"),
                    );
                } else {
                    seen.insert(key, i);
                }
                if let Some(ext) = extension(&from)
                    .filter(|e| !matches!(e.to_ascii_lowercase().as_str(), "html" | "htm"))
                {
                    self.warn(
                        &["redirects", &index, "from"],
                        &format!("{from} ends in .{ext}, so most hosts serve its page as that kind of file, and a browser shows it without following it; only an address ending in .html, or in no extension, works as a redirect"),
                    );
                }
            }
            if let Some(problem) = target_problem(&to) {
                self.error(&["redirects", &index, "to"], &problem);
            } else if sends_to_itself(&from, &to, address) {
                self.error(
                    &["redirects", &index, "to"],
                    &format!("{to} is this redirect's own address, so its page would send the reader back to itself for ever"),
                );
            }
            redirects.push(Redirect { from, to });
        }
        redirects
    }

    /// `theme:`: each option's name, with a word or true/false. Whether the theme has the
    /// option, and allows the value, is checked when the theme is loaded.
    fn theme(&mut self, value: &YamlOwned) -> BTreeMap<String, OptionValue> {
        let mut chosen = BTreeMap::new();
        if matches!(value, YamlOwned::Value(saphyr::ScalarOwned::Null)) {
            return chosen;
        }
        let Some(map) = value.as_mapping() else {
            self.error(
                &["theme"],
                "must be a list of the theme's options and their values, such as style: news",
            );
            return chosen;
        };
        for (k, v) in map {
            let Some(name) = k.as_str() else {
                self.error(&["theme"], "has an option whose name is not text");
                continue;
            };
            let value = match v {
                YamlOwned::Value(saphyr::ScalarOwned::Boolean(on)) => OptionValue::Switch(*on),
                v => match v.as_str() {
                    Some(word) => OptionValue::Word(word.to_owned()),
                    None => {
                        self.error(
                            &["theme", name],
                            "must be a word (for a choice) or true or false (for a switch)",
                        );
                        continue;
                    }
                },
            };
            chosen.insert(name.to_owned(), value);
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(yaml: &str) -> SettingsRead {
        parse_settings(yaml)
    }

    fn errors(yaml: &str) -> Vec<String> {
        read(yaml).errors.iter().map(Issue::describe).collect()
    }

    #[test]
    fn a_full_settings_file_reads() {
        let r = read(
            "title: My Journal\naddress: https://journal.example/\ndescription: Notes.\nlanguage: th\nbuild: \"20261217.1\"\nshare_image: /share.png\nshare_image_alt: A picture.\nmenu:\n  - {label: Tales, to: /tales/}\nfooter:\n  - title: Read\n    links:\n      - {label: GitHub, to: \"https://github.com/x\"}\nlicence: CC BY 4.0\nfolders:\n  tales: content/posts\n  out: build/\ntheme:\n  style: news\n  robot: false\n",
        );
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
        let s = r.settings.unwrap_or_else(|| unreachable!());
        assert_eq!(s.title, "My Journal");
        assert_eq!(s.address.as_deref(), Some("https://journal.example"));
        assert_eq!(s.language, "th");
        assert_eq!(s.build.as_deref(), Some("20261217.1"));
        assert_eq!(
            s.menu,
            [SettingsLink {
                label: "Tales".into(),
                to: "/tales/".into()
            }]
        );
        assert_eq!(s.footer[0].links[0].to, "https://github.com/x");
        assert_eq!(s.folders.tales, "content/posts");
        assert_eq!(s.folders.out, "build");
        assert_eq!(s.folders.authors, "authors");
        assert_eq!(s.calendar, Calendar::Buddhist);
        assert_eq!(s.theme["style"], OptionValue::Word("news".into()));
        assert_eq!(s.theme["robot"], OptionValue::Switch(false));
    }

    #[test]
    fn the_theme_section_holds_words_and_switches() {
        let r = read("title: t\n");
        assert!(
            r.settings
                .unwrap_or_else(|| unreachable!())
                .theme
                .is_empty()
        );
        let r = read("title: t\ntheme:\n");
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
        assert_eq!(
            errors("title: t\ntheme: news\n"),
            ["theme: must be a list of the theme's options and their values, such as style: news"]
        );
        assert_eq!(
            errors("title: t\ntheme: {columns: 3, style: [a]}\n"),
            [
                "theme.columns: must be a word (for a choice) or true or false (for a switch)",
                "theme.style: must be a word (for a choice) or true or false (for a switch)",
            ]
        );
        // Whether the theme has the option is not the settings' business: no warning here.
        let r = read("title: t\ntheme: {anything: x}\n");
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
    }

    #[test]
    fn extra_is_an_error_that_says_where_its_values_go() {
        assert_eq!(
            errors("title: t\nextra: {shop: \"#shop\"}\n"),
            [format!("extra: {EXTRA_GONE}")]
        );
        assert!(EXTRA_GONE.contains("spotlight, greeting, about or elsewhere"));
        assert!(EXTRA_GONE.contains("theme:"));
    }

    #[test]
    fn only_the_title_is_required_and_language_defaults_to_en() {
        let r = read("title: T\n");
        let s = r.settings.unwrap_or_else(|| unreachable!());
        assert_eq!(s.language, "en");
        assert_eq!(s.folders, Folders::default());
        assert_eq!(errors("description: x\n"), ["title: is required"]);
        assert_eq!(errors(""), ["title: is required"]);
    }

    #[test]
    fn each_key_s_rule() {
        let long = "x".repeat(101);
        assert_eq!(
            errors(&format!("title: {long}\n")),
            ["title: must be at most 100 characters long (an emoji counts as two)"]
        );
        assert_eq!(
            errors(&format!("title: t\ndescription: {}\n", "x".repeat(301))).len(),
            1
        );
        assert_eq!(
            errors(&format!("title: t\nshare_image_alt: {}\n", "x".repeat(201))).len(),
            1
        );
        for bad in [
            "journal.example",
            "ftp://journal.example",
            "https://journal.example/blog",
            "https://journal.example/?a=1",
            "https://u:p@journal.example",
        ] {
            assert_eq!(
                errors(&format!("title: t\naddress: {bad}\n")).len(),
                1,
                "{bad}"
            );
        }
        assert_eq!(errors("title: t\nlanguage: en us\n").len(), 1);
        assert!(errors("title: t\nbuild: 20261217.1\n")[0].starts_with("build: must be text"));
        assert_eq!(
            errors("title: t\nmenu: [{label: X}]\n"),
            ["menu.0.to: is required"]
        );
        assert_eq!(
            errors("title: t\nmenu: [{label: X, to: \"javascript:alert(1)\"}]\n").len(),
            1
        );
        assert_eq!(
            errors("title: t\nfooter: [{title: R}]\n"),
            ["footer.0.links: is required"]
        );
        assert_eq!(errors("title: [t\n").len(), 1);
        assert_eq!(errors("- a\n- b\n").len(), 1);
    }

    #[test]
    fn an_unknown_key_is_a_warning_that_names_it() {
        let r = read(
            "title: t\nadress: https://x.example\nmenu: [{label: X, to: /x/, colour: red}]\nfolders: {tale: posts}\n",
        );
        let warnings: Vec<String> = r.warnings.iter().map(Issue::describe).collect();
        assert_eq!(
            warnings,
            [
                "adress: is not a setting Agent-Tale knows; it is ignored",
                "menu.0.colour: is not a setting Agent-Tale knows; it is ignored",
                "folders.tale: is not a setting Agent-Tale knows; it is ignored",
            ]
        );
        assert!(r.settings.is_some());
    }

    #[test]
    fn a_folder_must_stay_inside_the_journal() {
        for bad in [
            "..",
            "../elsewhere",
            "a/../../b",
            "/etc",
            "C:/Users",
            "a\\..\\b",
            ".",
            "./x",
            "",
            "a//b",
        ] {
            assert_eq!(
                errors(&format!("title: t\nfolders: {{tales: {bad:?}}}\n")).len(),
                1,
                "{bad:?}"
            );
        }
        assert!(errors("title: t\nfolders: {tales: content/posts, out: _site}\n").is_empty());
    }

    /// `text` as a double-quoted YAML scalar.
    fn yaml_quoted(text: &str) -> String {
        let mut out = String::from("\"");
        for c in text.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    fn redirect_errors(from: &str, to: &str) -> Vec<String> {
        errors(&format!(
            "title: t\nredirects:\n  - {{from: {}, to: {}}}\n",
            yaml_quoted(from),
            yaml_quoted(to)
        ))
    }

    #[test]
    fn redirects_read_in_order() {
        let r = read(
            "title: t\nredirects:\n  - from: /posts/welcome\n    to: /tales/welcome/\n  - from: /about\n    to: /authors/#ann\n  - from: /old/feed.xml\n    to: https://elsewhere.example/feed.xml\n",
        );
        // The `.xml` warning is tested below.
        assert!(r.errors.is_empty() && r.warnings.len() == 1, "{r:?}");
        let s = r.settings.unwrap_or_else(|| unreachable!());
        assert_eq!(
            s.redirects,
            [
                Redirect {
                    from: "/posts/welcome".into(),
                    to: "/tales/welcome/".into()
                },
                Redirect {
                    from: "/about".into(),
                    to: "/authors/#ann".into()
                },
                Redirect {
                    from: "/old/feed.xml".into(),
                    to: "https://elsewhere.example/feed.xml".into()
                },
            ]
        );
        assert!(
            read("title: t\n")
                .settings
                .is_some_and(|s| s.redirects.is_empty())
        );
    }

    #[test]
    fn a_redirect_s_from_is_an_address_inside_the_site() {
        let to = "/tales/x/";
        let says = |from: &str| {
            let e = redirect_errors(from, to);
            assert_eq!(e.len(), 1, "{from:?}: {e:?}");
            let message = e[0].clone();
            assert!(message.starts_with("redirects.0.from: "), "{message}");
            assert!(
                message.ends_with("(an old address inside the site, such as /posts/welcome)"),
                "{message}"
            );
            message
        };
        assert!(says("posts/x").contains("must start with /"));
        assert!(says("https://old.example/posts/x").contains("must start with /"));
        assert!(says("javascript:alert(1)").contains("must start with /"));
        assert!(says("//evil.example/x").contains("must not start with //"));
        assert!(says("/").contains("must not be /"));
        assert!(says("/posts/x#top").contains("must not have a fragment"));
        assert!(says("/posts/x?id=1").contains("must not have a query"));
        assert!(says("/posts/../x").contains("starts with a dot"));
        assert!(says("/posts/./x").contains("starts with a dot"));
        assert!(says("/..").contains("starts with a dot"));
        assert!(says("/.agent-tale-site").contains("starts with a dot"));
        assert!(says("/posts//x").contains("empty part"));
        for bad in [
            "/posts\\x",
            "/posts/a b",
            "/posts/a\tb",
            "/posts/a\u{7}b",
            "/posts/a\nb",
            "/posts/caf%C3%A9",
            "/posts/\"x",
            "/posts/<x>",
            "/posts/'x",
            "/posts/`x",
        ] {
            assert!(says(bad).contains("must not hold white space"), "{bad:?}");
        }
        // A final `/`, an extension and letters beyond ASCII are fine.
        for fine in ["/posts/x/", "/old/feed.xml", "/posts/café", "/a"] {
            assert!(redirect_errors(fine, to).is_empty(), "{fine:?}");
        }
    }

    #[test]
    fn a_redirect_goes_inside_the_site_or_to_a_full_https_address() {
        let says = |to: &str| {
            let e = redirect_errors("/old", to);
            assert_eq!(e.len(), 1, "{to:?}: {e:?}");
            assert!(e[0].starts_with("redirects.0.to: "), "{}", e[0]);
            e[0].clone()
        };
        let shape = "must be an address inside the site (such as /tales/welcome/) or a full https:// address (such as https://example.com/)";
        assert_eq!(
            says("http://elsewhere.example/"),
            "redirects.0.to: must use https://, not http://: a reader sent to http:// leaves this site for a page anyone on the way can read or change"
        );
        assert!(says("HTTP://elsewhere.example/").contains("not http://"));
        for bad in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ftp://elsewhere.example/",
            "mailto:a@example.com",
            "tales/x/",
            "",
            " /tales/x/",
        ] {
            assert_eq!(says(bad), format!("redirects.0.to: {shape}"), "{bad:?}");
        }
        for bad in [
            "https://",
            "https://user:pw@elsewhere.example/",
            "https://elsewhere.example/a b",
            "https://elsewhere.example/\"><script>alert(1)</script>",
            "https://elsewhere.example/\nx",
        ] {
            assert!(
                says(bad).starts_with(&format!("redirects.0.to: {shape}; this one")),
                "{bad:?}"
            );
        }
        assert!(says("//evil.example/").contains("must not start with //"));
        assert!(
            says("/tales/x/\"><script>alert(1)</script>").contains("must not hold white space")
        );
        assert!(says("/tales/x/?a=1").contains("must not have a query"));
        assert!(says("/tales/x/#a#b").contains("at most one #"));
        assert!(says("/tales/../../etc/").contains("starts with a dot"));
        assert!(says("/tales/x/#a\"b").contains("must not hold white space"));
        for fine in [
            "/",
            "/tales/x/",
            "/tales/x/#a-heading",
            "/rss.xml",
            "https://elsewhere.example",
            "https://elsewhere.example/a?b=1#c",
            "HTTPS://elsewhere.example/",
        ] {
            assert!(redirect_errors("/old", fine).is_empty(), "{fine:?}");
        }
    }

    #[test]
    fn a_redirect_s_page_is_a_folder_s_index_unless_its_address_has_an_extension() {
        let file = |from: &str| {
            Redirect {
                from: from.into(),
                to: "/".into(),
            }
            .file()
        };
        assert_eq!(file("/posts/welcome"), "posts/welcome/index.html");
        assert_eq!(file("/posts/welcome/"), "posts/welcome/index.html");
        assert_eq!(file("/old/feed.xml"), "old/feed.xml");
        assert_eq!(file("/old.html"), "old.html");
        assert_eq!(file("/posts/v1.2"), "posts/v1.2/index.html");
        assert_eq!(file("/posts/a.b.toolong"), "posts/a.b.toolong/index.html");
        assert_eq!(file("/about"), "about/index.html");
        let r = read(
            "title: t\nredirects:\n  - {from: /old/feed.xml, to: /rss.xml}\n  - {from: /old.HTML, to: /}\n  - {from: /old.htm, to: /}\n",
        );
        assert!(r.errors.is_empty());
        assert_eq!(
            r.warnings.iter().map(Issue::describe).collect::<Vec<_>>(),
            [
                "redirects.0.from: /old/feed.xml ends in .xml, so most hosts serve its page as that kind of file, and a browser shows it without following it; only an address ending in .html, or in no extension, works as a redirect"
            ]
        );
    }

    #[test]
    fn a_character_that_does_not_show_is_refused_in_from_and_to() {
        for c in [
            '\u{00AD}', '\u{200B}', '\u{200D}', '\u{200F}', '\u{2028}', '\u{202A}', '\u{202E}',
            '\u{2060}', '\u{2066}', '\u{2069}', '\u{FEFF}',
        ] {
            let message = format!(
                "must not hold U+{:04X}, a character that does not show: write the address's characters as they are",
                u32::from(c)
            );
            let hidden = format!("/ol{c}d");
            assert_eq!(
                redirect_errors(&hidden, "/tales/x/"),
                [format!(
                    "redirects.0.from: {message} (an old address inside the site, such as /posts/welcome)"
                )],
                "{c:?}"
            );
            assert_eq!(
                redirect_errors("/old", &format!("/tales/x{c}/")),
                [format!("redirects.0.to: {message}")],
                "{c:?}"
            );
            assert_eq!(
                redirect_errors("/old", &format!("https://elsewhere.example/x{c}")),
                [format!("redirects.0.to: {message}")],
                "{c:?}"
            );
        }
        // Their neighbours that show are fine.
        assert!(redirect_errors("/old\u{00AC}", "/tales/\u{2030}/").is_empty());
    }

    #[test]
    fn a_redirect_to_itself_is_an_error() {
        let message = |to: &str| {
            format!(
                "redirects.0.to: {to} is this redirect's own address, so its page would send the reader back to itself for ever"
            )
        };
        for (from, to) in [
            ("/old", "/old"),
            ("/old", "/old/"),
            ("/old/", "/old"),
            ("/old", "/old#top"),
            ("/Old", "/old/"),
            ("/old.html", "/OLD.html"),
        ] {
            assert_eq!(redirect_errors(from, to), [message(to)], "{from} {to}");
        }
        // The site's own address in front is the same page.
        let with_address = |to: &str| {
            errors(&format!(
                "title: t\naddress: https://journal.example\nredirects:\n  - {{from: /old, to: \"{to}\"}}\n"
            ))
        };
        for to in [
            "https://journal.example/old",
            "https://JOURNAL.example/old/#x",
        ] {
            assert_eq!(with_address(to), [message(to)], "{to}");
        }
        // Not itself: another page, another site, a longer name.
        for to in [
            "https://journal.example/older",
            "https://journal.example.evil/old",
            "https://elsewhere.example/old",
            "/old/x",
            "/",
        ] {
            assert!(with_address(to).is_empty(), "{to}");
        }
        assert!(redirect_errors("/a", "/b").is_empty());
    }

    #[test]
    fn two_redirects_from_one_address_and_more_than_a_thousand_are_errors() {
        assert_eq!(
            errors(
                "title: t\nredirects:\n  - {from: /a, to: /x/}\n  - {from: /b, to: /x/}\n  - {from: /a/, to: /y/}\n"
            ),
            ["redirects.2.from: /a/ is already redirected by redirects.0"]
        );
        assert_eq!(
            errors(
                "title: t\nredirects:\n  - {from: /Tales/Welcome, to: /x/}\n  - {from: /tales/welcome/, to: /y/}\n"
            ),
            ["redirects.1.from: /tales/welcome/ is already redirected by redirects.0"]
        );
        let many: String = (0..=REDIRECTS_LIMIT)
            .map(|i| format!("  - {{from: /p{i}, to: /}}\n"))
            .collect();
        assert_eq!(
            errors(&format!("title: t\nredirects:\n{many}")),
            ["redirects: has 1001 entries; at most 1000 are allowed"]
        );
        let enough: String = (0..REDIRECTS_LIMIT)
            .map(|i| format!("  - {{from: /p{i}, to: /}}\n"))
            .collect();
        assert!(errors(&format!("title: t\nredirects:\n{enough}")).is_empty());
        assert_eq!(
            errors("title: t\nredirects: /a\n"),
            ["redirects: must be a list of redirects, each with `from` and `to`"]
        );
        assert_eq!(
            errors("title: t\nredirects: [{from: /a}]\n"),
            ["redirects.0.to: is required"]
        );
        assert_eq!(
            errors("title: t\nredirects: [/a]\n"),
            ["redirects.0: must be a redirect with `from` and `to`"]
        );
        let r = read("title: t\nredirects: [{from: /a, to: /, code: 301}]\n");
        assert_eq!(
            r.warnings.iter().map(Issue::describe).collect::<Vec<_>>(),
            ["redirects.0.code: is not a setting Agent-Tale knows; it is ignored"]
        );
    }

    #[test]
    fn the_share_picture_is_a_site_address_not_a_file_path() {
        for bad in [
            "share.png",
            "../share.png",
            "/../share.png",
            "//cdn.example/x.png",
            "C:\\share.png",
            "https://other.example/x.png",
            "/a/../../x.png",
            "/pictures/",
        ] {
            assert_eq!(
                errors(&format!("title: t\nshare_image: {bad:?}\n")).len(),
                1,
                "{bad:?}"
            );
        }
        assert!(errors("title: t\nshare_image: /brand/share.png\n").is_empty());
    }
}
