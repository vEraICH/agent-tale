//! A theme's description: `theme.yaml`, at the top of a theme's folder (`docs/theme.md`, D40,
//! D41). It says who the theme is, which contract it was written for, the script files it
//! ships, which parts of the journal's vocabulary it shows, and its own options.
//!
//! ```yaml
//! name: my-theme
//! version: 1.0.0
//! contract: 1
//! description: A theme of my own
//! scripts: [graph.js, menu.js]
//! supports:
//!   spotlight: true
//!   dark: true
//!   languages: [en]
//! options:
//!   style:
//!     choices: [modern, news, diary]
//!     default: modern
//!   robot:
//!     switch: true
//! ```
//!
//! Problems are reported as the settings file's are: the key's path and a plain message. A key
//! this file does not know is a warning that names it. An option is one of two kinds, a choice or
//! a switch; anything else is an error. The journal's choices for the options are in its own
//! settings (`theme:`), and [`ThemeDescription::choose`] checks them.

use std::collections::BTreeMap;

use saphyr::{LoadableYamlNode, ScalarOwned, YamlOwned};

use crate::frontmatter::{Issue, PathSegment};
use crate::js::utf16_len;

/// The description's file name, at the top of a theme's folder.
pub const THEME_FILE: &str = "theme.yaml";

/// The version of the contract between engine and theme that this engine knows
/// (`docs/theme.md`).
pub const CONTRACT: i64 = 1;

/// A theme's description, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeDescription {
    /// A word: lowercase letters, digits and `-`, such as `my-theme`.
    pub name: String,
    /// Three numbers, such as `1.0.0`.
    pub version: String,
    /// The contract it was written for: always [`CONTRACT`] once checked.
    pub contract: i64,
    pub description: Option<String>,
    /// Every script the theme ships, by its path under `assets/` (`graph.js`), sorted.
    pub scripts: Vec<String>,
    pub supports: Supports,
    /// Its own options, by name.
    pub options: BTreeMap<String, ThemeOption>,
}

/// Which parts of the journal's vocabulary a theme shows (layer 2). Read and given to the
/// templates; nothing else acts on it yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Supports {
    /// It shows the journal's spotlight.
    pub spotlight: bool,
    /// It shows the journal's greeting.
    pub greeting: bool,
    /// It shows what the journal says it is (`about`).
    pub about: bool,
    /// It shows the journal's other places (`elsewhere`).
    pub elsewhere: bool,
    /// It has a dark mode.
    pub dark: bool,
    /// The languages it has its own words in, as language tags (`en`, `th`).
    pub languages: Vec<String>,
}

/// One of a theme's options (layer 3): look only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeOption {
    /// One word from a list, with a default from the list.
    Choice {
        choices: Vec<String>,
        default: String,
        /// The asset folders that go with a word (D44): `modern` → `[style-modern/]`, each a
        /// folder under `assets/`, written with its closing `/`. A word may name more than one
        /// folder, and a folder may go with more than one word: the engine publishes a folder
        /// when the journal's choice names it. Empty for an option that names none.
        assets: BTreeMap<String, Vec<String>>,
    },
    /// On or off, with a default.
    Switch { default: bool },
}

impl ThemeOption {
    /// The value an option has when the journal says nothing.
    pub fn default_value(&self) -> OptionValue {
        match self {
            Self::Choice { default, .. } => OptionValue::Word(default.clone()),
            Self::Switch { default } => OptionValue::Switch(*default),
        }
    }
}

/// An option's value: a word, for a choice; on or off, for a switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionValue {
    Word(String),
    Switch(bool),
}

/// What reading a description found: the description (when there are no errors), the errors,
/// and the warnings (keys it does not know).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeFileRead {
    pub description: Option<ThemeDescription>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

/// The journal's choices, checked against a theme's options: a value for every option the theme
/// declares, the errors (a value outside an option's list) and the warnings (an option the theme
/// does not have, which is ignored). Each issue's path starts with `theme`, as in the settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Chosen {
    pub values: BTreeMap<String, OptionValue>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl ThemeDescription {
    /// The journal's choices (`theme:` in its settings) against this theme's options. An option
    /// left out gets its default; one the theme does not have is a warning and is ignored, so a
    /// journal can change its theme without first cleaning its settings.
    pub fn choose(&self, given: &BTreeMap<String, OptionValue>) -> Chosen {
        let mut chosen = Chosen {
            values: BTreeMap::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        };
        let issue = |name: &str, message: String| Issue {
            path: vec![
                PathSegment::Key("theme".to_owned()),
                PathSegment::Key(name.to_owned()),
            ],
            message,
        };
        for name in given.keys() {
            if !self.options.contains_key(name) {
                chosen.warnings.push(issue(
                    name,
                    format!(
                        "the theme {} has no option of this name; it is ignored",
                        self.name
                    ),
                ));
            }
        }
        for (name, option) in &self.options {
            let value = match (option, given.get(name)) {
                (_, None) => option.default_value(),
                (ThemeOption::Choice { choices, .. }, Some(OptionValue::Word(word)))
                    if choices.contains(word) =>
                {
                    OptionValue::Word(word.clone())
                }
                (ThemeOption::Choice { choices, .. }, Some(other)) => {
                    let said = match other {
                        OptionValue::Word(w) => format!("{w:?}"),
                        OptionValue::Switch(b) => b.to_string(),
                    };
                    chosen.errors.push(issue(
                        name,
                        format!("must be {}, not {said}", one_of(choices)),
                    ));
                    option.default_value()
                }
                (ThemeOption::Switch { .. }, Some(OptionValue::Switch(on))) => {
                    OptionValue::Switch(*on)
                }
                (ThemeOption::Switch { .. }, Some(OptionValue::Word(word))) => {
                    chosen.errors.push(issue(
                        name,
                        format!("is a switch: true or false, not {word:?}"),
                    ));
                    option.default_value()
                }
            };
            chosen.values.insert(name.clone(), value);
        }
        chosen
    }
}

/// `one of modern, news or diary`: the allowed words, for a message.
fn one_of(words: &[String]) -> String {
    match words {
        [] => "nothing".to_owned(),
        [one] => format!("one of: {one}"),
        [rest @ .., last] => format!("one of {} or {last}", rest.join(", ")),
    }
}

const KEYS: [&str; 7] = [
    "name",
    "version",
    "contract",
    "description",
    "scripts",
    "supports",
    "options",
];
const SUPPORTS_KEYS: [&str; 6] = [
    "spotlight",
    "greeting",
    "about",
    "elsewhere",
    "dark",
    "languages",
];

/// Read and check `theme.yaml`'s text.
pub fn parse_theme_file(raw: &str) -> ThemeFileRead {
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
    let data = if matches!(data, YamlOwned::Value(ScalarOwned::Null)) {
        YamlOwned::Mapping(saphyr::MappingOwned::new())
    } else {
        data
    };
    let Some(map) = data.as_mapping() else {
        r.error(
            &[],
            "must be a list of keys and values, starting with `name:`",
        );
        return r.finish(None);
    };
    for key in map.keys() {
        match key.as_str() {
            Some(k) if KEYS.contains(&k) => {}
            Some(k) => r.warn(
                &[k],
                "is not a key a theme's description has; it is ignored",
            ),
            None => r.warn(&[], "has a key that is not text; it is ignored"),
        }
    }
    let get = |key: &str| data.as_mapping_get(key);

    let name = match get("name") {
        None => {
            r.error(&["name"], "is required: the theme's name, such as my-theme");
            String::new()
        }
        Some(v) => {
            let text = r.text(&["name"], v, 64);
            if !text.is_empty() && !is_word(&text) {
                r.error(
                    &["name"],
                    "must be one word of lowercase letters, digits and -, starting with a letter, such as my-theme",
                );
            }
            text
        }
    };
    let version = match get("version") {
        None => {
            r.error(&["version"], "is required: three numbers, such as 1.0.0");
            String::new()
        }
        Some(v) => {
            let text = match v.as_str() {
                Some(s) => s.to_owned(),
                None => String::new(),
            };
            let fine = text.split('.').count() == 3
                && text.split('.').all(|p| {
                    !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit())
                });
            if !fine {
                r.error(&["version"], "must be three numbers, such as 1.0.0");
            }
            text
        }
    };
    let contract = match get("contract") {
        None => {
            r.error(
                &["contract"],
                &format!(
                    "is required: the version of the contract the theme was written for; this engine knows contract {CONTRACT}"
                ),
            );
            0
        }
        Some(YamlOwned::Value(ScalarOwned::Integer(n))) if *n == CONTRACT => *n,
        Some(other) => {
            let said = match other {
                YamlOwned::Value(ScalarOwned::Integer(n)) => n.to_string(),
                YamlOwned::Value(ScalarOwned::FloatingPoint(f)) => f.into_inner().to_string(),
                YamlOwned::Value(ScalarOwned::String(s)) => format!("{s:?}"),
                _ => "not a number".to_owned(),
            };
            r.error(
                &["contract"],
                &format!(
                    "is {said}, and this engine knows contract {CONTRACT} only; the theme needs an engine that knows its contract, or a version written for contract {CONTRACT}"
                ),
            );
            0
        }
    };
    let description = get("description").map(|v| r.text(&["description"], v, 300));
    let scripts = get("scripts").map_or_else(Vec::new, |v| r.scripts(v));
    let supports = get("supports").map_or_else(Supports::default, |v| r.supports(v));
    let options = get("options").map_or_else(BTreeMap::new, |v| r.options(v));
    check_asset_folders(&options, &mut r);

    r.finish(Some(ThemeDescription {
        name,
        version,
        contract,
        description,
        scripts,
        supports,
        options,
    }))
}

/// Lowercase letters, digits and `-`, starting with a letter: a theme's name, or a choice.
fn is_word(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Lowercase letters, digits and `_`, starting with a letter: an option's name, so a template
/// can read it as `theme.options.<name>`.
fn is_option_name(text: &str) -> bool {
    text.len() <= 40
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A language tag's shape, as the settings check it: `en`, `th`, `pt-BR`.
fn is_language_tag(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 35
        && text
            .split('-')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A script's path under `assets/`: plain parts joined by `/`, ending in `.js` or `.mjs`,
/// whatever its letters (`EVIL.JS`).
fn is_script_path(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    (lower.ends_with(".js") || lower.ends_with(".mjs"))
        && !text.contains('\\')
        && text
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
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

    fn finish(self, description: Option<ThemeDescription>) -> ThemeFileRead {
        let description = if self.errors.is_empty() {
            description
        } else {
            None
        };
        ThemeFileRead {
            description,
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
                self.error(keys, "must be text");
                String::new()
            }
        }
    }

    fn switch(&mut self, keys: &[&str], value: &YamlOwned) -> bool {
        value.as_bool().unwrap_or_else(|| {
            self.error(keys, "must be true or false");
            false
        })
    }

    fn scripts(&mut self, value: &YamlOwned) -> Vec<String> {
        let Some(items) = value.as_vec() else {
            self.error(
                &["scripts"],
                "must be a list of the theme's script files, by their path under assets/, such as [menu.js]",
            );
            return Vec::new();
        };
        let mut scripts: Vec<String> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let index = i.to_string();
            let at = ["scripts", index.as_str()];
            let Some(text) = item.as_str() else {
                self.error(
                    &at,
                    "must be a script's path under assets/, such as menu.js",
                );
                continue;
            };
            if !is_script_path(text) {
                self.error(
                    &at,
                    &format!(
                        "{text:?} is not a script's path under assets/: a path such as menu.js or js/menu.js, ending in .js or .mjs"
                    ),
                );
            } else if scripts.iter().any(|s| s == text) {
                self.error(&at, &format!("{text} is listed twice"));
            } else {
                scripts.push(text.to_owned());
            }
        }
        scripts.sort();
        scripts
    }

    fn supports(&mut self, value: &YamlOwned) -> Supports {
        let mut supports = Supports::default();
        let Some(map) = value.as_mapping() else {
            self.error(
                &["supports"],
                "must be a list of what the theme shows: spotlight, greeting, about, elsewhere, dark and languages",
            );
            return supports;
        };
        for key in map.keys() {
            match key.as_str() {
                Some(k) if SUPPORTS_KEYS.contains(&k) => {}
                Some(k) => self.warn(
                    &["supports", k],
                    "is not a part of the journal's vocabulary this engine knows; it is ignored",
                ),
                None => self.warn(&["supports"], "has a key that is not text; it is ignored"),
            }
        }
        for (key, field) in [
            ("spotlight", &mut supports.spotlight),
            ("greeting", &mut supports.greeting),
            ("about", &mut supports.about),
            ("elsewhere", &mut supports.elsewhere),
        ] {
            if let Some(v) = value.as_mapping_get(key) {
                *field = self.switch(&["supports", key], v);
            }
        }
        if let Some(v) = value.as_mapping_get("dark") {
            supports.dark = self.switch(&["supports", "dark"], v);
        }
        if let Some(v) = value.as_mapping_get("languages") {
            match v.as_vec() {
                None => self.error(
                    &["supports", "languages"],
                    "must be a list of language tags, such as [en, th]",
                ),
                Some(items) => {
                    for (i, item) in items.iter().enumerate() {
                        let index = i.to_string();
                        match item.as_str() {
                            Some(tag) if is_language_tag(tag) => {
                                if !supports.languages.iter().any(|l| l == tag) {
                                    supports.languages.push(tag.to_owned());
                                }
                            }
                            _ => self.error(
                                &["supports", "languages", &index],
                                "must be a language tag, such as en or th",
                            ),
                        }
                    }
                }
            }
        }
        supports
    }

    fn options(&mut self, value: &YamlOwned) -> BTreeMap<String, ThemeOption> {
        let mut options = BTreeMap::new();
        let Some(map) = value.as_mapping() else {
            self.error(
                &["options"],
                "must be a list of the theme's options, each a choice (choices and default) or a switch",
            );
            return options;
        };
        for (k, v) in map {
            let Some(name) = k.as_str() else {
                self.error(&["options"], "has an option whose name is not text");
                continue;
            };
            if !is_option_name(name) {
                self.error(
                    &["options", name],
                    "an option's name is lowercase letters, digits and _, starting with a letter, so a template can read it as theme.options.<name>",
                );
                continue;
            }
            if let Some(option) = self.option(name, v) {
                options.insert(name.to_owned(), option);
            }
        }
        options
    }

    fn option(&mut self, name: &str, value: &YamlOwned) -> Option<ThemeOption> {
        let at = ["options", name];
        let kinds = "must be a choice (`choices` and `default`) or a switch (`switch: true` or `switch: false`)";
        let Some(map) = value.as_mapping() else {
            self.error(&at, kinds);
            return None;
        };
        let keys: Vec<&str> = map.keys().filter_map(YamlOwned::as_str).collect();
        if keys.len() != map.len() {
            self.error(&at, "has a key that is not text");
            return None;
        }
        let is_choice = keys.contains(&"choices") || keys.contains(&"default");
        let is_switch = keys.contains(&"switch");
        if is_choice && is_switch {
            self.error(&at, &format!("is both a choice and a switch; it {kinds}"));
            return None;
        }
        if !is_choice && !is_switch {
            self.error(&at, kinds);
            return None;
        }
        let allowed: &[&str] = if is_switch {
            &["switch"]
        } else {
            &["choices", "default", "assets"]
        };
        let mut fine = true;
        for key in &keys {
            if is_switch && *key == "assets" {
                self.error(
                    &["options", name, "assets"],
                    "goes with a choice only: a switch has no files of its own",
                );
                fine = false;
            } else if !allowed.contains(key) {
                self.error(
                    &["options", name, key],
                    "is not part of an option: a choice has `choices`, `default` and, if it likes, `assets`; a switch has `switch`",
                );
                fine = false;
            }
        }
        if is_switch {
            let on = value
                .as_mapping_get("switch")
                .map(|v| self.switch(&["options", name, "switch"], v));
            return fine.then_some(ThemeOption::Switch {
                default: on.unwrap_or(false),
            });
        }
        let mut choices: Vec<String> = Vec::new();
        match value.as_mapping_get("choices").map(YamlOwned::as_vec) {
            None => {
                self.error(&at, "is a choice, so it needs `choices`: a list of words");
                fine = false;
            }
            Some(None) => {
                self.error(
                    &["options", name, "choices"],
                    "must be a list of words, such as [modern, news]",
                );
                fine = false;
            }
            Some(Some(items)) => {
                for (i, item) in items.iter().enumerate() {
                    let index = i.to_string();
                    match item.as_str() {
                        Some(w) if is_word(w) && w.len() <= 40 => {
                            if choices.iter().any(|c| c == w) {
                                self.error(
                                    &["options", name, "choices", &index],
                                    &format!("{w} is listed twice"),
                                );
                                fine = false;
                            } else {
                                choices.push(w.to_owned());
                            }
                        }
                        _ => {
                            self.error(
                                &["options", name, "choices", &index],
                                "must be a word of lowercase letters, digits and -, starting with a letter",
                            );
                            fine = false;
                        }
                    }
                }
                if items.is_empty() {
                    self.error(&["options", name, "choices"], "must name at least one word");
                    fine = false;
                }
            }
        }
        let default = match value.as_mapping_get("default") {
            None => {
                self.error(
                    &at,
                    "is a choice, so it needs a `default`: one of its choices",
                );
                fine = false;
                String::new()
            }
            Some(v) => match v.as_str() {
                Some(w) if choices.iter().any(|c| c == w) => w.to_owned(),
                Some(w) => {
                    if !choices.is_empty() {
                        self.error(
                            &["options", name, "default"],
                            &format!("must be {}, not {w:?}", one_of(&choices)),
                        );
                    }
                    fine = false;
                    String::new()
                }
                None => {
                    self.error(&["options", name, "default"], "must be one of its choices");
                    fine = false;
                    String::new()
                }
            },
        };
        let assets = match value.as_mapping_get("assets") {
            None => BTreeMap::new(),
            Some(v) => self.assets(name, v, &choices, &mut fine),
        };
        fine.then_some(ThemeOption::Choice {
            choices,
            default,
            assets,
        })
    }

    /// `assets:` on a choice: each of its words, with a folder under `assets/`, or a list of them.
    fn assets(
        &mut self,
        name: &str,
        value: &YamlOwned,
        choices: &[String],
        fine: &mut bool,
    ) -> BTreeMap<String, Vec<String>> {
        let mut assets = BTreeMap::new();
        let Some(map) = value.as_mapping() else {
            self.error(
                &["options", name, "assets"],
                "must be a list of the option's words, each with a folder under assets/, such as `modern: style-modern/`",
            );
            *fine = false;
            return assets;
        };
        for (k, v) in map {
            let Some(word) = k.as_str() else {
                self.error(&["options", name, "assets"], "has a key that is not text");
                *fine = false;
                continue;
            };
            let at = ["options", name, "assets", word];
            if !choices.iter().any(|c| c == word) {
                self.error(
                    &at,
                    &format!(
                        "is not one of the option's choices; it must be {}",
                        one_of(choices)
                    ),
                );
                *fine = false;
                continue;
            }
            // One folder, or a list of them.
            let given: Vec<(Option<usize>, &YamlOwned)> = match v.as_sequence() {
                Some(list) if !list.is_empty() => {
                    list.iter().enumerate().map(|(i, f)| (Some(i), f)).collect()
                }
                Some(_) => {
                    self.error(
                        &at,
                        "must name at least one folder under assets/, such as style-modern/",
                    );
                    *fine = false;
                    continue;
                }
                None => vec![(None, v)],
            };
            let mut folders: Vec<String> = Vec::new();
            for (i, f) in given {
                let index = i.map(|i| i.to_string());
                let mut here: Vec<&str> = at.to_vec();
                if let Some(index) = &index {
                    here.push(index);
                }
                match f.as_str() {
                    Some(folder) if is_asset_folder(folder) => {
                        if folders.iter().any(|g| g == folder) {
                            self.error(&here, &format!("{folder} is named twice for this word"));
                            *fine = false;
                        } else {
                            folders.push(folder.to_owned());
                        }
                    }
                    Some(folder) => {
                        self.error(
                            &here,
                            &format!(
                                "{folder:?} is not a folder under assets/: a path such as style-modern/, with its closing /, no .. and no leading /"
                            ),
                        );
                        *fine = false;
                    }
                    None => {
                        self.error(
                            &here,
                            "must be a folder under assets/, such as style-modern/, or a list of them",
                        );
                        *fine = false;
                    }
                }
            }
            assets.insert(word.to_owned(), folders);
        }
        assets
    }
}

/// A folder under `assets/`, as `assets:` names one: plain parts joined by `/`, with a closing
/// `/`, in the letters a script file's name may have.
fn is_asset_folder(text: &str) -> bool {
    text.strip_suffix('/').is_some_and(|path| {
        !path.is_empty()
            && !path.contains('\\')
            && path
                .split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.'))
    })
}

/// Every folder the options name, checked across the whole file: none is inside another. One
/// folder may go with several words (D44, rust-09d).
fn check_asset_folders(options: &BTreeMap<String, ThemeOption>, r: &mut Reader) {
    let mut named: Vec<(&str, &str, &str)> = Vec::new();
    for (name, option) in options {
        if let ThemeOption::Choice { assets, .. } = option {
            for (word, folders) in assets {
                for folder in folders {
                    named.push((name, word, folder));
                }
            }
        }
    }
    for (i, (name, word, folder)) in named.iter().enumerate() {
        for (other_name, other_word, other) in &named[..i] {
            let at = ["options", name, "assets", word];
            if folder == other {
                continue;
            } else if folder.starts_with(other) || other.starts_with(folder) {
                r.error(
                    &at,
                    &format!(
                        "{folder} and {other} (options.{other_name}.assets.{other_word}) are one inside the other; a named folder may not hold another"
                    ),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "name: my-theme\nversion: 1.0.0\ncontract: 1\ndescription: A theme of my own\nscripts: [theme.js, graph.js]\nsupports:\n  spotlight: true\n  dark: true\n  languages: [en, th]\noptions:\n  style:\n    choices: [modern, news, diary]\n    default: modern\n  robot:\n    switch: true\n";

    fn read(yaml: &str) -> ThemeFileRead {
        parse_theme_file(yaml)
    }

    fn errors(yaml: &str) -> Vec<String> {
        read(yaml).errors.iter().map(Issue::describe).collect()
    }

    fn warnings(yaml: &str) -> Vec<String> {
        read(yaml).warnings.iter().map(Issue::describe).collect()
    }

    fn good() -> ThemeDescription {
        read(GOOD).description.unwrap_or_else(|| unreachable!())
    }

    const HEAD: &str = "name: t\nversion: 1.0.0\ncontract: 1\n";

    #[test]
    fn a_full_description_reads() {
        let r = read(GOOD);
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
        let d = good();
        assert_eq!(d.name, "my-theme");
        assert_eq!(d.version, "1.0.0");
        assert_eq!(d.contract, 1);
        assert_eq!(d.description.as_deref(), Some("A theme of my own"));
        assert_eq!(d.scripts, ["graph.js", "theme.js"]);
        assert_eq!(
            d.supports,
            Supports {
                spotlight: true,
                greeting: false,
                about: false,
                elsewhere: false,
                dark: true,
                languages: vec!["en".into(), "th".into()],
            }
        );
        assert_eq!(
            d.options["style"],
            ThemeOption::Choice {
                choices: vec!["modern".into(), "news".into(), "diary".into()],
                default: "modern".into(),
                assets: BTreeMap::new(),
            }
        );
        assert_eq!(d.options["robot"], ThemeOption::Switch { default: true });
    }

    #[test]
    fn name_version_and_contract_are_all_that_is_required() {
        let r = read(HEAD);
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
        let d = r.description.unwrap_or_else(|| unreachable!());
        assert!(d.scripts.is_empty() && d.options.is_empty() && d.description.is_none());
        assert_eq!(d.supports, Supports::default());
        assert_eq!(
            errors(""),
            [
                "name: is required: the theme's name, such as my-theme",
                "version: is required: three numbers, such as 1.0.0",
                "contract: is required: the version of the contract the theme was written for; this engine knows contract 1",
            ]
        );
    }

    #[test]
    fn each_field_s_rule() {
        let with = |line: &str| errors(&format!("{HEAD}{line}\n"));
        for bad in ["My Theme", "front_desk", "-x", "1x"] {
            assert_eq!(
                errors(&format!("name: \"{bad}\"\nversion: 1.0.0\ncontract: 1\n")).len(),
                1,
                "{bad}"
            );
        }
        assert_eq!(
            errors("name: [t]\nversion: 1.0.0\ncontract: 1\n"),
            ["name: must be text"]
        );
        for bad in ["1.0", "v1.0.0", "1.0.0-beta", "1..0", "[1]"] {
            assert_eq!(
                errors(&format!("name: t\nversion: {bad}\ncontract: 1\n")),
                ["version: must be three numbers, such as 1.0.0"],
                "{bad}"
            );
        }
        assert_eq!(
            with(&format!("description: {}", "x".repeat(301))),
            ["description: must be at most 300 characters long (an emoji counts as two)"]
        );
        assert_eq!(with("scripts: menu.js").len(), 1);
        assert_eq!(
            with("scripts: [menu.css]"),
            [
                "scripts.0: \"menu.css\" is not a script's path under assets/: a path such as menu.js or js/menu.js, ending in .js or .mjs"
            ]
        );
        for bad in ["../x.js", "/x.js", "a//x.js", ".x.js", "a\\\\x.js"] {
            assert_eq!(with(&format!("scripts: [\"{bad}\"]")).len(), 1, "{bad}");
        }
        assert_eq!(
            with("scripts: [a.js, a.js]"),
            ["scripts.1: a.js is listed twice"]
        );
        assert_eq!(with("supports: yes").len(), 1);
        assert_eq!(
            with("supports: {dark: yes}"),
            ["supports.dark: must be true or false"]
        );
        assert_eq!(
            with("supports: {languages: en}"),
            ["supports.languages: must be a list of language tags, such as [en, th]"]
        );
        assert_eq!(
            with("supports: {languages: [en, \"th TH\"]}"),
            ["supports.languages.1: must be a language tag, such as en or th"]
        );
        assert_eq!(with("options: [style]").len(), 1);
        assert_eq!(errors("- a\n").len(), 1);
        assert_eq!(errors("name: [t\n").len(), 1);
    }

    #[test]
    fn the_contract_must_be_the_one_this_engine_knows() {
        for (value, said) in [
            ("2", "2"),
            ("0", "0"),
            ("\"1\"", "\"1\""),
            ("1.5", "1.5"),
            ("[1]", "not a number"),
        ] {
            assert_eq!(
                errors(&format!("name: t\nversion: 1.0.0\ncontract: {value}\n")),
                [format!(
                    "contract: is {said}, and this engine knows contract 1 only; the theme needs an engine that knows its contract, or a version written for contract 1"
                )],
                "{value}"
            );
        }
    }

    #[test]
    fn an_option_is_a_choice_or_a_switch_and_nothing_else() {
        let option = |yaml: &str| errors(&format!("{HEAD}options:\n  style: {yaml}\n"));
        assert!(option("{choices: [a, b], default: b}").is_empty());
        assert!(option("{switch: false}").is_empty());
        let kinds = "must be a choice (`choices` and `default`) or a switch (`switch: true` or `switch: false`)";
        assert_eq!(option("modern"), [format!("options.style: {kinds}")]);
        assert_eq!(option("{}"), [format!("options.style: {kinds}")]);
        assert_eq!(option("{text: hello}"), [format!("options.style: {kinds}")]);
        assert_eq!(
            option("{choices: [a], default: a, switch: true}"),
            [format!(
                "options.style: is both a choice and a switch; it {kinds}"
            )]
        );
        assert_eq!(
            option("{choices: [a], default: a, colour: red}"),
            [
                "options.style.colour: is not part of an option: a choice has `choices`, `default` and, if it likes, `assets`; a switch has `switch`"
            ]
        );
        assert_eq!(
            option("{switch: on}"),
            ["options.style.switch: must be true or false"]
        );
        assert_eq!(
            option("{choices: [a, b]}"),
            ["options.style: is a choice, so it needs a `default`: one of its choices"]
        );
        assert_eq!(
            option("{default: a}"),
            ["options.style: is a choice, so it needs `choices`: a list of words"]
        );
        assert_eq!(
            option("{choices: [a, b], default: c}"),
            ["options.style.default: must be one of a or b, not \"c\""]
        );
        assert_eq!(
            option("{choices: [a, a], default: a}"),
            ["options.style.choices.1: a is listed twice"]
        );
        assert_eq!(
            option("{choices: [A], default: A}"),
            [
                "options.style.choices.0: must be a word of lowercase letters, digits and -, starting with a letter"
            ]
        );
        assert_eq!(
            option("{choices: [], default: a}"),
            ["options.style.choices: must name at least one word"]
        );
        assert_eq!(
            errors(&format!("{HEAD}options:\n  font-size: {{switch: true}}\n")),
            [
                "options.font-size: an option's name is lowercase letters, digits and _, starting with a letter, so a template can read it as theme.options.<name>"
            ]
        );
    }

    #[test]
    fn a_choice_may_name_the_asset_folders_that_go_with_its_words() {
        let with = |assets: &str| {
            errors(&format!(
                "{HEAD}options:\n  style:\n    choices: [modern, news]\n    default: modern\n    assets: {assets}\n"
            ))
        };
        let r = read(&format!(
            "{HEAD}options:\n  style:\n    choices: [modern, news, diary]\n    default: modern\n    assets:\n      modern: style-modern/\n      news: styles/news/\n"
        ));
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let d = r.description.unwrap_or_else(|| unreachable!());
        let ThemeOption::Choice { assets, .. } = &d.options["style"] else {
            unreachable!()
        };
        assert_eq!(assets["modern"], ["style-modern/"]);
        assert_eq!(assets["news"], ["styles/news/"]);
        assert!(!assets.contains_key("diary"));

        assert_eq!(
            with("{paper: style-paper/}"),
            [
                "options.style.assets.paper: is not one of the option's choices; it must be one of modern or news"
            ]
        );
        for bad in [
            "style-modern",
            "../x/",
            "/x/",
            "a//b/",
            ".hidden/",
            "\"a\\\\b/\"",
        ] {
            assert_eq!(with(&format!("{{modern: {bad}}}")).len(), 1, "{bad}");
        }
        assert_eq!(
            with("{modern: \"../fonts/\"}"),
            [
                "options.style.assets.modern: \"../fonts/\" is not a folder under assets/: a path such as style-modern/, with its closing /, no .. and no leading /"
            ]
        );
        assert_eq!(with("[style-modern/]").len(), 1);
        // A word may name a list of folders, and a folder may go with more than one word.
        assert!(with("{modern: [a/]}").is_empty());
        assert!(with("{modern: [style-modern/, thai/], news: [style-news/, thai/]}").is_empty());
        assert!(with("{modern: fonts/, news: fonts/}").is_empty());
        let r = read(&format!(
            "{HEAD}options:\n  style:\n    choices: [modern, news]\n    default: modern\n    assets:\n      modern: style-modern/\n      news: [style-news/, thai/]\n"
        ));
        let d = r.description.unwrap_or_else(|| unreachable!());
        let ThemeOption::Choice { assets, .. } = &d.options["style"] else {
            unreachable!()
        };
        assert_eq!(assets["modern"], ["style-modern/"]);
        assert_eq!(assets["news"], ["style-news/", "thai/"]);
        assert_eq!(
            with("{modern: []}"),
            [
                "options.style.assets.modern: must name at least one folder under assets/, such as style-modern/"
            ]
        );
        assert_eq!(
            with("{modern: [a/, a/]}"),
            ["options.style.assets.modern.1: a/ is named twice for this word"]
        );
        assert_eq!(
            with("{modern: [a/, ../b/]}"),
            [
                "options.style.assets.modern.1: \"../b/\" is not a folder under assets/: a path such as style-modern/, with its closing /, no .. and no leading /"
            ]
        );
        assert_eq!(
            with("{modern: [a/, 3]}"),
            [
                "options.style.assets.modern.1: must be a folder under assets/, such as style-modern/, or a list of them"
            ]
        );
        assert_eq!(
            with("{modern: fonts/, news: fonts/news/}"),
            [
                "options.style.assets.news: fonts/news/ and fonts/ (options.style.assets.modern) are one inside the other; a named folder may not hold another"
            ]
        );
        assert_eq!(
            errors(&format!(
                "{HEAD}options:\n  robot:\n    switch: true\n    assets: {{x: a/}}\n"
            )),
            ["options.robot.assets: goes with a choice only: a switch has no files of its own"]
        );
    }

    #[test]
    fn an_unknown_key_is_a_warning_that_names_it() {
        assert_eq!(
            warnings(&format!("{HEAD}script: [a.js]\nsupports: {{maps: true}}\n")),
            [
                "script: is not a key a theme's description has; it is ignored",
                "supports.maps: is not a part of the journal's vocabulary this engine knows; it is ignored",
            ]
        );
    }

    fn given(pairs: &[(&str, OptionValue)]) -> BTreeMap<String, OptionValue> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn describe(issues: &[Issue]) -> Vec<String> {
        issues.iter().map(Issue::describe).collect()
    }

    #[test]
    fn a_journal_s_choices_against_the_theme_s_options() {
        let d = good();
        let word = |w: &str| OptionValue::Word(w.to_owned());

        // A good value, and one left out: its default.
        let c = d.choose(&given(&[("style", word("news"))]));
        assert!(c.errors.is_empty() && c.warnings.is_empty(), "{c:?}");
        assert_eq!(c.values["style"], word("news"));
        assert_eq!(c.values["robot"], OptionValue::Switch(true));

        // Nothing said: every option has its default.
        let c = d.choose(&BTreeMap::new());
        assert_eq!(c.values.len(), 2);
        assert_eq!(c.values["style"], word("modern"));

        // A bad value: an error naming the allowed words.
        let c = d.choose(&given(&[
            ("style", word("magazine")),
            ("robot", word("yes")),
        ]));
        assert_eq!(
            describe(&c.errors),
            [
                "theme.robot: is a switch: true or false, not \"yes\"",
                "theme.style: must be one of modern, news or diary, not \"magazine\"",
            ]
        );
        assert_eq!(
            describe(
                &d.choose(&given(&[("style", OptionValue::Switch(true))]))
                    .errors
            ),
            ["theme.style: must be one of modern, news or diary, not true"]
        );

        // An option the theme does not have: a warning, and ignored.
        let c = d.choose(&given(&[
            ("colour", word("red")),
            ("robot", OptionValue::Switch(false)),
        ]));
        assert!(c.errors.is_empty());
        assert_eq!(
            describe(&c.warnings),
            ["theme.colour: the theme my-theme has no option of this name; it is ignored"]
        );
        assert!(!c.values.contains_key("colour"));
        assert_eq!(c.values["robot"], OptionValue::Switch(false));
    }
}
