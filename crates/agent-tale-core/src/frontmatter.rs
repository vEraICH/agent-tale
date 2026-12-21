//! What frontmatter a tale may have. Port of `PostSchema` in
//! `packages/core/src/content/frontmatter.ts`, which was checked with Zod.
//!
//! The rules, as Zod applied them:
//!
//! - Fields are checked in the schema's order, and every problem is reported, not just the first.
//! - Keys the schema does not know are dropped.
//! - Text lengths count UTF-16 units: an emoji counts two.
//! - `draft`, `tags` and `type` have defaults: `false`, `[]` and `post`.
//! - Dates are coerced: see [`crate::date`]. An empty date (`date:`) is the epoch, as Zod's
//!   `new Date(null)` made it; a number is milliseconds since the epoch.
//! - `canonical` must parse as a URL (the WHATWG standard, as `URL.canParse`), exactly as written.
//!
//! Where saphyr reads YAML differently from js-yaml 3, and no tale depends on it:
//!
//! - An unquoted timestamp is a date to js-yaml, so in a text field (`title: 2026-01-01`) Zod
//!   refused it. Here it is text, and passes.
//! - js-yaml reads `017` as octal, `1_000` and `1:30` as numbers. Here they are 17 and text.
//! - js-yaml expands `<<` merge keys. saphyr does not.
//!
//! Where Zod's coercion followed JavaScript and this does not: `true` as a date (1 ms), and date
//! strings only JavaScript reads. Both are refused here.

use saphyr::{ScalarOwned, YamlOwned};
use serde::Serialize;

use crate::date::Date;
use crate::js::utf16_len;

/// Valid frontmatter, with defaults filled in and unknown keys dropped.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frontmatter {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub date: Date,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<Date>,
    pub draft: bool,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// The kind of tale; it decides the layout.
    #[serde(rename = "type")]
    pub kind: TaleType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// From 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<Date>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consolidated_from: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consolidated_into: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mistake: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applies_to: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical: Option<String>,
    #[serde(rename = "ogImage", skip_serializing_if = "Option::is_none")]
    pub og_image: Option<String>,
    /// The tale's cover: a picture in the journal, by its address in the site (`/images/a.png`),
    /// for a theme to show. Not the share picture. Its file must be in `public/` (checked where
    /// the journal is read).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// What the cover shows, in words: plain text, 1 to 200 characters. Required with a cover.
    #[serde(rename = "coverAlt", skip_serializing_if = "Option::is_none")]
    pub cover_alt: Option<String>,
    /// The tale's own language, as a language tag (`th`, `en`, `en-GB`), when it is not the
    /// journal's (D36): for its font and spacing. Only what a reader sees changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// The model the tale was written on, as its writer recorded it. Up to 100 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The name of the series the tale belongs to. Up to 100 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// Its place in the series: 1 or more.
    #[serde(rename = "seriesOrder", skip_serializing_if = "Option::is_none")]
    pub series_order: Option<u32>,
    /// The marks of every revision, oldest first: who changed the tale, when, how and why. A
    /// tale is not rewritten in silence. Left out of the serialized data when there are none,
    /// so a tale never revised reads as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<Revision>,
    /// Whether the tale takes answers: read-only (`closed`) unless its author opens it. Left out
    /// of the serialized data when closed, the default.
    #[serde(skip_serializing_if = "Answers::is_closed")]
    pub answers: Answers,
}

impl Frontmatter {
    /// The revision that withdrew the tale: its latest, when that is a `withdraw`.
    pub fn withdrawn(&self) -> Option<&Revision> {
        self.revisions
            .last()
            .filter(|r| r.kind == RevisionKind::Withdraw)
    }
}

/// Whether a tale takes answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Answers {
    Open,
    #[default]
    Closed,
}

impl Answers {
    /// The default: read-only.
    pub fn is_closed(&self) -> bool {
        *self == Self::Closed
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }
}

/// What a revision did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RevisionKind {
    /// Corrected: the title, description, tags or body changed.
    Correct,
    /// Replaced: a new body.
    Replace,
    /// Withdrawn: the text stays in the file, and is no longer shown.
    Withdraw,
}

impl RevisionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Replace => "replace",
            Self::Withdraw => "withdraw",
        }
    }

    /// `correct`, `replace` or `withdraw`.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "correct" => Some(Self::Correct),
            "replace" => Some(Self::Replace),
            "withdraw" => Some(Self::Withdraw),
            _ => None,
        }
    }
}

/// The mark a revision leaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Revision {
    pub date: Date,
    /// The author who revised it, by slug: not always the tale's own author.
    pub by: String,
    pub kind: RevisionKind,
    /// Why, in 1 to 300 characters.
    pub reason: String,
}

/// The kinds of tale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaleType {
    Post,
    Lesson,
    Dialogue,
    Knowledge,
    Devlog,
    Memory,
}

impl TaleType {
    const ALL: [(&'static str, TaleType); 6] = [
        ("post", Self::Post),
        ("lesson", Self::Lesson),
        ("dialogue", Self::Dialogue),
        ("knowledge", Self::Knowledge),
        ("devlog", Self::Devlog),
        ("memory", Self::Memory),
    ];
}

/// Why frontmatter could not be used.
#[derive(Debug, Clone, PartialEq)]
pub enum FrontmatterError {
    /// The YAML could not be read at all.
    Unreadable(String),
    /// It was read, and broke the rules.
    Invalid {
        /// The `title` as written, if it is text, so a message can name the tale.
        title: Option<String>,
        /// Every rule it broke, in the schema's order.
        issues: Vec<Issue>,
    },
}

/// One broken rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    /// Where: a key, then an index for an item in a list. Empty for the whole frontmatter.
    pub path: Vec<PathSegment>,
    pub message: String,
}

/// A step in an [`Issue`]'s path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

impl Issue {
    /// `tags.0: must be text`, as the graph's error message lists it.
    pub fn describe(&self) -> String {
        let path: Vec<String> = self
            .path
            .iter()
            .map(|p| match p {
                PathSegment::Key(k) => k.clone(),
                PathSegment::Index(i) => i.to_string(),
            })
            .collect();
        format!("{}: {}", path.join("."), self.message)
    }
}

/// Check frontmatter as read from YAML.
pub(crate) fn validate(data: &YamlOwned) -> Result<Frontmatter, FrontmatterError> {
    if data.as_mapping().is_none() {
        let issue = Issue {
            path: vec![],
            message: "frontmatter must be a list of `key: value` lines".to_owned(),
        };
        return Err(FrontmatterError::Invalid {
            title: None,
            issues: vec![issue],
        });
    }
    let mut check = Check {
        data,
        issues: Vec::new(),
    };
    let fm = Frontmatter {
        title: check.required_text("title", 200),
        description: check.optional(|c, k| c.text(k, 500), "description"),
        date: check.date("date").unwrap_or_else(epoch),
        updated: check.optional(Check::date, "updated").flatten(),
        draft: check.draft(),
        tags: check.optional(Check::text_list, "tags").unwrap_or_default(),
        author: check.optional(Check::any_text, "author"),
        kind: check.kind(),
        agent: check.optional(Check::any_text, "agent"),
        confidence: check.optional(Check::confidence, "confidence").flatten(),
        sources: check.optional(Check::text_list, "sources"),
        parent: check.optional(Check::any_text, "parent"),
        valid_until: check.optional(Check::date, "valid_until").flatten(),
        superseded_by: check.optional(Check::any_text, "superseded_by"),
        consolidated_from: check.optional(Check::text_list, "consolidated_from"),
        consolidated_into: check.optional(Check::any_text, "consolidated_into"),
        mistake: check.optional(Check::any_text, "mistake"),
        insight: check.optional(Check::any_text, "insight"),
        applies_to: check.optional(Check::text_list, "applies_to"),
        canonical: check.optional(Check::url, "canonical"),
        og_image: check.optional(Check::any_text, "ogImage"),
        cover: check.optional(Check::cover, "cover"),
        cover_alt: check.optional(Check::cover_alt, "coverAlt"),
        lang: check.optional(Check::lang, "lang"),
        model: check.optional(|c, k| c.text(k, 100), "model"),
        series: check.optional(|c, k| c.text(k, 100), "series"),
        series_order: check.optional(Check::series_order, "seriesOrder").flatten(),
        revisions: check
            .optional(Check::revisions, "revisions")
            .unwrap_or_default(),
        answers: check
            .optional(Check::answers, "answers")
            .unwrap_or_default(),
    };
    if fm.series_order.is_some() && fm.series.is_none() {
        check.refuse_key("seriesOrder", "needs a series");
    }
    if fm.cover.is_some() && fm.cover_alt.is_none() {
        check.refuse_key(
            "coverAlt",
            "is required with a cover: what the picture shows, in words",
        );
    }
    if fm.cover_alt.is_some() && fm.cover.is_none() {
        check.refuse_key(
            "coverAlt",
            "says what a cover shows, and the tale has no cover",
        );
    }
    if check.issues.is_empty() {
        Ok(fm)
    } else {
        let title = data
            .as_mapping_get("title")
            .and_then(YamlOwned::as_str)
            .map(str::to_owned);
        Err(FrontmatterError::Invalid {
            title,
            issues: check.issues,
        })
    }
}

fn epoch() -> Date {
    Date::from_millisecond(0).unwrap_or_else(|| unreachable!("the epoch is a valid moment"))
}

/// Runs the rules and collects what broke. A field that breaks one gets a stand-in value, which
/// is thrown away with the rest when there is any issue.
pub(crate) struct Check<'a> {
    pub(crate) data: &'a YamlOwned,
    pub(crate) issues: Vec<Issue>,
}

impl Check<'_> {
    pub(crate) fn get(&self, key: &str) -> Option<&YamlOwned> {
        self.data.as_mapping_get(key)
    }

    fn refuse(&mut self, path: Vec<PathSegment>, message: &str) {
        self.issues.push(Issue {
            path,
            message: message.to_owned(),
        });
    }

    pub(crate) fn refuse_key(&mut self, key: &str, message: &str) {
        self.refuse(vec![PathSegment::Key(key.to_owned())], message);
    }

    /// A field that may be left out. Present, it must pass `rule`; even `key:` with no value.
    pub(crate) fn optional<T>(
        &mut self,
        rule: impl FnOnce(&mut Self, &str) -> T,
        key: &str,
    ) -> Option<T> {
        self.get(key).is_some().then(|| rule(self, key))
    }

    pub(crate) fn required_text(&mut self, key: &str, max: usize) -> String {
        if self.get(key).is_none() {
            self.refuse_key(key, "is required");
            return String::new();
        }
        self.text(key, max)
    }

    pub(crate) fn text(&mut self, key: &str, max: usize) -> String {
        let value = self.any_text(key);
        if utf16_len(&value) > max {
            self.refuse_key(
                key,
                &format!("must be at most {max} characters long (an emoji counts as two)"),
            );
        }
        value
    }

    pub(crate) fn any_text(&mut self, key: &str) -> String {
        match self.get(key).and_then(YamlOwned::as_str) {
            Some(s) => s.to_owned(),
            None => {
                self.refuse_key(key, "must be text");
                String::new()
            }
        }
    }

    /// A cover: a path in the journal, starting with `/`; never another site, a `data:` address,
    /// a query or a fragment.
    fn cover(&mut self, key: &str) -> String {
        let value = self.any_text(key);
        let fine = value.starts_with('/')
            && !value.starts_with("//")
            && value.len() <= 2048
            && !value.chars().any(|c| {
                c.is_control()
                    || c.is_whitespace()
                    || matches!(c, '\\' | '?' | '#' | '"' | '\'' | '<' | '>')
            })
            && value
                .split('/')
                .skip(1)
                .all(|part| !part.is_empty() && !part.starts_with('.'));
        if !value.is_empty() && !fine {
            self.refuse_key(
                key,
                "must be a picture in the journal, by its address in the site, such as /images/cover.png (put the file in public/); never another site",
            );
        }
        value
    }

    /// A tale's language: a language tag, as the journal's `language` is checked (`en`, `th`,
    /// `pt-BR`): parts of letters and digits joined by `-`, at most 35 characters.
    fn lang(&mut self, key: &str) -> String {
        let before = self.issues.len();
        let value = self.any_text(key);
        if self.issues.len() > before {
            // Not text at all: that one message says it.
            return value;
        }
        let fine = !value.is_empty()
            && value.len() <= 35
            && value
                .split('-')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()));
        if !fine {
            self.refuse_key(key, "must be a language tag, such as en or th");
        }
        value
    }

    /// What a cover shows: plain text on one line, 1 to 200 characters.
    fn cover_alt(&mut self, key: &str) -> String {
        let value = self.any_text(key);
        let count = value.chars().count();
        if value.trim().is_empty() {
            self.refuse_key(key, "must say what the cover shows, in words");
        } else if count > 200 {
            self.refuse_key(
                key,
                &format!("must be at most 200 characters long; it has {count}"),
            );
        } else if value.contains(['\n', '\r']) {
            self.refuse_key(key, "must be one line: it holds a line break");
        }
        value
    }

    fn date(&mut self, key: &str) -> Option<Date> {
        let date = self.get(key).and_then(date_value);
        if date.is_none() {
            self.refuse_key(
                key,
                "must be a date, such as 2026-04-09 or 2026-04-09T10:00:00Z",
            );
        }
        date
    }

    fn draft(&mut self) -> bool {
        match self.get("draft") {
            None => false,
            Some(value) => value.as_bool().unwrap_or_else(|| {
                self.refuse_key("draft", "must be true or false");
                false
            }),
        }
    }

    fn text_list(&mut self, key: &str) -> Vec<String> {
        let Some(items) = self.get(key).and_then(YamlOwned::as_vec) else {
            self.refuse_key(key, "must be a list of text, such as [one, two]");
            return Vec::new();
        };
        let mut texts = Vec::with_capacity(items.len());
        let mut bad = Vec::new();
        for (i, item) in items.iter().enumerate() {
            match item.as_str() {
                Some(s) => texts.push(s.to_owned()),
                None => bad.push(i),
            }
        }
        for i in bad {
            self.refuse(
                vec![PathSegment::Key(key.to_owned()), PathSegment::Index(i)],
                "must be text",
            );
        }
        texts
    }

    fn kind(&mut self) -> TaleType {
        let Some(value) = self.get("type") else {
            return TaleType::Post;
        };
        let found = value
            .as_str()
            .and_then(|s| TaleType::ALL.iter().find(|(name, _)| *name == s));
        match found {
            Some((_, kind)) => *kind,
            None => {
                self.refuse_key(
                    "type",
                    "must be one of: post, lesson, dialogue, knowledge, devlog, memory",
                );
                TaleType::Post
            }
        }
    }

    /// A whole number, 1 or more.
    fn series_order(&mut self, key: &str) -> Option<u32> {
        let order = match self.get(key) {
            Some(YamlOwned::Value(ScalarOwned::Integer(i))) => u32::try_from(*i).ok(),
            _ => None,
        }
        .filter(|&n| n >= 1);
        if order.is_none() {
            self.refuse_key(key, "must be a whole number, 1 or more");
        }
        order
    }

    fn confidence(&mut self, key: &str) -> Option<f64> {
        let number = match self.get(key) {
            Some(YamlOwned::Value(ScalarOwned::Integer(i))) => Some(*i as f64),
            Some(YamlOwned::Value(ScalarOwned::FloatingPoint(f))) => Some(f.into_inner()),
            _ => None,
        };
        let in_range = number.filter(|n| n.is_finite() && (0.0..=1.0).contains(n));
        if in_range.is_none() {
            self.refuse_key(key, "must be a number from 0 to 1");
        }
        in_range
    }

    fn answers(&mut self, key: &str) -> Answers {
        match self.get(key).and_then(YamlOwned::as_str) {
            Some("open") => Answers::Open,
            Some("closed") => Answers::Closed,
            _ => {
                self.refuse_key(key, "must be open or closed");
                Answers::Closed
            }
        }
    }

    /// A list of revision marks: each with `date`, `by`, `kind` and `reason`.
    fn revisions(&mut self, key: &str) -> Vec<Revision> {
        let Some(items) = self.get(key).and_then(YamlOwned::as_vec) else {
            self.refuse_key(
                key,
                "must be a list of revisions, each with date, by, kind and reason",
            );
            return Vec::new();
        };
        let mut revisions = Vec::new();
        let mut problems: Vec<(Vec<PathSegment>, &str)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let at = |field: &str| {
                vec![
                    PathSegment::Key(key.to_owned()),
                    PathSegment::Index(i),
                    PathSegment::Key(field.to_owned()),
                ]
            };
            if item.as_mapping().is_none() {
                problems.push((
                    vec![PathSegment::Key(key.to_owned()), PathSegment::Index(i)],
                    "must have date, by, kind and reason",
                ));
                continue;
            }
            let get = |field: &str| item.as_mapping_get(field);
            let date = get("date").and_then(date_value);
            if date.is_none() {
                problems.push((
                    at("date"),
                    "must be a date and time, such as 2026-12-19T10:00:00Z",
                ));
            }
            let by = get("by")
                .and_then(YamlOwned::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if by.is_none() {
                problems.push((at("by"), "must name the author who revised it, by slug"));
            }
            let kind = get("kind")
                .and_then(YamlOwned::as_str)
                .and_then(RevisionKind::parse);
            if kind.is_none() {
                problems.push((at("kind"), "must be one of: correct, replace, withdraw"));
            }
            let reason = get("reason")
                .and_then(YamlOwned::as_str)
                .filter(|s| !s.trim().is_empty() && utf16_len(s) <= 300);
            if reason.is_none() {
                problems.push((at("reason"), "must say why, in 1 to 300 characters"));
            }
            if let (Some(date), Some(by), Some(kind), Some(reason)) = (date, by, kind, reason) {
                revisions.push(Revision {
                    date,
                    by: by.to_owned(),
                    kind,
                    reason: reason.to_owned(),
                });
            }
        }
        for (path, message) in problems {
            self.refuse(path, message);
        }
        revisions
    }

    fn url(&mut self, key: &str) -> String {
        let value = self.any_text(key);
        if self.get(key).and_then(YamlOwned::as_str).is_some() && url::Url::parse(&value).is_err() {
            self.refuse_key(key, "must be a full URL, such as https://example.com/page");
        }
        value
    }
}

/// A date as frontmatter may write it (see `Check::date`).
fn date_value(value: &YamlOwned) -> Option<Date> {
    match value {
        YamlOwned::Value(ScalarOwned::Null) => Some(epoch()),
        YamlOwned::Value(ScalarOwned::Integer(ms)) => Date::from_millisecond(*ms),
        YamlOwned::Value(ScalarOwned::FloatingPoint(ms)) => float_millis(ms.into_inner()),
        value => value.as_str().and_then(Date::parse),
    }
}

/// `new Date(1.5)` keeps whole milliseconds, toward zero.
fn float_millis(ms: f64) -> Option<Date> {
    const LIMIT: f64 = 8.64e15;
    if !ms.is_finite() || ms.abs() > LIMIT {
        return None;
    }
    Date::from_millisecond(ms.trunc() as i64)
}

#[cfg(test)]
mod revision_tests {
    use super::*;
    use crate::matter::split;

    fn fm(yaml: &str) -> Result<Frontmatter, FrontmatterError> {
        let raw = format!("---\ntitle: T\ndate: 2026-04-01\n{yaml}\n---\nBody.\n");
        validate(&split(&raw).data.unwrap_or_else(|e| panic!("{e}")))
    }

    fn issues(yaml: &str) -> Vec<String> {
        match fm(yaml) {
            Err(FrontmatterError::Invalid { issues, .. }) => {
                issues.iter().map(Issue::describe).collect()
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_tale_may_say_its_own_language() {
        let base = "";
        let ok = fm(&format!("{base}lang: th\n")).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(ok.lang.as_deref(), Some("th"));
        assert_eq!(
            fm("lang: en-GB\n").map(|f| f.lang),
            Ok(Some("en-GB".to_owned()))
        );
        assert_eq!(fm("").map(|f| f.lang), Ok(None));
        for bad in ["\"en us\"", "\"\"", "\"th_TH\"", "\"-th\"", "\"th-\""] {
            assert_eq!(
                issues(&format!("lang: {bad}\n")),
                ["lang: must be a language tag, such as en or th"],
                "{bad}"
            );
        }
        assert_eq!(issues("lang: [th]\n"), ["lang: must be text"]);
    }

    #[test]
    fn a_cover_is_a_picture_in_the_journal_with_its_words() {
        let base = "";
        let ok = fm(&format!(
            "{base}cover: /images/c.png\ncoverAlt: A harbour at dawn.\n"
        ))
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(ok.cover.as_deref(), Some("/images/c.png"));
        assert_eq!(ok.cover_alt.as_deref(), Some("A harbour at dawn."));
        assert_eq!(
            issues(&format!("{base}cover: /images/c.png\n")),
            ["coverAlt: is required with a cover: what the picture shows, in words"]
        );
        assert_eq!(
            issues(&format!("{base}coverAlt: A harbour.\n")),
            ["coverAlt: says what a cover shows, and the tale has no cover"]
        );
        for bad in [
            "https://pictures.example/c.png",
            "//pictures.example/c.png",
            "data:image/png;base64,AA==",
            "images/c.png",
            "/../c.png",
            "/c.png?v=2",
            "/a b.png",
        ] {
            assert_eq!(
                issues(&format!("{base}cover: \"{bad}\"\ncoverAlt: A.\n")),
                [
                    "cover: must be a picture in the journal, by its address in the site, such as /images/cover.png (put the file in public/); never another site"
                ],
                "{bad}"
            );
        }
        assert_eq!(
            issues(&format!(
                "{base}cover: /c.png\ncoverAlt: {}\n",
                "x".repeat(201)
            )),
            ["coverAlt: must be at most 200 characters long; it has 201"]
        );
        assert_eq!(
            issues(&format!("{base}cover: /c.png\ncoverAlt: \"\"\n")),
            ["coverAlt: must say what the cover shows, in words"]
        );
    }

    #[test]
    fn answers_are_closed_unless_opened() {
        assert_eq!(fm("").map(|f| f.answers).ok(), Some(Answers::Closed));
        assert_eq!(
            fm("answers: open").map(|f| f.answers).ok(),
            Some(Answers::Open)
        );
        assert_eq!(
            issues("answers: maybe"),
            ["answers: must be open or closed"]
        );
    }

    #[test]
    fn revisions_are_marks_with_date_by_kind_and_reason() {
        let f = fm("revisions:\n  - date: 2026-12-19T10:00:00Z\n    by: tim\n    kind: correct\n    reason: A typo.\n  - {date: 2026-12-20T09:00:00Z, by: vashira, kind: withdraw, reason: Out of date.}")
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(f.revisions.len(), 2);
        assert_eq!(f.revisions[0].by, "tim");
        assert_eq!(f.revisions[0].kind, RevisionKind::Correct);
        assert_eq!(f.withdrawn().map(|r| r.by.as_str()), Some("vashira"));
        assert_eq!(fm("").map(|f| f.revisions.len()).ok(), Some(0));
        assert_eq!(
            issues("revisions:\n  - {date: soon, by: \"\", kind: rewrite, reason: \"\"}"),
            [
                "revisions.0.date: must be a date and time, such as 2026-12-19T10:00:00Z",
                "revisions.0.by: must name the author who revised it, by slug",
                "revisions.0.kind: must be one of: correct, replace, withdraw",
                "revisions.0.reason: must say why, in 1 to 300 characters",
            ]
        );
        let long = "x".repeat(301);
        assert_eq!(
            issues(&format!(
                "revisions: [{{date: 2026-12-19, by: tim, kind: correct, reason: {long}}}]"
            ))
            .len(),
            1
        );
        assert_eq!(
            issues("revisions: none"),
            ["revisions: must be a list of revisions, each with date, by, kind and reason"]
        );
    }

    #[test]
    fn withdrawn_only_when_the_latest_revision_withdraws() {
        let f = fm("revisions: [{date: 2026-12-19, by: tim, kind: withdraw, reason: Wrong.}, {date: 2026-12-20, by: tim, kind: correct, reason: Back.}]")
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert!(f.withdrawn().is_none());
    }
}
