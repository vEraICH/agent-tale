//! The journal's vocabulary (D42, rust-16): words a journal says, which every theme can read, so
//! a journal can change its theme and lose nothing but the showing. `spotlight`, `greeting`,
//! `about` and `elsewhere`, and `calendar` beside `language`.
//!
//! Every value is plain text: no markdown, no HTML, escaped wherever it is written. A limit is
//! counted in characters. A line break is an error, except in `about.text`, where a blank line
//! starts a new paragraph. An address (`to`) is a page in the journal or an `https://` address;
//! a picture is a path in the journal (that the file is in `public/` is checked by the build).

use saphyr::YamlOwned;

use super::{Reader, SettingsLink, site_address_problem, target_problem};

/// One thing the journal points its readers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spotlight {
    pub title: String,
    pub link: SettingsLink,
    /// A short line above the title.
    pub label: Option<String>,
    /// A short tag beside the title, such as a version.
    pub note: Option<String>,
    /// One sentence.
    pub lead: Option<String>,
    /// A paragraph.
    pub text: Option<String>,
    pub more: Option<SettingsLink>,
    /// A picture in the journal: its address in the site (`/images/board.png`).
    pub picture: Option<String>,
    /// The same picture for a dark page.
    pub picture_dark: Option<String>,
    /// The picture for a narrow screen, when the wide one does not read well small.
    pub picture_narrow: Option<String>,
    /// The narrow picture for a dark page.
    pub picture_narrow_dark: Option<String>,
    /// What the pictures show: all of them show the same thing.
    pub picture_alt: Option<String>,
}

/// How the journal greets a reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Greeting {
    pub headline: String,
    pub line: Option<String>,
}

/// What the journal is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub title: String,
    /// As written; [`About::paragraphs`] splits it.
    pub text: String,
}

impl About {
    /// The text's paragraphs: a blank line starts a new one; the lines of one are joined by a
    /// space.
    pub fn paragraphs(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut current: Vec<&str> = Vec::new();
        for line in self.text.lines() {
            let line = line.trim();
            if line.is_empty() {
                if !current.is_empty() {
                    out.push(current.join(" "));
                    current.clear();
                }
            } else {
                current.push(line);
            }
        }
        if !current.is_empty() {
            out.push(current.join(" "));
        }
        out
    }
}

/// One of the journal's other places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// What the place is: `GitHub`.
    pub label: String,
    /// The journal's name there: `vEraICH`.
    pub name: Option<String>,
    pub to: String,
}

/// The era a date is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calendar {
    Gregorian,
    /// The Buddhist era: the common year plus 543.
    Buddhist,
}

impl Calendar {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gregorian => "gregorian",
            Self::Buddhist => "buddhist",
        }
    }

    /// The calendar when the settings name none: Buddhist for Thai, else the common era.
    pub fn for_language(language: &str) -> Self {
        if primary_language(language) == "th" {
            Self::Buddhist
        } else {
            Self::Gregorian
        }
    }
}

/// A language tag's first part, lowercased: `th` for `th-TH`.
pub fn primary_language(tag: &str) -> String {
    tag.split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// At most this many places in `elsewhere`.
pub const ELSEWHERE_LIMIT: usize = 8;

const SPOTLIGHT_KEYS: [&str; 12] = [
    "title",
    "link",
    "label",
    "note",
    "lead",
    "text",
    "more",
    "picture",
    "picture_dark",
    "picture_narrow",
    "picture_narrow_dark",
    "picture_alt",
];

impl Reader {
    /// A field of plain text, up to `max` characters, on one line unless `lines`. `None` when it
    /// is missing; an error when it is required and missing or empty.
    fn word(
        &mut self,
        at: &[&str],
        value: Option<&YamlOwned>,
        max: usize,
        required: bool,
        lines: bool,
    ) -> Option<String> {
        let Some(value) = value else {
            if required {
                self.error(at, "is required");
            }
            return None;
        };
        let Some(text) = value.as_str() else {
            self.error(
                at,
                "must be text (a number or a date must be in quotes, such as \"1.2\")",
            );
            return None;
        };
        if required && text.trim().is_empty() {
            self.error(at, "is required, and is empty");
            return None;
        }
        let count = text.chars().count();
        if count > max {
            self.error(
                at,
                &format!("must be at most {max} characters long; it has {count}"),
            );
        }
        if !lines && text.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
            self.error(at, "must be one line: it holds a line break");
        }
        Some(text.to_owned())
    }

    /// An address: a page in the journal (`/tales/`, a `#fragment` allowed) or an `https://`
    /// address.
    fn word_address(&mut self, at: &[&str], value: Option<&YamlOwned>) -> Option<String> {
        let to = self.word(at, value, 2048, true, false)?;
        if let Some(problem) = target_problem(&to) {
            self.error(
                at,
                &problem.replace("an address inside the site", "a page in the journal"),
            );
        }
        Some(to)
    }

    /// `{ label, to }`.
    fn word_link(
        &mut self,
        at: &[&str],
        value: Option<&YamlOwned>,
        required: bool,
    ) -> Option<SettingsLink> {
        let Some(value) = value else {
            if required {
                self.error(at, "is required: a link, with `label` and `to`");
            }
            return None;
        };
        if value.as_mapping().is_none() {
            self.error(at, "must be a link, with `label` and `to`");
            return None;
        }
        self.unknown_keys(at, value, &["label", "to"]);
        let with = |key: &'static str| {
            let mut here = at.to_vec();
            here.push(key);
            here
        };
        let label = self.word(
            &with("label"),
            value.as_mapping_get("label"),
            30,
            true,
            false,
        );
        let to = self.word_address(&with("to"), value.as_mapping_get("to"));
        Some(SettingsLink {
            label: label?,
            to: to?,
        })
    }

    /// A picture: a path in the journal (`/images/a.png`), with no query or fragment.
    fn word_picture(&mut self, at: &[&str], value: Option<&YamlOwned>) -> Option<String> {
        let path = self.word(at, value, 2048, false, false)?;
        if let Some(problem) = site_address_problem(&path, false) {
            self.error(
                at,
                &format!(
                    "{problem}: a picture is a file of the journal, by its address in the site, such as /images/board.png (put the file in public/)"
                ),
            );
        }
        Some(path)
    }

    /// Check that `value` is a mapping with only these keys; `false` when it is not a mapping.
    fn word_map(&mut self, key: &str, value: &YamlOwned, known: &[&str], what: &str) -> bool {
        if value.as_mapping().is_none() {
            self.error(&[key], &format!("must be {what}"));
            return false;
        }
        self.unknown_keys(&[key], value, known);
        true
    }

    pub(super) fn spotlight(&mut self, value: &YamlOwned) -> Option<Spotlight> {
        if !self.word_map(
            "spotlight",
            value,
            &SPOTLIGHT_KEYS,
            "the one thing the journal points its readers to, with at least `title` and `link`",
        ) {
            return None;
        }
        let get = |k: &str| value.as_mapping_get(k);
        let title = self.word(&["spotlight", "title"], get("title"), 60, true, false);
        let link = self.word_link(&["spotlight", "link"], get("link"), true);
        let label = self.word(&["spotlight", "label"], get("label"), 40, false, false);
        let note = self.word(&["spotlight", "note"], get("note"), 20, false, false);
        let lead = self.word(&["spotlight", "lead"], get("lead"), 120, false, false);
        let text = self.word(&["spotlight", "text"], get("text"), 600, false, false);
        let more = self.word_link(&["spotlight", "more"], get("more"), false);
        let picture = self.word_picture(&["spotlight", "picture"], get("picture"));
        let picture_dark = self.word_picture(&["spotlight", "picture_dark"], get("picture_dark"));
        let picture_narrow =
            self.word_picture(&["spotlight", "picture_narrow"], get("picture_narrow"));
        let picture_narrow_dark = self.word_picture(
            &["spotlight", "picture_narrow_dark"],
            get("picture_narrow_dark"),
        );
        let picture_alt = self.word(
            &["spotlight", "picture_alt"],
            get("picture_alt"),
            200,
            false,
            false,
        );
        if picture_dark.is_some() && picture.is_none() {
            self.error(
                &["spotlight", "picture_dark"],
                "needs `picture`: it is the same picture, for a dark page",
            );
        }
        if picture_narrow.is_some() && picture.is_none() {
            self.error(
                &["spotlight", "picture_narrow"],
                "needs `picture`: it is the same picture, for a narrow screen",
            );
        }
        if picture_narrow_dark.is_some() && picture_narrow.is_none() {
            self.error(
                &["spotlight", "picture_narrow_dark"],
                "needs `picture_narrow`: it is the narrow picture, for a dark page",
            );
        }
        let any_picture = picture.is_some()
            || picture_dark.is_some()
            || picture_narrow.is_some()
            || picture_narrow_dark.is_some();
        if any_picture && picture_alt.is_none() {
            self.error(
                &["spotlight", "picture_alt"],
                "is required with a picture: what the picture shows, in words",
            );
        }
        if picture_alt.is_some() && !any_picture {
            self.warn(
                &["spotlight", "picture_alt"],
                "says what a picture shows, and there is no picture; it is ignored",
            );
        }
        Some(Spotlight {
            title: title?,
            link: link?,
            label,
            note,
            lead,
            text,
            more,
            picture,
            picture_dark,
            picture_narrow,
            picture_narrow_dark,
            picture_alt,
        })
    }

    pub(super) fn greeting(&mut self, value: &YamlOwned) -> Option<Greeting> {
        if !self.word_map(
            "greeting",
            value,
            &["headline", "line"],
            "how the journal greets a reader, with `headline` and, if it likes, `line`",
        ) {
            return None;
        }
        let get = |k: &str| value.as_mapping_get(k);
        let headline = self.word(&["greeting", "headline"], get("headline"), 120, true, false);
        let line = self.word(&["greeting", "line"], get("line"), 60, false, false);
        Some(Greeting {
            headline: headline?,
            line,
        })
    }

    pub(super) fn about(&mut self, value: &YamlOwned) -> Option<About> {
        if !self.word_map(
            "about",
            value,
            &["title", "text"],
            "what the journal is, with `title` and `text`",
        ) {
            return None;
        }
        let get = |k: &str| value.as_mapping_get(k);
        let title = self.word(&["about", "title"], get("title"), 60, true, false);
        let text = self.word(&["about", "text"], get("text"), 1200, true, true);
        Some(About {
            title: title?,
            text: text?,
        })
    }

    pub(super) fn elsewhere(&mut self, value: &YamlOwned) -> Vec<Place> {
        let Some(items) = value.as_vec() else {
            self.error(
                &["elsewhere"],
                "must be a list of the journal's other places, each with `label` and `to`",
            );
            return Vec::new();
        };
        if items.len() > ELSEWHERE_LIMIT {
            self.error(
                &["elsewhere"],
                &format!("holds {} places; at most {ELSEWHERE_LIMIT}", items.len()),
            );
        }
        let mut places = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let index = i.to_string();
            let at = ["elsewhere", index.as_str()];
            if item.as_mapping().is_none() {
                self.error(&at, "must be a place, with `label` and `to`");
                continue;
            }
            self.unknown_keys(&at, item, &["label", "name", "to"]);
            let get = |k: &str| item.as_mapping_get(k);
            let label = self.word(
                &["elsewhere", &index, "label"],
                get("label"),
                20,
                true,
                false,
            );
            let name = self.word(
                &["elsewhere", &index, "name"],
                get("name"),
                40,
                false,
                false,
            );
            let to = self.word_address(&["elsewhere", &index, "to"], get("to"));
            if let (Some(label), Some(to)) = (label, to) {
                places.push(Place { label, name, to });
            }
        }
        places
    }

    pub(super) fn calendar(&mut self, value: &YamlOwned) -> Option<Calendar> {
        match value.as_str() {
            Some("gregorian") => Some(Calendar::Gregorian),
            Some("buddhist") => Some(Calendar::Buddhist),
            Some(other) => {
                self.error(
                    &["calendar"],
                    &format!("must be gregorian or buddhist, not {other:?}"),
                );
                None
            }
            None => {
                self.error(&["calendar"], "must be gregorian or buddhist");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Settings, parse_settings};
    use super::*;
    use crate::frontmatter::Issue;

    fn read(yaml: &str) -> (Option<Settings>, Vec<String>, Vec<String>) {
        let r = parse_settings(&format!("title: t\n{yaml}"));
        let describe = |list: &[Issue]| list.iter().map(Issue::describe).collect::<Vec<_>>();
        (r.settings, describe(&r.errors), describe(&r.warnings))
    }

    fn errors(yaml: &str) -> Vec<String> {
        read(yaml).1
    }

    fn settings(yaml: &str) -> Settings {
        let (s, errors, warnings) = read(yaml);
        assert!(
            errors.is_empty() && warnings.is_empty(),
            "{errors:?} {warnings:?}"
        );
        s.unwrap_or_else(|| unreachable!())
    }

    const SPOTLIGHT: &str = "spotlight:
  title: a tracker
  link: {label: See it, to: \"https://tracker.example/\"}
  label: Also from this lab
  note: v1.2
  lead: The roadmap computes itself.
  text: Bring your own AI.
  more: {label: Read how we built it, to: /tales/how/}
  picture: /images/board.png
  picture_dark: /images/board-night.png
  picture_narrow: /images/board-narrow.png
  picture_narrow_dark: /images/board-narrow-night.png
  picture_alt: A board with three cards.
";

    #[test]
    fn a_full_spotlight_reads() {
        let s = settings(SPOTLIGHT);
        let spot = s.spotlight.unwrap_or_else(|| unreachable!());
        assert_eq!(spot.title, "a tracker");
        assert_eq!(spot.link.to, "https://tracker.example/");
        assert_eq!(spot.more.map(|m| m.to).as_deref(), Some("/tales/how/"));
        assert_eq!(
            spot.picture_dark.as_deref(),
            Some("/images/board-night.png")
        );
        assert_eq!(spot.note.as_deref(), Some("v1.2"));
        assert_eq!(
            spot.picture_narrow.as_deref(),
            Some("/images/board-narrow.png")
        );
        assert_eq!(
            spot.picture_narrow_dark.as_deref(),
            Some("/images/board-narrow-night.png")
        );
        // The least: a title and a link.
        let s = settings("spotlight: {title: x, link: {label: Go, to: \"/#here\"}}\n");
        assert!(
            s.spotlight
                .is_some_and(|sp| sp.lead.is_none() && sp.picture.is_none())
        );
    }

    #[test]
    fn a_spotlight_s_rules() {
        assert_eq!(
            errors("spotlight: {link: {label: Go, to: /}}\n"),
            ["spotlight.title: is required"]
        );
        assert_eq!(
            errors("spotlight: {title: x}\n"),
            ["spotlight.link: is required: a link, with `label` and `to`"]
        );
        assert_eq!(
            errors(&format!(
                "spotlight: {{title: {}, link: {{label: Go, to: /}}}}\n",
                "é".repeat(61)
            )),
            ["spotlight.title: must be at most 60 characters long; it has 61"]
        );
        assert_eq!(
            errors(&format!(
                "spotlight: {{title: x, link: {{label: {}, to: /}}}}\n",
                "a".repeat(31)
            )),
            ["spotlight.link.label: must be at most 30 characters long; it has 31"]
        );
        for (field, max) in [("label", 40), ("note", 20), ("lead", 120), ("text", 600)] {
            assert_eq!(
                errors(&format!(
                    "spotlight: {{title: x, link: {{label: Go, to: /}}, {field}: {}}}\n",
                    "x".repeat(max + 1)
                )),
                [format!(
                    "spotlight.{field}: must be at most {max} characters long; it has {}",
                    max + 1
                )]
            );
        }
        assert_eq!(
            errors("spotlight: {title: \"a\\nb\", link: {label: Go, to: /}}\n"),
            ["spotlight.title: must be one line: it holds a line break"]
        );
        for bad in [
            "\"#here\"",
            "\"http://x.example/\"",
            "\"javascript:alert(1)\"",
            "\"//x.example\"",
            "tales/",
        ] {
            assert_eq!(
                errors(&format!(
                    "spotlight: {{title: x, link: {{label: Go, to: {bad}}}}}\n"
                ))
                .len(),
                1,
                "{bad}"
            );
        }
        assert_eq!(
            errors("spotlight: {title: x, link: {label: Go, to: /}, picture: /a.png}\n"),
            ["spotlight.picture_alt: is required with a picture: what the picture shows, in words"]
        );
        assert_eq!(
            errors(
                "spotlight: {title: x, link: {label: Go, to: /}, picture_dark: /a.png, picture_alt: A}\n"
            ),
            ["spotlight.picture_dark: needs `picture`: it is the same picture, for a dark page"]
        );
        assert_eq!(
            errors(
                "spotlight: {title: x, link: {label: Go, to: /}, picture_narrow: /n.png, picture_alt: A}\n"
            ),
            [
                "spotlight.picture_narrow: needs `picture`: it is the same picture, for a narrow screen"
            ]
        );
        assert_eq!(
            errors(
                "spotlight: {title: x, link: {label: Go, to: /}, picture: /a.png, picture_narrow_dark: /n.png, picture_alt: A}\n"
            ),
            [
                "spotlight.picture_narrow_dark: needs `picture_narrow`: it is the narrow picture, for a dark page"
            ]
        );
        assert_eq!(
            errors(
                "spotlight: {title: x, link: {label: Go, to: /}, picture: /a.png, picture_narrow: /n.png}\n"
            ),
            ["spotlight.picture_alt: is required with a picture: what the picture shows, in words"]
        );
        assert_eq!(
            errors("spotlight: {title: x, link: {label: Go, to: /}, picture: /a.png, picture_narrow: \"https://cdn.example/n.png\", picture_alt: A}\n").len(),
            1
        );
        for bad in [
            "https://cdn.example/a.png",
            "images/a.png",
            "/a.png?v=2",
            "/../a.png",
        ] {
            assert_eq!(
                errors(&format!("spotlight: {{title: x, link: {{label: Go, to: /}}, picture: \"{bad}\", picture_alt: A}}\n")).len(),
                1,
                "{bad}"
            );
        }
        let (_, errors, warnings) =
            read("spotlight: {title: x, link: {label: Go, to: /, colour: red}, size: big}\n");
        assert!(errors.is_empty());
        assert_eq!(
            warnings,
            [
                "spotlight.size: is not a setting Agent-Tale knows; it is ignored",
                "spotlight.link.colour: is not a setting Agent-Tale knows; it is ignored",
            ]
        );
    }

    #[test]
    fn markup_in_a_value_is_kept_as_text() {
        let s = settings("greeting: {headline: \"<b>Hi</b> **there**\"}\n");
        assert_eq!(
            s.greeting.map(|g| g.headline).as_deref(),
            Some("<b>Hi</b> **there**")
        );
    }

    #[test]
    fn greeting_about_and_elsewhere() {
        let s = settings(
            "greeting: {headline: Hi!, line: Crafted by hand}\nabout:\n  title: About us\n  text: |\n    One line,\n    and the same paragraph.\n\n    A second.\nelsewhere:\n  - {label: GitHub, name: someone, to: \"https://github.com/someone\"}\n  - {label: Feed, to: /rss.xml}\n",
        );
        assert_eq!(
            s.greeting.map(|g| g.line),
            Some(Some("Crafted by hand".into()))
        );
        let about = s.about.unwrap_or_else(|| unreachable!());
        assert_eq!(
            about.paragraphs(),
            ["One line, and the same paragraph.", "A second."]
        );
        assert_eq!(s.elsewhere.len(), 2);
        assert_eq!(s.elsewhere[0].name.as_deref(), Some("someone"));
        assert!(s.elsewhere[1].name.is_none());

        assert_eq!(
            errors("greeting: {line: x}\n"),
            ["greeting.headline: is required"]
        );
        assert_eq!(
            errors(&format!("greeting: {{headline: {}}}\n", "x".repeat(121))),
            ["greeting.headline: must be at most 120 characters long; it has 121"]
        );
        assert_eq!(
            errors(&format!(
                "greeting: {{headline: x, line: {}}}\n",
                "x".repeat(61)
            )),
            ["greeting.line: must be at most 60 characters long; it has 61"]
        );
        assert_eq!(errors("about: {title: x}\n"), ["about.text: is required"]);
        assert_eq!(errors("about: {text: x}\n"), ["about.title: is required"]);
        assert_eq!(
            errors(&format!(
                "about: {{title: x, text: {}}}\n",
                "x".repeat(1201)
            )),
            ["about.text: must be at most 1200 characters long; it has 1201"]
        );
        assert_eq!(
            errors("about: {title: \"a\\nb\", text: x}\n"),
            ["about.title: must be one line: it holds a line break"]
        );
        assert_eq!(errors("about: x\n").len(), 1);
        assert_eq!(
            errors("elsewhere: [{label: GitHub}]\n"),
            ["elsewhere.0.to: is required"]
        );
        assert_eq!(
            errors(&format!(
                "elsewhere: [{{label: {}, to: /}}]\n",
                "x".repeat(21)
            )),
            ["elsewhere.0.label: must be at most 20 characters long; it has 21"]
        );
        assert_eq!(
            errors(&format!(
                "elsewhere: [{{label: x, name: {}, to: /}}]\n",
                "x".repeat(41)
            )),
            ["elsewhere.0.name: must be at most 40 characters long; it has 41"]
        );
        assert_eq!(
            errors("elsewhere: [{label: x, to: \"ftp://x.example\"}]\n").len(),
            1
        );
        let nine = "  - {label: x, to: /}\n".repeat(9);
        assert_eq!(
            errors(&format!("elsewhere:\n{nine}")),
            ["elsewhere: holds 9 places; at most 8"]
        );
        assert_eq!(errors("elsewhere: GitHub\n").len(), 1);
    }

    #[test]
    fn the_calendar_follows_the_language_unless_it_is_set() {
        assert_eq!(settings("").calendar, Calendar::Gregorian);
        assert_eq!(settings("language: th\n").calendar, Calendar::Buddhist);
        assert_eq!(settings("language: th-TH\n").calendar, Calendar::Buddhist);
        assert_eq!(
            settings("language: th\ncalendar: gregorian\n").calendar,
            Calendar::Gregorian
        );
        assert_eq!(
            settings("calendar: buddhist\n").calendar,
            Calendar::Buddhist
        );
        assert_eq!(
            errors("calendar: julian\n"),
            ["calendar: must be gregorian or buddhist, not \"julian\""]
        );
    }
}
