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
    /// A theme's own values, by name.
    pub extra: BTreeMap<String, String>,
}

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

const KEYS: [&str; 12] = [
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
];
const FOLDER_KEYS: [&str; 6] = ["tales", "authors", "series", "public", "theme", "out"];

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
    let extra = get("extra").map_or_else(BTreeMap::new, |v| r.extra(v));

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
        extra,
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
                "theme" => folders.theme = text,
                _ => folders.out = text,
            }
        }
        folders
    }

    fn extra(&mut self, value: &YamlOwned) -> BTreeMap<String, String> {
        let mut extra = BTreeMap::new();
        let Some(map) = value.as_mapping() else {
            self.error(&["extra"], "must be a list of names and text values");
            return extra;
        };
        for (k, v) in map {
            let Some(key) = k.as_str() else {
                self.error(&["extra"], "has a name that is not text");
                continue;
            };
            let text = self.text(&["extra", key], v, 2048);
            extra.insert(key.to_owned(), text);
        }
        extra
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
            "title: My Journal\naddress: https://journal.example/\ndescription: Notes.\nlanguage: th\nbuild: \"20261217.1\"\nshare_image: /share.png\nshare_image_alt: A picture.\nmenu:\n  - {label: Tales, to: /tales/}\nfooter:\n  - title: Read\n    links:\n      - {label: GitHub, to: \"https://github.com/x\"}\nlicence: CC BY 4.0\nfolders:\n  tales: content/posts\n  out: build/\nextra:\n  shop: \"#shop\"\n",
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
        assert_eq!(s.extra["shop"], "#shop");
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
        assert_eq!(errors("title: t\nextra: {a: [1]}\n").len(), 1);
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
