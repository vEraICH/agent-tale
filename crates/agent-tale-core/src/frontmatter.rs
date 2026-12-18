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
    /// The model the tale was written on, as its writer recorded it. Up to 100 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The name of the series the tale belongs to. Up to 100 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// Its place in the series: 1 or more.
    #[serde(rename = "seriesOrder", skip_serializing_if = "Option::is_none")]
    pub series_order: Option<u32>,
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
        model: check.optional(|c, k| c.text(k, 100), "model"),
        series: check.optional(|c, k| c.text(k, 100), "series"),
        series_order: check.optional(Check::series_order, "seriesOrder").flatten(),
    };
    if fm.series_order.is_some() && fm.series.is_none() {
        check.refuse_key("seriesOrder", "needs a series");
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

    fn date(&mut self, key: &str) -> Option<Date> {
        let date = match self.get(key) {
            None => None,
            Some(YamlOwned::Value(ScalarOwned::Null)) => Some(epoch()),
            Some(YamlOwned::Value(ScalarOwned::Integer(ms))) => Date::from_millisecond(*ms),
            Some(YamlOwned::Value(ScalarOwned::FloatingPoint(ms))) => float_millis(ms.into_inner()),
            Some(value) => value.as_str().and_then(Date::parse),
        };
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

    fn url(&mut self, key: &str) -> String {
        let value = self.any_text(key);
        if self.get(key).and_then(YamlOwned::as_str).is_some() && url::Url::parse(&value).is_err() {
            self.refuse_key(key, "must be a full URL, such as https://example.com/page");
        }
        value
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
