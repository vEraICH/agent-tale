//! The door's core: the operations for reading, writing and revising tales in a journal on disk,
//! and the rules every way in must keep. A plain library: the program that speaks MCP
//! (`agent-tale-mcp`) calls it, and so can anything else.
//!
//! The rules, from the manifesto (principles 2, 3 and 5):
//!
//! - **Every write names an author with a file.** No anonymous tales, and no inventing an author
//!   by naming one.
//! - **A new tale is dated "now",** and the caller supplies "now": the library has no clock.
//! - **A tale is not rewritten in silence.** A revision needs a reason, and leaves a mark with
//!   who, when, how and why. The original date, the author and the earlier marks never change.
//! - **Equal footing:** the same rules for people and agents.
//! - **The door refuses** a broken tale and one that seems to hold a secret. It writes only
//!   tales, only inside the journal, never through a link, and never overwrites one tale with
//!   another.
//!
//! The door opens a journal as `build` does: a folder with `agent-tale.yaml`, the same settings,
//! the same folders, the same stay-in-the-journal rules. Every operation reads the journal
//! afresh.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::{Path, PathBuf};

use agent_tale_core::journal::{self, Contents, Failure, Opened, Report};
use agent_tale_core::{Answers, Date, Revision, RevisionKind};

mod again;
mod read;
mod write;
mod yaml;

pub use again::Changes;
pub use read::{
    AuthorShown, AuthorSummary, Links, ListFilter, SearchHit, Suggestion, TaleRead, TaleRef,
    TaleSummary,
};
pub use write::{MAX_BODY, MAX_REASON};

/// Why the door said no: a code a caller can test, and a sentence a person can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: Code,
    pub message: String,
}

impl Refusal {
    fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code.as_str())
    }
}

/// The kinds of refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    /// The folder holds no `agent-tale.yaml`.
    NotAJournal,
    /// The journal's settings are broken, or a folder leads outside it.
    JournalProblem,
    /// No tale has that slug.
    NoSuchTale,
    /// The author named has no valid file in the authors folder.
    UnknownAuthor,
    /// The title makes no slug.
    EmptySlug,
    /// A tale with that slug exists.
    SlugTaken,
    /// The body begins with a frontmatter fence: it is a file, not a body.
    BodyIsAFile,
    /// The body is over 200 kB.
    TooLarge,
    /// The tale seems to hold a secret.
    Secret,
    /// A title, description, tag, series name, model or reason holds a line break or another
    /// control character.
    ControlCharacter,
    /// The tale fails the journal's checks.
    Invalid,
    /// A revision has no reason, or one over 300 characters.
    ReasonRequired,
    /// A correction that changes nothing.
    NoChange,
    /// A replacement without a new body.
    BodyRequired,
    /// A withdrawal that also changes the tale.
    WithdrawTakesNoChanges,
    /// The tale is withdrawn.
    Withdrawn,
    /// The file is (or is reached through) a link.
    ThroughALink,
    /// The frontmatter is laid out so that a revision cannot change only what it must.
    CannotEdit,
    /// The disk refused, or what was written did not read back as intended. Nothing changed.
    WriteFailed,
    /// A tale that waits is not what the door would write: it cannot be composed again.
    NotAsComposed,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAJournal => "not-a-journal",
            Self::JournalProblem => "journal-problem",
            Self::NoSuchTale => "no-such-tale",
            Self::UnknownAuthor => "unknown-author",
            Self::EmptySlug => "empty-slug",
            Self::SlugTaken => "slug-taken",
            Self::BodyIsAFile => "body-is-a-file",
            Self::TooLarge => "too-large",
            Self::Secret => "secret",
            Self::ControlCharacter => "control-character",
            Self::Invalid => "invalid",
            Self::ReasonRequired => "reason-required",
            Self::NoChange => "no-change",
            Self::BodyRequired => "body-required",
            Self::WithdrawTakesNoChanges => "withdraw-takes-no-changes",
            Self::Withdrawn => "withdrawn",
            Self::ThroughALink => "through-a-link",
            Self::CannotEdit => "cannot-edit",
            Self::WriteFailed => "write-failed",
            Self::NotAsComposed => "not-as-composed",
        }
    }
}

/// What a write or a revision did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub slug: String,
    /// The file, from the journal's folder: `tales/a-new-tale.md`.
    pub file: String,
    /// "Now", as written: the new tale's date, or the revision's.
    pub date: Date,
    /// Warnings about this tale (a broken wikilink, a merged topic); it was written.
    pub warnings: Vec<String>,
}

/// A tale as the door decided it, not placed anywhere: what [`Done`] would say, and the file's
/// whole text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub done: Done,
    pub text: String,
}

/// A new tale.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTale {
    pub title: String,
    /// Markdown: the text after the frontmatter. Not a file.
    pub body: String,
    /// The author's slug or name, as their file gives it.
    pub author: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub series: Option<String>,
    pub series_order: Option<u32>,
    /// The model the author ran on, when an agent writes.
    pub model: Option<String>,
    pub draft: bool,
    pub answers: Answers,
    /// A cover: a picture already in the journal's `public/`, by its address in the site
    /// (`/images/a.png`). The door never puts a picture there. Needs `cover_alt`.
    pub cover: Option<String>,
    /// What the cover shows, in words: one line. Needs `cover`.
    pub cover_alt: Option<String>,
}

/// A revision: who, what kind, why, and the changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revise {
    pub slug: String,
    /// Who revises: an author with a file. Not always the tale's own author.
    pub by: String,
    pub kind: RevisionKind,
    pub reason: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub body: Option<String>,
    /// A correction or a replacement may set or change the cover: both of these, together.
    pub cover: Option<String>,
    pub cover_alt: Option<String>,
    /// A correction or a replacement may take the cover away. Not with `cover` or `cover_alt`.
    pub remove_cover: bool,
}

impl Revise {
    /// A revision with no changes yet.
    pub fn new(slug: &str, by: &str, kind: RevisionKind, reason: &str) -> Self {
        Self {
            slug: slug.to_owned(),
            by: by.to_owned(),
            kind,
            reason: reason.to_owned(),
            title: None,
            description: None,
            tags: None,
            body: None,
            cover: None,
            cover_alt: None,
            remove_cover: false,
        }
    }
}

/// A journal, through the door.
pub struct Door {
    dir: PathBuf,
    /// Failures to simulate, in tests of write-then-verify.
    #[cfg(test)]
    fault: std::cell::Cell<Option<write::Fault>>,
}

impl Door {
    /// The journal in `dir`. Nothing is read yet: every operation reads the journal afresh.
    pub fn open(dir: &Path) -> Result<Self, Refusal> {
        let door = Self {
            dir: dir.to_path_buf(),
            #[cfg(test)]
            fault: std::cell::Cell::new(None),
        };
        door.journal()?;
        Ok(door)
    }

    /// The journal, opened and read now, with what reading it found.
    fn journal(&self) -> Result<(Opened, Contents, Report), Refusal> {
        let mut report = Report::default();
        let opened = journal::open(&self.dir, None, None, &mut report).map_err(|f| match f {
            Failure::NotAJournal(why) => Refusal::new(Code::NotAJournal, why),
            Failure::Problems(report) => Refusal::new(
                Code::JournalProblem,
                format!(
                    "the journal's settings have problems: {}",
                    report
                        .errors
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            ),
        })?;
        let contents = journal::read(&opened, None, &mut report);
        Ok((opened, contents, report))
    }

    /// The tales, newest first, filtered.
    pub fn list_tales(&self, filter: &ListFilter) -> Result<Vec<TaleSummary>, Refusal> {
        let (_, contents, _) = self.journal()?;
        Ok(read::list(&contents, filter))
    }

    /// One tale: its metadata, its body as markdown, its revisions and its links. A withdrawn
    /// tale's body is not returned.
    pub fn read_tale(&self, slug: &str, drafts: bool) -> Result<TaleRead, Refusal> {
        let (_, contents, _) = self.journal()?;
        read::tale(&contents, slug, drafts)
    }

    /// Tales matching the words of `query`, best first.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, Refusal> {
        let (_, contents, _) = self.journal()?;
        Ok(read::search(&contents, query, limit))
    }

    /// The tales a tale links to, those linking to it, and those related to it.
    pub fn links(&self, slug: &str) -> Result<Links, Refusal> {
        let (_, contents, _) = self.journal()?;
        read::links(&contents, slug)
    }

    /// Tales whose title appears in `text` and that it does not link yet: up to ten.
    pub fn suggest_links(&self, text: &str) -> Result<Vec<Suggestion>, Refusal> {
        let (_, contents, _) = self.journal()?;
        Ok(read::suggest(&contents, text))
    }

    /// The authors, each with the number of their published tales.
    pub fn list_authors(&self) -> Result<Vec<AuthorSummary>, Refusal> {
        let (_, contents, _) = self.journal()?;
        Ok(read::authors(&contents))
    }

    /// Write a new tale, dated `now`, by the rules.
    pub fn write_tale(&self, tale: &NewTale, now: Date) -> Result<Done, Refusal> {
        let (opened, contents, report) = self.journal()?;
        let composed = write::compose_new(&opened, &contents, &report, tale, None, now)?;
        write::place(self, &opened, &composed)?;
        Ok(composed.draft.done)
    }

    /// The file of the tale with this slug, as a path in the journal (`tales/x.md`), if it has
    /// one.
    pub fn file_of(&self, slug: &str) -> Result<Option<String>, Refusal> {
        let (opened, contents, _) = self.journal()?;
        let folder = opened.settings.folders.tales.trim_end_matches('/');
        Ok(contents
            .tales
            .iter()
            .find(|t| t.slug == slug)
            .map(|t| format!("{folder}/{}", t.file)))
    }

    /// The site's address, when the journal's settings give one.
    pub fn site_address(&self) -> Option<String> {
        let (opened, _, _) = self.journal().ok()?;
        opened.settings.address.clone()
    }

    /// The slug of the author called `name` (by slug or name), as a tale would name them: the
    /// same rule as writing.
    pub fn author_slug(&self, name: &str, role: &str) -> Result<String, Refusal> {
        let (_, contents, _) = self.journal()?;
        write::author_rule(&contents, name, role)
    }

    /// The file [`Door::write_tale`] would write, by the same rules; nothing is written.
    pub fn compose_tale(&self, tale: &NewTale, now: Date) -> Result<Draft, Refusal> {
        let (opened, contents, report) = self.journal()?;
        write::compose_new(&opened, &contents, &report, tale, None, now).map(|c| c.draft)
    }

    /// What the door would refuse in a cover and its words, in plain words; nothing is written.
    /// Empty when they are fine.
    pub fn cover_problems(
        &self,
        cover: Option<&str>,
        cover_alt: Option<&str>,
    ) -> Result<Vec<String>, Refusal> {
        let (opened, _, report) = self.journal()?;
        Ok(write::cover_problems(&opened, &report, cover, cover_alt))
    }

    /// Revise a tale, dated `now`, by the rules: its mark is added, nothing else is lost.
    pub fn revise_tale(&self, revise: &Revise, now: Date) -> Result<Done, Refusal> {
        let (opened, contents, report) = self.journal()?;
        let composed = write::compose_revision(&opened, &contents, &report, revise, now)?;
        write::place(self, &opened, &composed)?;
        Ok(composed.draft.done)
    }

    /// The file [`Door::revise_tale`] would write, by the same rules; nothing is written.
    pub fn compose_revision(&self, revise: &Revise, now: Date) -> Result<Draft, Refusal> {
        let (opened, contents, report) = self.journal()?;
        write::compose_revision(&opened, &contents, &report, revise, now).map(|c| c.draft)
    }

    /// A tale that waits, composed again with `changes`: `waiting` is its file as it stands and
    /// `address` the slug it has. This journal is the published one. A new tale keeps its date
    /// and its address; a revision is made again from the published tale, with one mark of the
    /// same kind and date. Refused when composing it with no change does not give `waiting` byte
    /// for byte. Nothing is written.
    ///
    /// For a revision, the caller must know that the published tale is still the one `waiting`
    /// was made from: a change to it that the revision covers cannot be seen from here.
    pub fn compose_again(
        &self,
        address: &str,
        waiting: &str,
        changes: &Changes,
    ) -> Result<Draft, Refusal> {
        let (opened, contents, report) = self.journal()?;
        again::compose(&opened, &contents, &report, address, waiting, changes)
    }
}

/// What a revision leaves, for callers that show it.
pub fn describe_revision(r: &Revision) -> String {
    format!(
        "{} by {} on {}: {}",
        r.kind.as_str(),
        r.by,
        r.date,
        r.reason
    )
}
