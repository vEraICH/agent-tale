//! Writing a new tale, and revising one, by the door's rules. Everything is decided and checked
//! in memory first (`compose_new`, `compose_revision`): what the file is and what it says. Only
//! then is it placed, through a temporary file that is read back before it takes the tale's place.
//! A door that sends the file somewhere else uses the first step alone, so no rule is written
//! twice.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use agent_tale_core::journal::{self, Contents, Opened, Report};
use agent_tale_core::{
    Date, Frontmatter, Revision, RevisionKind, SeriesSet, Tale, TopicSet, body_of, find_secrets,
    parse_tale, slug_from_title,
};

use crate::yaml::{list, quoted};
use crate::{Code, Done, Door, Draft, NewTale, Refusal, Revise};

/// The largest body the door accepts.
pub const MAX_BODY: usize = 200 * 1024;
/// The longest reason a revision may give, in characters (an emoji counts as two).
pub const MAX_REASON: usize = 300;

/// Failures to simulate in tests of write-then-verify.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The temporary file reads back as something else.
    CorruptAfterWrite,
    /// Placing the temporary file over the tale fails.
    FailBeforePlacing,
}

fn refuse(code: Code, message: impl Into<String>) -> Refusal {
    Refusal::new(code, message)
}

// ─── The rules shared by writing and revising ───

/// A body, not a file; and not too large.
fn body_rules(body: &str) -> Result<(), Refusal> {
    if body
        .trim_start_matches([' ', '\t', '\r', '\n'])
        .starts_with("---")
    {
        return Err(refuse(
            Code::BodyIsAFile,
            "the body begins with a frontmatter fence (---): give the tale's text only; the door writes the frontmatter",
        ));
    }
    if body.len() > MAX_BODY {
        return Err(refuse(
            Code::TooLarge,
            format!(
                "the body is {} kB; the door takes at most {} kB",
                body.len().div_ceil(1024),
                MAX_BODY / 1024
            ),
        ));
    }
    Ok(())
}

/// Refuse a file that seems to hold a secret: what kind, and the line. Never the value.
fn secret_rule(text: &str) -> Result<(), Refusal> {
    match find_secrets(text).first() {
        None => Ok(()),
        Some(s) => Err(refuse(
            Code::Secret,
            format!(
                "line {} of the tale looks like {} ({}…, {} characters); the door does not publish secrets",
                s.line, s.kind, s.start, s.length
            ),
        )),
    }
}

/// One line of plain text: no line break, tab or other control character.
fn one_line(field: &str, text: &str) -> Result<(), Refusal> {
    if text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(refuse(
            Code::ControlCharacter,
            format!(
                "the {field} holds a line break or another control character; it must be one line of plain text"
            ),
        ));
    }
    Ok(())
}

/// The fields a tale names in one line each.
fn one_line_fields(
    title: Option<&str>,
    description: Option<&str>,
    tags: Option<&[String]>,
    series: Option<&str>,
    model: Option<&str>,
) -> Result<(), Refusal> {
    if let Some(t) = title {
        one_line("title", t)?;
    }
    if let Some(d) = description {
        one_line("description", d)?;
    }
    for tag in tags.unwrap_or_default() {
        one_line("tag", tag)?;
    }
    if let Some(s) = series {
        one_line("series name", s)?;
    }
    if let Some(m) = model {
        one_line("model", m)?;
    }
    Ok(())
}

/// The cover's two fields, each one line of plain text. Their other rules are the core's: the
/// journal's checks see them in the tale the door writes.
fn cover_lines(cover: Option<&str>, alt: Option<&str>) -> Result<(), Refusal> {
    if let Some(c) = cover {
        one_line("cover", c)?;
    }
    if let Some(a) = alt {
        one_line("cover's words (cover_alt)", a)?;
    }
    Ok(())
}

/// What is wrong with a cover and its words, as the door would refuse them, in plain words: the
/// one-line rule, the core's rules for the two fields, and the core's check that the file is in
/// the journal. Nothing is written. Empty when both are fine (or neither is given).
pub(crate) fn cover_problems(
    opened: &Opened,
    before: &Report,
    cover: Option<&str>,
    alt: Option<&str>,
) -> Vec<String> {
    if cover.is_none() && alt.is_none() {
        return Vec::new();
    }
    let reason = |r: Refusal| {
        r.message
            .trim_start_matches("the tale fails the journal's checks: ")
            .to_owned()
    };
    if let Err(r) = cover_lines(cover, alt) {
        return vec![reason(r)];
    }
    // The core's rules, on a small tale of just the two fields: then its file, in the journal.
    let mut text = String::from("---\ntitle: \"Cover check\"\ndate: 2000-01-01\n");
    if let Some(c) = cover {
        text.push_str(&format!("cover: {}\n", quoted(c)));
    }
    if let Some(a) = alt {
        text.push_str(&format!("coverAlt: {}\n", quoted(a)));
    }
    text.push_str("---\n");
    let file = "agent-tale-door-cover-check.md";
    let candidate = parse_tale(file, &text);
    if let Err(e) = &candidate.frontmatter {
        return describe_error(e).split("; ").map(str::to_owned).collect();
    }
    let mut after = Report::default();
    journal::read(opened, Some(candidate), &mut after);
    after
        .errors
        .iter()
        .filter(|e| !before.errors.contains(e))
        .filter(|e| e.file.as_deref().is_some_and(|f| f.ends_with(file)))
        .map(|e| e.message.clone())
        .collect()
}

/// What a revision does to the cover.
#[derive(Clone, Copy)]
enum CoverEdit<'a> {
    /// Set it, or change it: both fields.
    Set(&'a str, &'a str),
    /// Take it away: both fields go.
    Remove,
}

/// The author must have a valid file. Gives their slug.
pub(crate) fn author_rule(contents: &Contents, name: &str, role: &str) -> Result<String, Refusal> {
    contents
        .authors
        .find(name)
        .map(|a| a.slug.clone())
        .ok_or_else(|| {
            refuse(
                Code::UnknownAuthor,
                format!(
                    "{role} {name:?} has no valid file in the authors folder; every tale, and every revision, names an author who exists"
                ),
            )
        })
}

/// Run the journal's checks with `candidate` in place, in memory. An error the candidate causes
/// refuses it; its new warnings come back.
fn check_rule(
    opened: &Opened,
    contents: &Contents,
    before: &Report,
    candidate: Tale,
) -> Result<Vec<String>, Refusal> {
    let mut after = Report::default();
    let with = journal::read(opened, Some(candidate), &mut after);
    let errors: Vec<String> = after
        .errors
        .iter()
        .filter(|e| !before.errors.contains(e))
        .map(ToString::to_string)
        .collect();
    if !errors.is_empty() {
        return Err(refuse(
            Code::Invalid,
            format!("the tale fails the journal's checks: {}", errors.join("; ")),
        ));
    }
    let mut warnings: Vec<String> = after
        .warnings
        .iter()
        .filter(|w| !before.warnings.contains(w))
        .map(ToString::to_string)
        .collect();
    // Topics that merge and series parts that tie, as build reports them.
    let notes = |c: &Contents| -> BTreeSet<String> {
        let topics = TopicSet::collect(&c.tales, &c.graph);
        let series = SeriesSet::collect(&c.tales, &c.graph);
        topics
            .merges()
            .iter()
            .map(|m| m.describe())
            .chain(series.ties().iter().map(|t| t.describe()))
            .collect()
    };
    let old = notes(contents);
    warnings.extend(notes(&with).into_iter().filter(|n| !old.contains(n)));
    Ok(warnings)
}

// ─── A new tale ───

/// A tale decided and checked, and where on this disk it goes.
pub(crate) struct Composed {
    pub draft: Draft,
    target: PathBuf,
    /// It takes the place of the tale that is there; else nothing may be there.
    replace: bool,
}

/// A new tale's file. `address` is the slug it has already, when it is composed again: its title
/// may have changed, and its address does not.
pub(crate) fn compose_new(
    opened: &Opened,
    contents: &Contents,
    before: &Report,
    tale: &NewTale,
    address: Option<&str>,
    now: Date,
) -> Result<Composed, Refusal> {
    let author = author_rule(contents, &tale.author, "the author")?;
    one_line_fields(
        Some(&tale.title),
        tale.description.as_deref(),
        Some(&tale.tags),
        tale.series.as_deref(),
        tale.model.as_deref(),
    )?;
    cover_lines(tale.cover.as_deref(), tale.cover_alt.as_deref())?;
    let from_title = slug_from_title(&tale.title).ok_or_else(|| {
        refuse(
            Code::EmptySlug,
            "the title makes no slug: it needs at least one letter or digit",
        )
    })?;
    let slug = address.map_or(from_title, str::to_owned);
    let file = format!("{slug}.md");
    let target = opened.tales.join(&file);
    let taken =
        contents.tales.iter().any(|t| t.slug == slug) || fs::symlink_metadata(&target).is_ok();
    if taken {
        return Err(refuse(
            Code::SlugTaken,
            format!(
                "a tale with the slug {slug:?} exists; the door never overwrites one tale with another (choose another title, or revise that tale)"
            ),
        ));
    }
    body_rules(&tale.body)?;
    let text = compose(tale, &author, now);
    secret_rule(&text)?;
    let candidate = parse_tale(&file, &text);
    let warnings = check_rule(opened, contents, before, candidate)?;
    Ok(Composed {
        draft: Draft {
            done: Done {
                slug,
                file: format!("{}/{file}", opened.settings.folders.tales),
                date: now,
                warnings,
            },
            text,
        },
        target,
        replace: false,
    })
}

/// A new tale's file: the frontmatter in a fixed order, then the body.
fn compose(tale: &NewTale, author: &str, now: Date) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", quoted(&tale.title)));
    if let Some(d) = &tale.description {
        out.push_str(&format!("description: {}\n", quoted(d)));
    }
    if let Some(c) = &tale.cover {
        out.push_str(&format!("cover: {}\n", quoted(c)));
    }
    if let Some(a) = &tale.cover_alt {
        out.push_str(&format!("coverAlt: {}\n", quoted(a)));
    }
    out.push_str(&format!("date: {now}\n"));
    out.push_str(&format!("author: {}\n", quoted(author)));
    if let Some(m) = &tale.model {
        out.push_str(&format!("model: {}\n", quoted(m)));
    }
    if !tale.tags.is_empty() {
        out.push_str(&format!("tags: {}\n", list(&tale.tags)));
    }
    if let Some(s) = &tale.series {
        out.push_str(&format!("series: {}\n", quoted(s)));
    }
    if let Some(n) = tale.series_order {
        out.push_str(&format!("seriesOrder: {n}\n"));
    }
    if tale.draft {
        out.push_str("draft: true\n");
    }
    out.push_str(&format!("answers: {}\n", tale.answers.as_str()));
    out.push_str("---\n");
    let body = tale.body.replace("\r\n", "\n");
    out.push_str(&body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    out
}

// ─── A revision ───

/// A revised tale's file.
pub(crate) fn compose_revision(
    opened: &Opened,
    contents: &Contents,
    before: &Report,
    r: &Revise,
    now: Date,
) -> Result<Composed, Refusal> {
    let (tale, fm) = contents
        .tales
        .iter()
        .find_map(|t| {
            let fm = t.frontmatter.as_ref().ok()?;
            contents
                .graph
                .node(&t.slug)
                .filter(|n| n.file_path == t.file)?;
            (t.slug == r.slug).then_some((t, fm))
        })
        .ok_or_else(|| {
            refuse(
                Code::NoSuchTale,
                format!("there is no valid tale with the slug {:?}", r.slug),
            )
        })?;
    if let Some(w) = fm.withdrawn() {
        return Err(refuse(
            Code::Withdrawn,
            format!(
                "{:?} was withdrawn by {} on {} ({}); a withdrawn tale is not revised again",
                r.slug, w.by, w.date, w.reason
            ),
        ));
    }
    let by = author_rule(contents, &r.by, "the reviser")?;
    one_line_fields(
        r.title.as_deref(),
        r.description.as_deref(),
        r.tags.as_deref(),
        None,
        None,
    )?;
    cover_lines(r.cover.as_deref(), r.cover_alt.as_deref())?;
    let reason = r.reason.trim();
    one_line("reason", reason)?;
    if reason.is_empty() || reason.encode_utf16().count() > MAX_REASON {
        return Err(refuse(
            Code::ReasonRequired,
            format!(
                "a revision says why, in 1 to {MAX_REASON} characters: a tale is not rewritten in silence"
            ),
        ));
    }

    // What actually changes.
    let old_body = body_of(&tale.raw);
    let same_body = |b: &str| b.replace("\r\n", "\n") == old_body.replace("\r\n", "\n");
    let title = r.title.as_ref().filter(|t| **t != fm.title);
    let description = r
        .description
        .as_ref()
        .filter(|d| fm.description.as_ref() != Some(*d));
    let tags = r.tags.as_ref().filter(|t| **t != fm.tags);
    let body = r.body.as_ref().filter(|b| !same_body(b));
    // The cover: left as it is when nothing is said; set or changed with both fields; taken away.
    let cover_given = r.cover.is_some() || r.cover_alt.is_some() || r.remove_cover;
    if r.remove_cover && (r.cover.is_some() || r.cover_alt.is_some()) {
        return Err(refuse(
            Code::Invalid,
            "remove_cover takes the cover away, so it comes without cover or cover_alt",
        ));
    }
    let cover: Option<CoverEdit> = if r.remove_cover {
        fm.cover.is_some().then_some(CoverEdit::Remove)
    } else if r.cover.is_some() || r.cover_alt.is_some() {
        // Both, or the core says which is missing.
        cover_rule(fm, r.cover.as_deref(), r.cover_alt.as_deref())?;
        match (r.cover.as_deref(), r.cover_alt.as_deref()) {
            (Some(c), Some(a))
                if fm.cover.as_deref() != Some(c) || fm.cover_alt.as_deref() != Some(a) =>
            {
                Some(CoverEdit::Set(c, a))
            }
            _ => None,
        }
    } else {
        None
    };
    let given = r.title.is_some()
        || r.description.is_some()
        || r.tags.is_some()
        || r.body.is_some()
        || cover_given;
    match r.kind {
        RevisionKind::Withdraw if given => {
            return Err(refuse(
                Code::WithdrawTakesNoChanges,
                "a withdrawal changes nothing: the tale's text stays in the file, and is no longer shown",
            ));
        }
        RevisionKind::Replace if r.body.is_none() => {
            return Err(refuse(
                Code::BodyRequired,
                "a replacement needs the new body",
            ));
        }
        RevisionKind::Replace if body.is_none() => {
            return Err(refuse(
                Code::NoChange,
                "the new body is the same as the old one",
            ));
        }
        RevisionKind::Correct
            if title.is_none()
                && description.is_none()
                && tags.is_none()
                && body.is_none()
                && cover.is_none() =>
        {
            return Err(refuse(
                Code::NoChange,
                "a correction changes at least one of the title, description, tags, body or cover; these are the same",
            ));
        }
        _ => {}
    }
    if let Some(b) = body {
        body_rules(b)?;
    }
    values_rule(fm, title, description, tags)?;

    // The file, edited line by line, and what it must read as.
    let mark = Revision {
        date: now,
        by: by.clone(),
        kind: r.kind,
        reason: reason.to_owned(),
    };
    let text = edit(
        &tale.raw,
        fm,
        Changes {
            title,
            description,
            tags,
            body,
            cover,
        },
        &mark,
        now,
    )?;
    let mut expected = fm.clone();
    if let Some(t) = title {
        expected.title.clone_from(t);
    }
    if let Some(d) = description {
        expected.description = Some(d.clone());
    }
    if let Some(t) = tags {
        expected.tags.clone_from(t);
    }
    match cover {
        Some(CoverEdit::Set(c, a)) => {
            expected.cover = Some(c.to_owned());
            expected.cover_alt = Some(a.to_owned());
        }
        Some(CoverEdit::Remove) => {
            expected.cover = None;
            expected.cover_alt = None;
        }
        None => {}
    }
    expected.updated = Some(now);
    expected.revisions.push(mark);
    let expected_body = match body {
        Some(b) => with_endings(b, endings(&tale.raw)),
        None => old_body.to_owned(),
    };
    let reads_as_intended = |back: &str| -> bool {
        let t = parse_tale(&tale.file, back);
        t.frontmatter.as_ref().ok() == Some(&expected) && body_of(back) == expected_body
    };
    if !reads_as_intended(&text) {
        return Err(refuse(
            Code::CannotEdit,
            "the tale's frontmatter is laid out so that the door cannot change only what it must (a flow mapping, a repeated key, or a fence it does not know); nothing was written",
        ));
    }
    secret_rule(&text)?;
    let warnings = check_rule(opened, contents, before, parse_tale(&tale.file, &text))?;
    Ok(Composed {
        draft: Draft {
            done: Done {
                slug: tale.slug.clone(),
                file: format!("{}/{}", opened.settings.folders.tales, tale.file),
                date: now,
                warnings,
            },
            text,
        },
        target: opened.tales.join(&tale.file),
        replace: true,
    })
}

/// A cover a revision sets must pass the frontmatter's own rules, as a new tale's does: checked
/// with the core on a small frontmatter of the two fields as given.
fn cover_rule(fm: &Frontmatter, cover: Option<&str>, alt: Option<&str>) -> Result<(), Refusal> {
    let mut text = format!("---\ntitle: {}\ndate: {}\n", quoted(&fm.title), fm.date);
    if let Some(c) = cover {
        text.push_str(&format!("cover: {}\n", quoted(c)));
    }
    if let Some(a) = alt {
        text.push_str(&format!("coverAlt: {}\n", quoted(a)));
    }
    text.push_str("---\n");
    match parse_tale("check.md", &text).frontmatter {
        Ok(_) => Ok(()),
        Err(e) => Err(refuse(
            Code::Invalid,
            format!(
                "the tale fails the journal's checks: {}",
                describe_error(&e)
            ),
        )),
    }
}

/// The values a revision sets must pass the frontmatter's own rules: checked with the core, on a
/// small frontmatter of just them, so a bad value is refused as such and not taken for a layout
/// the door cannot edit.
fn values_rule(
    fm: &Frontmatter,
    title: Option<&String>,
    description: Option<&String>,
    tags: Option<&Vec<String>>,
) -> Result<(), Refusal> {
    let mut text = format!(
        "---\ntitle: {}\ndate: {}\n",
        quoted(title.unwrap_or(&fm.title)),
        fm.date
    );
    if let Some(d) = description {
        text.push_str(&format!("description: {}\n", quoted(d)));
    }
    if let Some(t) = tags {
        text.push_str(&format!("tags: {}\n", list(t)));
    }
    text.push_str("---\n");
    match parse_tale("check.md", &text).frontmatter {
        Ok(_) => Ok(()),
        Err(e) => Err(refuse(
            Code::Invalid,
            format!(
                "the tale fails the journal's checks: {}",
                describe_error(&e)
            ),
        )),
    }
}

fn describe_error(e: &agent_tale_core::FrontmatterError) -> String {
    match e {
        agent_tale_core::FrontmatterError::Unreadable(why) => why.clone(),
        agent_tale_core::FrontmatterError::Invalid { issues, .. } => issues
            .iter()
            .map(agent_tale_core::Issue::describe)
            .collect::<Vec<_>>()
            .join("; "),
    }
}

/// The line ending a file uses: the one after its opening fence.
fn endings(raw: &str) -> &'static str {
    if raw.starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn with_endings(text: &str, eol: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let text = if text.ends_with('\n') {
        text
    } else {
        format!("{text}\n")
    };
    if eol == "\n" {
        text
    } else {
        text.replace('\n', eol)
    }
}

/// Where the frontmatter is: the end of the opening fence line, the start of the closing fence
/// line, and the end of it. Only the plain layout: `---` alone on the first line and on the
/// closing one.
fn fences(raw: &str) -> Option<(usize, usize, usize)> {
    let eol = endings(raw);
    let open_end = format!("---{eol}");
    if !raw.starts_with(&open_end) {
        return None;
    }
    let start = open_end.len();
    // gray-matter closes at the first "\n---", as the core reads it.
    let at = raw[start - 1..].find("\n---")? + start - 1 + 1;
    let rest = &raw[at + 3..];
    let close_end = if rest.is_empty() {
        at + 3
    } else if rest.starts_with(eol) {
        at + 3 + eol.len()
    } else {
        return None;
    };
    Some((start, at, close_end))
}

/// A top-level key's line: `key: …` at the start of a line.
fn key_of(line: &str) -> Option<String> {
    let first = line.chars().next()?;
    if first.is_whitespace() || matches!(first, '#' | '-' | '[' | '{' | '"' | '\'' | '?') {
        return None;
    }
    let (key, rest) = line.split_once(':')?;
    if !(rest.is_empty() || rest.starts_with([' ', '\t', '\r', '\n'])) {
        return None;
    }
    Some(key.trim().to_owned())
}

/// Each top-level key, and the lines it holds: from its line to before the next key, or a
/// comment at the start of a line, with trailing blank lines left out.
fn entries(lines: &[&str]) -> Vec<(String, usize, usize)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(key) = key_of(lines[i]) else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < lines.len() && key_of(lines[j]).is_none() && !lines[j].starts_with('#') {
            j += 1;
        }
        let mut end = j;
        while end > i + 1 && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        found.push((key, i, end));
        i = j;
    }
    found
}

/// What a revision changes, each only when it changes.
struct Changes<'a> {
    title: Option<&'a String>,
    description: Option<&'a String>,
    tags: Option<&'a Vec<String>>,
    body: Option<&'a String>,
    cover: Option<CoverEdit<'a>>,
}

/// The tale's text with only what the revision changes: the keys it sets or takes away, `updated`,
/// the new mark at the end of `revisions`, and the body. Every other line, and the fences, stay as
/// they were.
fn edit(
    raw: &str,
    fm: &Frontmatter,
    changes: Changes,
    mark: &Revision,
    now: Date,
) -> Result<String, Refusal> {
    let Changes {
        title,
        description,
        tags,
        body,
        cover,
    } = changes;
    let cannot = || {
        refuse(
            Code::CannotEdit,
            "the tale's frontmatter is not between two `---` lines at the top, so the door cannot change it line by line; nothing was written",
        )
    };
    let (start, close, end) = fences(raw).ok_or_else(cannot)?;
    let eol = endings(raw);
    let mut lines: Vec<String> = raw[start..close]
        .split_inclusive('\n')
        .map(str::to_owned)
        .collect();
    let set = |lines: &mut Vec<String>, key: &str, value: &str| {
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let line = format!("{key}: {value}{eol}");
        match entries(&refs).into_iter().find(|(k, _, _)| k == key) {
            Some((_, i, j)) => {
                lines.splice(i..j, [line]);
            }
            None => lines.push(line),
        }
    };
    if let Some(t) = title {
        set(&mut lines, "title", &quoted(t));
    }
    if let Some(d) = description {
        set(&mut lines, "description", &quoted(d));
    }
    if let Some(t) = tags {
        set(&mut lines, "tags", &list(t));
    }
    match cover {
        Some(CoverEdit::Set(c, a)) => {
            set(&mut lines, "cover", &quoted(c));
            set(&mut lines, "coverAlt", &quoted(a));
        }
        Some(CoverEdit::Remove) => {
            for key in ["cover", "coverAlt"] {
                let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
                if let Some((_, i, j)) = entries(&refs).into_iter().find(|(k, _, _)| k == key) {
                    lines.drain(i..j);
                }
            }
        }
        None => {}
    }
    set(&mut lines, "updated", &now.to_string());

    // The new mark, at the end of `revisions`.
    let item = |indent: &str, r: &Revision| -> Vec<String> {
        vec![
            format!("{indent}- date: {}{eol}", r.date),
            format!("{indent}  by: {}{eol}", quoted(&r.by)),
            format!("{indent}  kind: {}{eol}", r.kind.as_str()),
            format!("{indent}  reason: {}{eol}", quoted(&r.reason)),
        ]
    };
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    match entries(&refs)
        .into_iter()
        .find(|(k, _, _)| k == "revisions")
    {
        None => {
            lines.push(format!("revisions:{eol}"));
            lines.extend(item("  ", mark));
        }
        Some((_, i, j)) => {
            let inline = lines[i]
                .split_once(':')
                .map(|(_, v)| v.trim())
                .unwrap_or_default();
            if inline.is_empty() {
                // A block list: the new item at its end, as indented as the first one.
                let indent: String = lines[i + 1..j]
                    .iter()
                    .find(|l| l.trim_start().starts_with('-'))
                    .map(|l| l[..l.len() - l.trim_start().len()].to_owned())
                    .unwrap_or_else(|| "  ".to_owned());
                lines.splice(j..j, item(&indent, mark));
            } else {
                // A list written on one line: written again as a block, old marks first.
                let mut block = vec![format!("revisions:{eol}")];
                for r in fm.revisions.iter().chain([mark]) {
                    block.extend(item("  ", r));
                }
                lines.splice(i..j, block);
            }
        }
    }

    let head = format!("{}{}{}", &raw[..start], lines.concat(), &raw[close..end]);
    let body = match body {
        Some(b) => with_endings(b, eol),
        None => raw[end..].to_owned(),
    };
    Ok(format!("{head}{body}"))
}

// ─── Writing to disk ───

/// Put a composed tale on disk: write a temporary file beside it, read it back, check it, then
/// move it into place (for a new tale, only if nothing is there). Any failure leaves the original
/// as it was and removes the temporary file. Never through a link, and only inside the tales
/// folder.
pub(crate) fn place(door: &Door, opened: &Opened, composed: &Composed) -> Result<(), Refusal> {
    let Composed {
        draft,
        target,
        replace,
    } = composed;
    let (text, replace) = (draft.text.as_str(), *replace);
    let failed = |what: &str, e: &dyn std::fmt::Display| {
        refuse(
            Code::WriteFailed,
            format!("{what}: {e}; nothing was changed"),
        )
    };
    let link = || {
        refuse(
            Code::ThroughALink,
            "the tale's file, or its folder, is a link; the door does not write through links",
        )
    };
    if !opened.tales.exists() {
        fs::create_dir_all(&opened.tales).map_err(|e| failed("the tales folder", &e))?;
    }
    let tales_real = opened
        .tales
        .canonicalize()
        .map_err(|e| failed("the tales folder", &e))?;
    if !tales_real.starts_with(&opened.root) {
        return Err(link());
    }
    let dir = target.parent().ok_or_else(link)?;
    let dir_real = dir.canonicalize().map_err(|e| failed("the folder", &e))?;
    if !dir_real.starts_with(&tales_real) {
        return Err(link());
    }
    if fs::symlink_metadata(target).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(link());
    }
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.agent-tale-tmp", std::process::id()));
    let clean = || {
        let _ = fs::remove_file(&temp);
    };
    let _ = fs::remove_file(&temp);
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut f| {
            io::Write::write_all(&mut f, text.as_bytes()).and_then(|()| f.sync_all())
        });
    if let Err(e) = written {
        clean();
        return Err(failed("the temporary file", &e));
    }
    #[cfg(test)]
    if door.fault.get() == Some(Fault::CorruptAfterWrite) {
        let _ = fs::write(&temp, "---\ntitle: something else\n---\n");
    }
    #[cfg(not(test))]
    let _ = door;
    let back = fs::read(&temp).map(|b| String::from_utf8_lossy(&b).into_owned());
    // What the text must read as was checked when it was composed: here it must be that text.
    let good = back.as_deref().is_ok_and(|b| b == text);
    if !good {
        clean();
        return Err(refuse(
            Code::WriteFailed,
            "what was written did not read back as intended; nothing was changed",
        ));
    }
    #[cfg(test)]
    if door.fault.get() == Some(Fault::FailBeforePlacing) {
        clean();
        return Err(failed("moving the tale into place", &"a simulated failure"));
    }
    let moved = if replace {
        fs::rename(&temp, target)
    } else {
        // A hard link fails if anything is at the target: no tale is overwritten, even in a race.
        match fs::hard_link(&temp, target) {
            Ok(()) => fs::remove_file(&temp),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                clean();
                return Err(refuse(
                    Code::SlugTaken,
                    "a tale appeared at that address while it was being written; the door never overwrites one tale with another",
                ));
            }
            Err(_) if fs::symlink_metadata(target).is_err() => fs::rename(&temp, target),
            Err(e) => Err(e),
        }
    };
    if let Err(e) = moved {
        clean();
        return Err(failed("moving the tale into place", &e));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_tale_core::Answers;
    use std::path::Path;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn journal(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-door-unit-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("tales")).unwrap_or_else(|e| panic!("{e}"));
        fs::create_dir_all(dir.join("authors")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("agent-tale.yaml"), "title: J\n").unwrap_or_else(|e| panic!("{e}"));
        fs::write(
            dir.join("authors/ann.md"),
            "---\nname: Ann\nkind: human\n---\n",
        )
        .unwrap_or_else(|e| panic!("{e}"));
        fs::write(
            dir.join("tales/a.md"),
            "---\ntitle: A\ndate: 2026-04-01\nauthor: ann\n---\nFirst.\n",
        )
        .unwrap_or_else(|e| panic!("{e}"));
        Temp(dir)
    }

    fn now() -> Date {
        Date::parse("2026-12-19T10:00:00Z").unwrap_or_else(|| unreachable!())
    }

    fn temps(dir: &Path) -> Vec<String> {
        fs::read_dir(dir.join("tales"))
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.contains("agent-tale-tmp"))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn a_failure_after_writing_leaves_the_tale_and_no_temporary_file() {
        for fault in [Fault::CorruptAfterWrite, Fault::FailBeforePlacing] {
            let j = journal(&format!("{fault:?}"));
            let door = Door::open(&j.0).unwrap_or_else(|e| panic!("{e}"));
            let original = fs::read(j.0.join("tales/a.md")).unwrap_or_default();
            door.fault.set(Some(fault));
            let mut r = Revise::new("a", "ann", RevisionKind::Correct, "A typo.");
            r.body = Some("Fixed.\n".into());
            let e = door
                .revise_tale(&r, now())
                .err()
                .unwrap_or_else(|| unreachable!());
            assert_eq!(e.code, Code::WriteFailed, "{fault:?}");
            assert_eq!(
                fs::read(j.0.join("tales/a.md")).unwrap_or_default(),
                original
            );
            assert!(temps(&j.0).is_empty(), "{fault:?}: {:?}", temps(&j.0));
            // A new tale too: nothing at its address afterwards.
            let new = NewTale {
                title: "B".into(),
                body: "Second.\n".into(),
                author: "ann".into(),
                ..NewTale::default()
            };
            assert_eq!(
                door.write_tale(&new, now()).err().map(|e| e.code),
                Some(Code::WriteFailed)
            );
            assert!(!j.0.join("tales/b.md").exists());
            assert!(temps(&j.0).is_empty());
            // With no fault, the same revision goes through.
            door.fault.set(None);
            assert!(door.revise_tale(&r, now()).is_ok());
        }
    }

    #[test]
    fn the_fences_and_the_keys_are_found() {
        assert_eq!(fences("---\na: 1\n---\nbody"), Some((4, 9, 13)));
        assert_eq!(fences("---\r\na: 1\r\n---\r\nbody"), Some((5, 11, 16)));
        assert_eq!(fences("---yaml\na: 1\n---\n"), None);
        assert_eq!(fences("---\na: 1\n--- more\n"), None);
        let lines = [
            "title: x\n",
            "# a note\n",
            "tags:\n",
            "  - a\n",
            "\n",
            "date: y\n",
        ];
        assert_eq!(
            entries(&lines),
            [
                ("title".to_owned(), 0, 1),
                ("tags".to_owned(), 2, 4),
                ("date".to_owned(), 5, 6)
            ]
        );
        assert_eq!(key_of("\"quoted\": x\n"), None);
        assert_eq!(key_of("http://x\n"), None);
    }

    #[test]
    fn answers_are_written_as_given() {
        let t = NewTale {
            title: "T".into(),
            body: "B".into(),
            author: "ann".into(),
            answers: Answers::Open,
            ..NewTale::default()
        };
        assert!(compose(&t, "ann", now()).contains("answers: open\n"));
    }
}
