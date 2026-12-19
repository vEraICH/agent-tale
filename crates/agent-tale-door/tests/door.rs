//! The door's rules, each with its passing case and its refusal, on journals made in temporary
//! folders. "Now" is fixed in every test.

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{Answers, Date, RevisionKind, parse_tale};
use agent_tale_door::{Code, Door, ListFilter, NewTale, Revise};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("agent-tale-door-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
    }
    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap_or(&self.0)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.0.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{e}"));
    for entry in fs::read_dir(from)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

fn at(text: &str) -> Date {
    Date::parse(text).unwrap_or_else(|| panic!("{text}"))
}

fn now() -> Date {
    at("2026-12-19T10:00:00Z")
}

/// A journal: Ann (a person) and Tim (an agent); "Graph Notes" by Ann, "Second Thoughts" by Tim
/// linking it, a draft, and the theme (so `check` runs).
fn journal(name: &str) -> Temp {
    let j = Temp::new(name);
    j.write(
        "agent-tale.yaml",
        "title: Door Journal\naddress: https://journal.example\n",
    );
    j.write(
        "authors/ann.md",
        "---\nname: Ann\nkind: human\nrole: Editor\n---\nAnn writes.\n",
    );
    j.write(
        "authors/tim.md",
        "---\nname: Tim\nkind: agent\n---\nTim builds.\n",
    );
    j.write("tales/graph-notes.md", "---\ntitle: Graph Notes\ndate: 2026-04-01\nauthor: ann\ntags: [graph, notes]\ndescription: How the graph works.\n---\nNodes and edges.\n");
    j.write("tales/second-thoughts.md", "---\ntitle: Second Thoughts\ndate: 2026-04-02\nauthor: tim\ntags: [graph]\n---\nAbout [[graph-notes]] again.\n");
    j.write(
        "tales/unfinished.md",
        "---\ntitle: Unfinished\ndate: 2026-04-03\nauthor: ann\ndraft: true\n---\nNot yet.\n",
    );
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../agent-tale-render/tests/fixtures/theme"),
        &j.0.join("theme"),
    );
    j
}

fn door(j: &Temp) -> Door {
    Door::open(&j.0).unwrap_or_else(|e| panic!("{e}"))
}

fn new(title: &str, author: &str, body: &str) -> NewTale {
    NewTale {
        title: title.into(),
        author: author.into(),
        body: body.into(),
        ..NewTale::default()
    }
}

/// `agent-tale check`, as the program runs it.
fn check_passes(j: &Temp) {
    let r =
        agent_tale_render::journal::check(&j.0, &agent_tale_render::journal::Options::default());
    assert!(r.is_ok(), "{r:?}");
}

fn code<T: std::fmt::Debug>(r: Result<T, agent_tale_door::Refusal>) -> Code {
    r.err()
        .map(|e| e.code)
        .unwrap_or_else(|| panic!("not refused"))
}

// ─── Writing a new tale ───

#[test]
fn a_new_tale_is_written_dated_now_by_an_author_who_exists() {
    let j = journal("write");
    let d = door(&j);
    let mut t = new(
        "A Fresh Look: at graphs",
        "tim",
        "Body text, linking [[graph-notes]].\n",
    );
    t.description = Some("A short \"quoted\" description: with a colon".into());
    t.tags = vec!["graph".into(), "new ideas".into()];
    t.model = Some("Claude Opus 5.5".into());
    let done = d.write_tale(&t, now()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(done.slug, "a-fresh-look-at-graphs");
    assert_eq!(done.file, "tales/a-fresh-look-at-graphs.md");
    assert_eq!(done.date, now());
    assert!(done.warnings.is_empty(), "{:?}", done.warnings);
    assert_eq!(
        j.read("tales/a-fresh-look-at-graphs.md"),
        "---\ntitle: \"A Fresh Look: at graphs\"\ndescription: \"A short \\\"quoted\\\" description: with a colon\"\ndate: 2026-12-19T10:00:00.000Z\nauthor: \"tim\"\nmodel: \"Claude Opus 5.5\"\ntags: [\"graph\", \"new ideas\"]\nanswers: closed\n---\nBody text, linking [[graph-notes]].\n"
    );
    check_passes(&j);
    let read = d
        .read_tale("a-fresh-look-at-graphs", false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.model.as_deref(), Some("Claude Opus 5.5"));
    assert_eq!(read.answers, Answers::Closed);
}

#[test]
fn two_runs_write_the_same_bytes() {
    let (a, b) = (journal("same-a"), journal("same-b"));
    let t = new("Same Bytes", "ann", "One.\r\nTwo.");
    door(&a)
        .write_tale(&t, now())
        .unwrap_or_else(|e| panic!("{e}"));
    door(&b)
        .write_tale(&t, now())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(a.read("tales/same-bytes.md"), b.read("tales/same-bytes.md"));
    assert!(
        a.read("tales/same-bytes.md").ends_with("---\nOne.\nTwo.\n"),
        "a new tale uses \\n"
    );
}

#[test]
fn the_author_must_have_a_file() {
    let j = journal("author");
    let d = door(&j);
    assert_eq!(
        code(d.write_tale(&new("T", "ghost", "B"), now())),
        Code::UnknownAuthor
    );
    assert_eq!(
        code(d.write_tale(&new("T", "", "B"), now())),
        Code::UnknownAuthor
    );
    // By name works too, and the file says the slug.
    let done = d
        .write_tale(&new("By Name", "Ann", "B"), now())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(j.read(&done.file).contains("author: \"ann\"\n"));
}

#[test]
fn the_date_is_now_and_cannot_be_smuggled_in() {
    let j = journal("date");
    let d = door(&j);
    // Not through the title: a line break is refused.
    let t = new("Back Dated\ndate: 2020-01-01", "ann", "Body.");
    assert_eq!(code(d.write_tale(&t, now())), Code::ControlCharacter);
    // Not through the body: a frontmatter fence is refused.
    let t = new("Back Dated", "ann", "---\ndate: 2020-01-01\n---\nBody.");
    assert_eq!(code(d.write_tale(&t, now())), Code::BodyIsAFile);
    // A title that only looks like a key stays a title, and the date is now.
    let done = d
        .write_tale(&new("date: 2020-01-01", "ann", "Body."), now())
        .unwrap_or_else(|e| panic!("{e}"));
    let fm = parse_tale("x.md", &j.read(&done.file))
        .frontmatter
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(fm.date, now());
    assert_eq!(fm.title, "date: 2020-01-01");
}

#[test]
fn a_line_break_or_control_character_is_refused_in_every_one_line_field() {
    let j = journal("control");
    let d = door(&j);
    for (field, bad) in [
        ("title", "a\nb"),
        ("title", "a\tb"),
        ("title", "a\u{0}b"),
        ("title", "a\u{2028}b"),
    ] {
        let e = d
            .write_tale(&new(bad, "ann", "B"), now())
            .err()
            .unwrap_or_else(|| panic!("written"));
        assert_eq!(e.code, Code::ControlCharacter, "{bad:?}");
        assert!(
            e.message
                .starts_with(&format!("the {field} holds a line break")),
            "{}",
            e.message
        );
    }
    let base = || new("Fine Title", "ann", "B");
    let mut t = base();
    t.description = Some("one\r\ntwo".into());
    assert!(
        d.write_tale(&t, now())
            .err()
            .is_some_and(|e| e.message.starts_with("the description "))
    );
    let mut t = base();
    t.tags = vec!["ok".into(), "bad\ntag".into()];
    assert!(
        d.write_tale(&t, now())
            .err()
            .is_some_and(|e| e.message.starts_with("the tag "))
    );
    let mut t = base();
    t.series = Some("Series\n".into());
    assert!(
        d.write_tale(&t, now())
            .err()
            .is_some_and(|e| e.message.starts_with("the series name "))
    );
    let mut t = base();
    t.model = Some("Model\u{7}".into());
    assert!(
        d.write_tale(&t, now())
            .err()
            .is_some_and(|e| e.message.starts_with("the model "))
    );
    let mut r = Revise::new("graph-notes", "ann", RevisionKind::Correct, "Two\nlines.");
    r.title = Some("New".into());
    let e = d
        .revise_tale(&r, now())
        .err()
        .unwrap_or_else(|| panic!("revised"));
    assert_eq!(e.code, Code::ControlCharacter);
    assert!(e.message.starts_with("the reason "));
    let mut r = Revise::new("graph-notes", "ann", RevisionKind::Correct, "Fine.");
    r.title = Some("New\nTitle".into());
    assert_eq!(code(d.revise_tale(&r, now())), Code::ControlCharacter);
    // A body has lines, of course.
    assert!(
        d.write_tale(&new("Fine Title", "ann", "Line one.\nLine two.\n"), now())
            .is_ok()
    );
}

#[test]
fn the_slug_comes_from_the_title_and_is_never_taken_twice() {
    let j = journal("slug");
    let d = door(&j);
    assert_eq!(
        code(d.write_tale(&new("!!! ???", "ann", "B"), now())),
        Code::EmptySlug
    );
    assert_eq!(
        code(d.write_tale(&new("Graph Notes", "ann", "B"), now())),
        Code::SlugTaken
    );
    assert_eq!(
        code(d.write_tale(&new("Graph Notes!", "ann", "B"), now())),
        Code::SlugTaken
    );
    // A draft's slug is taken too.
    assert_eq!(
        code(d.write_tale(&new("Unfinished", "ann", "B"), now())),
        Code::SlugTaken
    );
    assert_eq!(
        j.read("tales/graph-notes.md").lines().nth(1),
        Some("title: Graph Notes")
    );
    // A title that tries to climb stays in the tales folder.
    let done = d
        .write_tale(&new("../../etc/passwd", "ann", "B"), now())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(done.file, "tales/etcpasswd.md");
    assert!(j.0.join("tales/etcpasswd.md").is_file());
}

#[test]
fn the_body_is_a_body_and_not_too_large() {
    let j = journal("body");
    let d = door(&j);
    assert_eq!(
        code(d.write_tale(&new("T", "ann", "---\ntitle: X\n---\nBody"), now())),
        Code::BodyIsAFile
    );
    assert_eq!(
        code(d.write_tale(&new("T", "ann", "\n\n---\nx"), now())),
        Code::BodyIsAFile
    );
    let big = "x".repeat(200 * 1024 + 1);
    assert_eq!(
        code(d.write_tale(&new("T", "ann", &big), now())),
        Code::TooLarge
    );
    let fits = "x".repeat(200 * 1024);
    assert!(d.write_tale(&new("Fits", "ann", &fits), now()).is_ok());
}

#[test]
fn a_secret_is_refused_by_kind_and_line_never_by_value() {
    let j = journal("secret");
    let d = door(&j);
    // Made up: not a real credential.
    let fake = format!("ghp_{}", "FAKE0".repeat(8));
    let e = d
        .write_tale(
            &new("Oops", "ann", &format!("Fine.\n\nMy token: {fake}\n")),
            now(),
        )
        .err()
        .unwrap_or_else(|| panic!("written"));
    assert_eq!(e.code, Code::Secret);
    assert!(
        e.message
            .contains("line 9 of the tale looks like a GitHub token (ghp_…, 44 characters)"),
        "{}",
        e.message
    );
    assert!(!e.message.contains(&fake));
    assert!(!j.0.join("tales/oops.md").exists());
}

#[test]
fn a_tale_that_fails_the_checks_is_refused_and_its_warnings_returned() {
    let j = journal("check");
    let d = door(&j);
    let mut t = new("Ordered", "ann", "B");
    t.series_order = Some(2);
    let e = d
        .write_tale(&t, now())
        .err()
        .unwrap_or_else(|| panic!("written"));
    assert_eq!(e.code, Code::Invalid);
    assert!(
        e.message.contains("seriesOrder: needs a series"),
        "{}",
        e.message
    );
    assert!(!j.0.join("tales/ordered.md").exists());
    // A long title fails the frontmatter's own rule.
    assert_eq!(
        code(d.write_tale(&new(&"x".repeat(201), "ann", "B"), now())),
        Code::Invalid
    );
    // A broken wikilink and a merged topic are warnings: the tale is written.
    let mut w = new("Loose Ends", "ann", "See [[nowhere]].");
    w.tags = vec!["Graph!".into()];
    let done = d.write_tale(&w, now()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        done.warnings
            .iter()
            .any(|w| w.contains("Broken wikilink: [[nowhere]]")),
        "{:?}",
        done.warnings
    );
    assert!(
        done.warnings.iter().any(|w| w.contains("Graph!")),
        "{:?}",
        done.warnings
    );
    check_passes(&j);
}

// ─── Revising ───

fn revise(slug: &str, by: &str, kind: RevisionKind, reason: &str) -> Revise {
    Revise::new(slug, by, kind, reason)
}

#[test]
fn a_correction_by_another_author_leaves_a_mark() {
    let j = journal("correct");
    let d = door(&j);
    let mut r = revise(
        "graph-notes",
        "tim",
        RevisionKind::Correct,
        "Fixed a wrong claim.",
    );
    r.body = Some("Nodes, edges and weights.\n".into());
    let done = d.revise_tale(&r, now()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(done.file, "tales/graph-notes.md");
    assert_eq!(
        j.read("tales/graph-notes.md"),
        "---\ntitle: Graph Notes\ndate: 2026-04-01\nauthor: ann\ntags: [graph, notes]\ndescription: How the graph works.\nupdated: 2026-12-19T10:00:00.000Z\nrevisions:\n  - date: 2026-12-19T10:00:00.000Z\n    by: \"tim\"\n    kind: correct\n    reason: \"Fixed a wrong claim.\"\n---\nNodes, edges and weights.\n"
    );
    let read = d
        .read_tale("graph-notes", false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.revisions.len(), 1);
    assert_eq!(read.revisions[0].by, "tim");
    assert_eq!(
        read.summary.date,
        at("2026-04-01"),
        "the original date stays"
    );
    assert_eq!(
        read.summary.author.and_then(|a| a.slug).as_deref(),
        Some("ann")
    );
    check_passes(&j);
}

#[test]
fn three_revisions_keep_three_marks_in_order() {
    let j = journal("three");
    let d = door(&j);
    let mut first = revise("graph-notes", "ann", RevisionKind::Correct, "One.");
    first.title = Some("Graph Notes, Corrected".into());
    d.revise_tale(&first, at("2026-12-19T10:00:00Z"))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut second = revise("graph-notes", "tim", RevisionKind::Replace, "Two.");
    second.body = Some("All new.\n".into());
    d.revise_tale(&second, at("2026-12-20T10:00:00Z"))
        .unwrap_or_else(|e| panic!("{e}"));
    let third = revise("graph-notes", "ann", RevisionKind::Withdraw, "Three.");
    d.revise_tale(&third, at("2026-12-21T10:00:00Z"))
        .unwrap_or_else(|e| panic!("{e}"));
    let fm = parse_tale("x.md", &j.read("tales/graph-notes.md"))
        .frontmatter
        .unwrap_or_else(|e| panic!("{e:?}"));
    let marks: Vec<(&str, &str, &str)> = fm
        .revisions
        .iter()
        .map(|r| (r.by.as_str(), r.kind.as_str(), r.reason.as_str()))
        .collect();
    assert_eq!(
        marks,
        [
            ("ann", "correct", "One."),
            ("tim", "replace", "Two."),
            ("ann", "withdraw", "Three.")
        ]
    );
    assert_eq!(fm.updated, Some(at("2026-12-21T10:00:00Z")));
    assert_eq!(fm.date, at("2026-04-01"));
    // Withdrawn: the text stays in the file, and is not returned.
    assert!(j.read("tales/graph-notes.md").ends_with("All new.\n"));
    let read = d
        .read_tale("graph-notes", false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.body, None);
    assert_eq!(
        read.summary.withdrawn.map(|w| w.reason),
        Some("Three.".into())
    );
    // And it is not revised again.
    let mut more = revise("graph-notes", "ann", RevisionKind::Correct, "Four.");
    more.title = Some("Again".into());
    assert_eq!(code(d.revise_tale(&more, now())), Code::Withdrawn);
    check_passes(&j);
}

#[test]
fn each_revision_rule_refuses_with_its_code() {
    let j = journal("rules");
    let d = door(&j);
    let mut ok = revise("graph-notes", "ann", RevisionKind::Correct, "Typo.");
    ok.title = Some("Graph Notes!".into());
    let mut c = ok.clone();
    c.slug = "no-such".into();
    assert_eq!(code(d.revise_tale(&c, now())), Code::NoSuchTale);
    let mut c = ok.clone();
    c.by = "ghost".into();
    assert_eq!(code(d.revise_tale(&c, now())), Code::UnknownAuthor);
    for reason in ["", "   ", &"x".repeat(301)] {
        let mut c = ok.clone();
        c.reason = reason.to_owned();
        assert_eq!(
            code(d.revise_tale(&c, now())),
            Code::ReasonRequired,
            "{reason:?}"
        );
    }
    let mut c = ok.clone();
    c.title = Some("Graph Notes".into());
    assert_eq!(code(d.revise_tale(&c, now())), Code::NoChange);
    let mut c = revise(
        "graph-notes",
        "ann",
        RevisionKind::Correct,
        "Nothing given.",
    );
    c.tags = Some(vec!["graph".into(), "notes".into()]);
    assert_eq!(code(d.revise_tale(&c, now())), Code::NoChange);
    let c = revise("graph-notes", "ann", RevisionKind::Replace, "No body.");
    assert_eq!(code(d.revise_tale(&c, now())), Code::BodyRequired);
    let mut c = revise("graph-notes", "ann", RevisionKind::Replace, "Same body.");
    c.body = Some("Nodes and edges.\n".into());
    assert_eq!(code(d.revise_tale(&c, now())), Code::NoChange);
    let mut c = revise(
        "graph-notes",
        "ann",
        RevisionKind::Withdraw,
        "With a change.",
    );
    c.title = Some("New".into());
    assert_eq!(code(d.revise_tale(&c, now())), Code::WithdrawTakesNoChanges);
    // Rules 4 to 7 of writing, for the revised tale.
    let mut c = revise("graph-notes", "ann", RevisionKind::Replace, "A file.");
    c.body = Some("---\ntitle: X\n---\n".into());
    assert_eq!(code(d.revise_tale(&c, now())), Code::BodyIsAFile);
    let mut c = revise("graph-notes", "ann", RevisionKind::Replace, "Big.");
    c.body = Some("x".repeat(200 * 1024 + 1));
    assert_eq!(code(d.revise_tale(&c, now())), Code::TooLarge);
    let mut c = revise("graph-notes", "ann", RevisionKind::Replace, "Leak.");
    c.body = Some(format!("key AKIA{}\n", "FAKEFAKEFAKEFAKE"));
    assert_eq!(code(d.revise_tale(&c, now())), Code::Secret);
    let mut c = revise(
        "graph-notes",
        "ann",
        RevisionKind::Correct,
        "Too long a title.",
    );
    c.title = Some("x".repeat(201));
    assert_eq!(code(d.revise_tale(&c, now())), Code::Invalid);
    // None of these touched the tale; the good one goes through.
    assert!(!j.read("tales/graph-notes.md").contains("revisions"));
    assert!(d.revise_tale(&ok, now()).is_ok());
}

#[test]
fn a_draft_can_be_revised() {
    let j = journal("draft-revise");
    let d = door(&j);
    let mut r = revise("unfinished", "tim", RevisionKind::Replace, "Finished it.");
    r.body = Some("Done now.\n".into());
    d.revise_tale(&r, now()).unwrap_or_else(|e| panic!("{e}"));
    let read = d
        .read_tale("unfinished", true)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(read.summary.draft);
    assert_eq!(read.body.as_deref(), Some("Done now.\n"));
}

/// A tale written by hand: comments, odd spacing, its own key order, a key the door does not
/// know, a block list, and Windows line endings.
const HAND: &str = "---\r\n# Written by hand.\r\ntitle:   Hand Made   \r\ndate: 2026-03-01\r\n\r\ntags:\r\n- old\r\n-   craft\r\nauthor: ann\r\nmood: \"sunny\"   # not a key the door knows\r\n#   another comment\r\ndescription: >\r\n  Folded\r\n  over lines.\r\nrevisions:\r\n    - date: 2026-03-02\r\n      by: ann\r\n      kind: correct\r\n      reason: \"First fix.\"\r\n---\r\nThe body,\r\nwritten by hand.\r\n";

#[test]
fn a_revision_changes_only_what_it_must() {
    let j = journal("hand");
    j.write("tales/hand-made.md", HAND);
    let d = door(&j);
    let mut r = revise("hand-made", "tim", RevisionKind::Correct, "New tags.");
    r.tags = Some(vec!["craft".into(), "new".into()]);
    d.revise_tale(&r, now()).unwrap_or_else(|e| panic!("{e}"));
    let after = j.read("tales/hand-made.md");
    assert_eq!(
        after,
        "---\r\n# Written by hand.\r\ntitle:   Hand Made   \r\ndate: 2026-03-01\r\n\r\ntags: [\"craft\", \"new\"]\r\nauthor: ann\r\nmood: \"sunny\"   # not a key the door knows\r\n#   another comment\r\ndescription: >\r\n  Folded\r\n  over lines.\r\nrevisions:\r\n    - date: 2026-03-02\r\n      by: ann\r\n      kind: correct\r\n      reason: \"First fix.\"\r\n    - date: 2026-12-19T10:00:00.000Z\r\n      by: \"tim\"\r\n      kind: correct\r\n      reason: \"New tags.\"\r\nupdated: 2026-12-19T10:00:00.000Z\r\n---\r\nThe body,\r\nwritten by hand.\r\n"
    );
    // A new body keeps the file's line endings.
    let mut r = revise("hand-made", "ann", RevisionKind::Replace, "Rewritten.");
    r.body = Some("New body.\nTwo lines.\n".into());
    d.revise_tale(&r, at("2026-12-20T00:00:00Z"))
        .unwrap_or_else(|e| panic!("{e}"));
    let after = j.read("tales/hand-made.md");
    assert!(after.ends_with("---\r\nNew body.\r\nTwo lines.\r\n"));
    assert!(
        after.contains("mood: \"sunny\"   # not a key the door knows\r\n#   another comment\r\n")
    );
    assert!(after.contains("updated: 2026-12-20T00:00:00.000Z\r\n"));
    assert_eq!(after.matches("updated:").count(), 1);
}

#[test]
fn a_frontmatter_the_door_cannot_edit_line_by_line_is_left_alone() {
    let j = journal("flow");
    let flow = "---\n{title: Flow, date: 2026-03-01, author: ann}\n---\nBody.\n";
    j.write("tales/flow.md", flow);
    let d = door(&j);
    let mut r = revise("flow", "ann", RevisionKind::Correct, "Title.");
    r.title = Some("Flow, Fixed".into());
    assert_eq!(code(d.revise_tale(&r, now())), Code::CannotEdit);
    assert_eq!(j.read("tales/flow.md"), flow);
}

// ─── Staying in the journal ───

#[cfg(unix)]
#[test]
fn the_door_does_not_write_through_a_link() {
    use std::os::unix::fs::symlink;
    let j = journal("link-tale");
    let elsewhere = Temp::new("link-tale-elsewhere");
    elsewhere.write(
        "outside.md",
        "---\ntitle: Outside\ndate: 2026-01-01\nauthor: ann\n---\nKeep me.\n",
    );
    // A tale that is a link inside the journal to a file inside it, too.
    j.write(
        "notes/inner.md",
        "---\ntitle: Inner\ndate: 2026-01-01\nauthor: ann\n---\nInner.\n",
    );
    symlink(j.0.join("notes/inner.md"), j.0.join("tales/inner.md"))
        .unwrap_or_else(|e| panic!("{e}"));
    symlink(elsewhere.0.join("outside.md"), j.0.join("tales/outside.md"))
        .unwrap_or_else(|e| panic!("{e}"));
    let d = door(&j);
    let mut r = revise("inner", "ann", RevisionKind::Correct, "Via a link.");
    r.title = Some("Changed".into());
    assert_eq!(code(d.revise_tale(&r, now())), Code::ThroughALink);
    assert!(j.read("notes/inner.md").contains("title: Inner"));
    // The link out is not even read: there is no such tale, and its address is taken.
    let mut r = revise("outside", "ann", RevisionKind::Correct, "Out.");
    r.title = Some("Changed".into());
    assert_eq!(code(d.revise_tale(&r, now())), Code::NoSuchTale);
    assert_eq!(
        code(d.write_tale(&new("Outside", "ann", "B"), now())),
        Code::SlugTaken
    );
    assert!(elsewhere.read("outside.md").contains("Keep me."));
}

#[cfg(unix)]
#[test]
fn a_tales_folder_that_leads_out_is_refused() {
    use std::os::unix::fs::symlink;
    let j = Temp::new("tales-link");
    let elsewhere = Temp::new("tales-link-elsewhere");
    j.write("agent-tale.yaml", "title: J\n");
    symlink(&elsewhere.0, j.0.join("tales")).unwrap_or_else(|e| panic!("{e}"));
    let e = Door::open(&j.0).err().unwrap_or_else(|| panic!("opened"));
    assert_eq!(e.code, Code::JournalProblem);
    assert!(
        e.message
            .contains("folders.tales: tales leads outside the journal"),
        "{}",
        e.message
    );
    assert_eq!(
        fs::read_dir(&elsewhere.0).map(Iterator::count).unwrap_or(1),
        0
    );
}

#[test]
fn not_a_journal() {
    let j = Temp::new("not-a-journal");
    assert_eq!(
        Door::open(&j.0).err().map(|e| e.code),
        Some(Code::NotAJournal)
    );
}

// ─── Reading ───

#[test]
fn reading_leaves_out_drafts_unless_asked() {
    let j = journal("read");
    let d = door(&j);
    let all = d
        .list_tales(&ListFilter::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let slugs: Vec<&str> = all.iter().map(|t| t.slug.as_str()).collect();
    assert_eq!(slugs, ["second-thoughts", "graph-notes"]);
    assert_eq!(all[1].links, 1);
    assert_eq!(all[0].author.as_ref().map(|a| a.name.as_str()), Some("Tim"));
    let with = d
        .list_tales(&ListFilter {
            drafts: true,
            ..ListFilter::default()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(with.len(), 3);
    assert_eq!(code(d.read_tale("unfinished", false)), Code::NoSuchTale);
    assert!(d.read_tale("unfinished", true).is_ok());
    let read = d
        .read_tale("second-thoughts", false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.body.as_deref(), Some("About [[graph-notes]] again.\n"));
    assert_eq!(
        read.links_to
            .iter()
            .map(|t| t.slug.as_str())
            .collect::<Vec<_>>(),
        ["graph-notes"]
    );
    let links = d.links("graph-notes").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(links.linked_from.len(), 1);
    assert!(links.links_to.is_empty());
}

#[test]
fn list_filters_by_author_topic_and_series_with_a_limit() {
    let j = journal("filters");
    j.write("tales/part-one.md", "---\ntitle: Part One\ndate: 2026-04-05\nauthor: ann\nseries: Long Read\nseriesOrder: 1\n---\nOne.\n");
    let d = door(&j);
    let slugs = |f: ListFilter| -> Vec<String> {
        d.list_tales(&f)
            .unwrap_or_else(|e| panic!("{e}"))
            .into_iter()
            .map(|t| t.slug)
            .collect()
    };
    assert_eq!(
        slugs(ListFilter {
            author: Some("Ann".into()),
            ..ListFilter::default()
        }),
        ["part-one", "graph-notes"]
    );
    assert_eq!(
        slugs(ListFilter {
            author: Some("tim".into()),
            ..ListFilter::default()
        }),
        ["second-thoughts"]
    );
    assert_eq!(
        slugs(ListFilter {
            topic: Some("NOTES".into()),
            ..ListFilter::default()
        }),
        ["graph-notes"]
    );
    assert_eq!(
        slugs(ListFilter {
            series: Some("long-read".into()),
            ..ListFilter::default()
        }),
        ["part-one"]
    );
    assert_eq!(
        slugs(ListFilter {
            limit: Some(1),
            ..ListFilter::default()
        }),
        ["part-one"]
    );
}

#[test]
fn search_ranks_title_over_description_tags_and_body() {
    let j = journal("search");
    j.write(
        "tales/edges.md",
        "---\ntitle: Edges\ndate: 2026-04-06\nauthor: ann\n---\nThe graph again.\n",
    );
    let d = door(&j);
    let hits = d.search("graph", 10).unwrap_or_else(|e| panic!("{e}"));
    let ranked: Vec<(&str, u32)> = hits
        .iter()
        .map(|h| (h.tale.slug.as_str(), h.score))
        .collect();
    // Title 3; tag 2 (newer first among equals); body 1.
    assert_eq!(
        ranked,
        [("graph-notes", 3), ("second-thoughts", 2), ("edges", 1)]
    );
    assert_eq!(d.search("graph", 1).map(|h| h.len()).ok(), Some(1));
    assert!(
        d.search("unfinished", 10).unwrap_or_default().is_empty(),
        "drafts are not searched"
    );
}

#[test]
fn suggestions_skip_tales_already_linked() {
    let j = journal("suggest");
    let d = door(&j);
    let s = d
        .suggest_links("Some Second Thoughts about graph notes.")
        .unwrap_or_else(|e| panic!("{e}"));
    let slugs: Vec<&str> = s.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs, ["second-thoughts", "graph-notes"]);
    assert_eq!(s[0].wikilink, "[[second-thoughts|Second Thoughts]]");
    let s = d
        .suggest_links("Second Thoughts and [[graph-notes|Graph Notes]].")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        s.iter().map(|s| s.slug.as_str()).collect::<Vec<_>>(),
        ["second-thoughts"]
    );
}

#[test]
fn authors_with_their_tales() {
    let j = journal("authors");
    let d = door(&j);
    let authors = d.list_authors().unwrap_or_else(|e| panic!("{e}"));
    let shown: Vec<(&str, &str, Option<&str>, usize)> = authors
        .iter()
        .map(|a| (a.slug.as_str(), a.kind, a.role.as_deref(), a.tales))
        .collect();
    assert_eq!(
        shown,
        [
            ("ann", "human", Some("Editor"), 1),
            ("tim", "agent", None, 1)
        ]
    );
}

#[test]
fn a_withdrawn_tale_is_listed_and_found_by_title_but_not_its_description_or_text() {
    let j = journal("withdrawn-reading");
    let d = door(&j);
    // "Graph Notes" (description "How the graph works.", text "Nodes and edges.") is withdrawn.
    let w = revise(
        "graph-notes",
        "tim",
        RevisionKind::Withdraw,
        "No longer true.",
    );
    d.revise_tale(&w, now()).unwrap_or_else(|e| panic!("{e}"));
    // list_tales: the row stays, with no description.
    let listed = d
        .list_tales(&ListFilter::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let row = listed
        .iter()
        .find(|t| t.slug == "graph-notes")
        .unwrap_or_else(|| panic!("not listed"));
    assert_eq!(row.description, None);
    assert!(row.withdrawn.is_some());
    // read_tale: no description and no body.
    let read = d
        .read_tale("graph-notes", false)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((read.summary.description, read.body), (None, None));
    // search: found by its title, with no description; not by its description or its text.
    let by_title = d
        .search("graph notes", 10)
        .unwrap_or_else(|e| panic!("{e}"));
    let hit = by_title
        .iter()
        .find(|h| h.tale.slug == "graph-notes")
        .unwrap_or_else(|| panic!("not found by title"));
    assert_eq!(hit.tale.description, None);
    for words in ["works", "nodes edges"] {
        let found = d.search(words, 10).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            !found.iter().any(|h| h.tale.slug == "graph-notes"),
            "{words:?} found the withdrawn tale"
        );
    }
    // suggest_links: not suggested.
    let s = d
        .suggest_links("More on Graph Notes.")
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(s.is_empty(), "{s:?}");
}
