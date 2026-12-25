//! A tale that waits to be taken in, composed again with some of it changed (rust-07d2). The
//! journal given is the published one; the waiting file says what was asked for when it was
//! first composed, and that is read back out of it, so that the same two steps of `write` decide
//! the new file.

use agent_tale_core::journal::{Contents, Opened, Report};
use agent_tale_core::{Answers, Frontmatter, Revision, RevisionKind, body_of, parse_tale};

use crate::write::{compose_new, compose_revision};
use crate::{Code, Draft, NewTale, Refusal, Revise};

/// What to change in a waiting tale. What is `None` is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub body: Option<String>,
    pub cover: Option<String>,
    pub cover_alt: Option<String>,
    /// Take the cover away. Not with `cover` or `cover_alt`.
    pub remove_cover: bool,
    /// A new tale only, these five.
    pub series: Option<String>,
    pub series_order: Option<u32>,
    pub model: Option<String>,
    pub draft: Option<bool>,
    pub answers: Option<Answers>,
    /// A revision only.
    pub reason: Option<String>,
}

fn not_as_composed() -> Refusal {
    Refusal::new(
        Code::NotAsComposed,
        "what waits is not what the door would write now: somebody changed it by hand, or the published tale has moved on. It is left as it is, to be finished on GitHub",
    )
}

/// What was asked for, read back out of a waiting file.
enum Asked {
    New(NewTale),
    Revision(Revise),
}

pub(crate) fn compose(
    opened: &Opened,
    contents: &Contents,
    before: &Report,
    address: &str,
    waiting: &str,
    changes: &Changes,
) -> Result<Draft, Refusal> {
    let tale = parse_tale(&format!("{address}.md"), waiting);
    let fm = tale.frontmatter.map_err(|_| not_as_composed())?;
    // A revision leaves a mark, a new tale none.
    let mark = fm.revisions.last().cloned();
    let asked = match &mark {
        None => Asked::New(new_as_asked(&fm, waiting)?),
        Some(mark) => Asked::Revision(revision_as_asked(contents, address, &fm, mark, waiting)?),
    };
    let date = mark.as_ref().map_or(fm.date, |m| m.date);
    let make = |asked: &Asked| match asked {
        Asked::New(t) => compose_new(opened, contents, before, t, Some(address), date),
        Asked::Revision(r) => compose_revision(opened, contents, before, r, date),
    };
    // First with no change at all: if that is not the file that waits, it is left alone.
    let unchanged = make(&asked).map_err(|_| not_as_composed())?.draft;
    if unchanged.text != waiting {
        return Err(not_as_composed());
    }
    let changed = make(&apply(asked, &fm, changes)?)?.draft;
    if changed.text == waiting {
        return Err(Refusal::new(
            Code::NoChange,
            "nothing would change: give what is to be different",
        ));
    }
    Ok(changed)
}

fn new_as_asked(fm: &Frontmatter, waiting: &str) -> Result<NewTale, Refusal> {
    Ok(NewTale {
        title: fm.title.clone(),
        body: body_of(waiting).to_owned(),
        author: fm.author.clone().ok_or_else(not_as_composed)?,
        description: fm.description.clone(),
        tags: fm.tags.clone(),
        series: fm.series.clone(),
        series_order: fm.series_order,
        model: fm.model.clone(),
        draft: fm.draft,
        answers: fm.answers,
        cover: fm.cover.clone(),
        cover_alt: fm.cover_alt.clone(),
    })
}

/// The revision that, made of the published tale, gives the waiting one: what differs between
/// the two, under the waiting file's last mark.
fn revision_as_asked(
    contents: &Contents,
    address: &str,
    fm: &Frontmatter,
    mark: &Revision,
    waiting: &str,
) -> Result<Revise, Refusal> {
    let (published, was) = contents
        .tales
        .iter()
        .filter(|t| t.slug == address)
        .find_map(|t| Some((t, t.frontmatter.as_ref().ok()?)))
        .ok_or_else(not_as_composed)?;
    let mut r = Revise::new(address, &mark.by, mark.kind, &mark.reason);
    if mark.kind == RevisionKind::Withdraw {
        return Ok(r);
    }
    r.title = (fm.title != was.title).then(|| fm.title.clone());
    if fm.description != was.description {
        r.description.clone_from(&fm.description);
    }
    r.tags = (fm.tags != was.tags).then(|| fm.tags.clone());
    let plain = |text: &str| text.replace("\r\n", "\n");
    let body = body_of(waiting);
    // A replacement always carries its body; a correction only one that differs.
    r.body = (mark.kind == RevisionKind::Replace || plain(body) != plain(body_of(&published.raw)))
        .then(|| body.to_owned());
    if (&fm.cover, &fm.cover_alt) != (&was.cover, &was.cover_alt) {
        match (&fm.cover, &fm.cover_alt) {
            (None, None) => r.remove_cover = true,
            (cover, alt) => {
                r.cover.clone_from(cover);
                r.cover_alt.clone_from(alt);
            }
        }
    }
    Ok(r)
}

/// `asked` with `changes` over it. `fm` is the waiting tale's: its cover stands for the half of
/// a cover that is not given.
fn apply(asked: Asked, fm: &Frontmatter, changes: &Changes) -> Result<Asked, Refusal> {
    let c = changes.clone();
    if c.remove_cover && (c.cover.is_some() || c.cover_alt.is_some()) {
        return Err(Refusal::new(
            Code::Invalid,
            "remove_cover takes the cover away, so it comes without cover or cover_alt",
        ));
    }
    let cover = (c.cover.is_some() || c.cover_alt.is_some()).then(|| {
        (
            c.cover.clone().or_else(|| fm.cover.clone()),
            c.cover_alt.clone().or_else(|| fm.cover_alt.clone()),
        )
    });
    Ok(match asked {
        Asked::New(mut t) => {
            if c.reason.is_some() {
                return Err(Refusal::new(
                    Code::Invalid,
                    "a new tale has no reason: a reason is for a revision",
                ));
            }
            t.title = c.title.unwrap_or(t.title);
            t.body = c.body.unwrap_or(t.body);
            t.description = c.description.or(t.description);
            t.tags = c.tags.unwrap_or(t.tags);
            t.series = c.series.or(t.series);
            t.series_order = c.series_order.or(t.series_order);
            t.model = c.model.or(t.model);
            t.draft = c.draft.unwrap_or(t.draft);
            t.answers = c.answers.unwrap_or(t.answers);
            if let Some((picture, alt)) = cover {
                (t.cover, t.cover_alt) = (picture, alt);
            }
            if c.remove_cover {
                (t.cover, t.cover_alt) = (None, None);
            }
            Asked::New(t)
        }
        Asked::Revision(mut r) => {
            if c.series.is_some()
                || c.series_order.is_some()
                || c.model.is_some()
                || c.draft.is_some()
                || c.answers.is_some()
            {
                return Err(Refusal::new(
                    Code::Invalid,
                    "a revision changes only the title, description, tags, text and cover; series, part, model, draft and answers are a new tale's",
                ));
            }
            r.title = c.title.or(r.title);
            r.description = c.description.or(r.description);
            r.tags = c.tags.or(r.tags);
            r.body = c.body.or(r.body);
            r.reason = c.reason.unwrap_or(r.reason);
            if let Some((picture, alt)) = cover {
                (r.cover, r.cover_alt, r.remove_cover) = (picture, alt, false);
            }
            if c.remove_cover {
                (r.cover, r.cover_alt, r.remove_cover) = (None, None, true);
            }
            Asked::Revision(r)
        }
    })
}
