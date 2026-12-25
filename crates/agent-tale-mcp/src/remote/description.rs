//! What the pull request says of a waiting tale (rust-07d2): its title, and a description that
//! holds the whole text, so that the owner can read it where they merge it. A tale must not act
//! through either: nothing in them notifies anyone, closes anything, skips the journal's checks or
//! is read as HTML. The tale's file is never touched by any of this.

use agent_tale_core::{Frontmatter, RevisionKind, body_of};

/// The most GitHub takes of a description.
pub const MOST_DESCRIPTION: usize = 65_536;
/// The most GitHub takes of a title.
const MOST_TITLE: usize = 256;
/// Keeps GitHub from reading what stands on its two sides as one thing; it is not seen.
pub const JOINER: char = '\u{2060}';

const FOOT: &str = "*The file under \"Files changed\" is what will be published.*";
const CUT: &str = "*The tale is longer than GitHub shows here. The rest of it is in the file under \
    \"Files changed\".*";

/// What a waiting tale is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    New,
    Correction,
    Replacement,
    Withdrawal,
}

impl Kind {
    const ALL: [Self; 4] = [
        Self::New,
        Self::Correction,
        Self::Replacement,
        Self::Withdrawal,
    ];

    pub fn of(fm: &Frontmatter) -> Self {
        match fm.revisions.last().map(|r| r.kind) {
            None => Self::New,
            Some(RevisionKind::Correct) => Self::Correction,
            Some(RevisionKind::Replace) => Self::Replacement,
            Some(RevisionKind::Withdraw) => Self::Withdrawal,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::New => "new tale",
            Self::Correction => "correction",
            Self::Replacement => "replacement",
            Self::Withdrawal => "withdrawal",
        }
    }

    fn head(self) -> &'static str {
        match self {
            Self::New => "New tale",
            Self::Correction => "Correction",
            Self::Replacement => "Replacement",
            Self::Withdrawal => "Withdrawal",
        }
    }

    /// The kind and the tale's title, read back from a pull request's title. `None` for the kind
    /// when somebody has renamed it.
    pub fn read(title: &str) -> (Option<Self>, String) {
        let plain: String = title.chars().filter(|&c| c != JOINER).collect();
        for kind in Self::ALL {
            if let Some(rest) = plain
                .strip_prefix(kind.head())
                .and_then(|r| r.strip_prefix(": "))
            {
                return (Some(kind), rest.to_owned());
            }
        }
        (None, plain)
    }
}

/// What follows a `[` in the words that make GitHub skip the workflows of a commit that holds
/// them anywhere in its message.
const SKIPS: [&str; 5] = [
    "skip ci]",
    "ci skip]",
    "no ci]",
    "skip actions]",
    "actions skip]",
];

/// `text` with nothing in it that GitHub would act on: no name is notified, no issue is closed or
/// marked, no workflow is skipped, and no HTML is read. That does not show every word: a link
/// definition, such as `[//]: # (words)`, still shows nothing. The tale's file is what counts.
pub fn harmless(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for (i, c) in text.char_indices() {
        out.push(c);
        let before = &text.as_bytes()[..i + c.len_utf8()];
        let after = &text[i + c.len_utf8()..];
        let digit = after.starts_with(|c: char| c.is_ascii_digit());
        let join = match c {
            '@' | '<' => true,
            // Only these: a `[` of a link or a footnote is left.
            '[' => SKIPS.iter().any(|skip| {
                after
                    .as_bytes()
                    .get(..skip.len())
                    .is_some_and(|a| a.eq_ignore_ascii_case(skip.as_bytes()))
            }),
            '#' => digit,
            '-' => before.len() >= 3 && before[before.len() - 3..].eq_ignore_ascii_case(b"gh-"),
            // `&#64;` is read as `@`, so no entity is left whole.
            '&' => {
                let name = after.strip_prefix('#').unwrap_or(after);
                let length = name.bytes().take_while(u8::is_ascii_alphanumeric).count();
                length > 0 && name.as_bytes().get(length) == Some(&b';')
            }
            // A link to an issue, after a word that closes it.
            '/' => digit && (before.ends_with(b"/issues/") || before.ends_with(b"/pull/")),
            _ => false,
        };
        if join {
            out.push(JOINER);
        }
    }
    out
}

/// The pull request's title, and the message of its commits.
pub fn title(fm: &Frontmatter) -> String {
    let full = harmless(&format!("{}: {}", Kind::of(fm).head(), fm.title.trim()));
    if length(&full) <= MOST_TITLE {
        return full;
    }
    let mut short = prefix(&full, MOST_TITLE - 1).to_owned();
    short.push('…');
    short
}

/// The pull request's description, for the tale whose file is `text`.
pub fn description(fm: &Frontmatter, text: &str, warnings: &[String]) -> String {
    let kind = Kind::of(fm);
    let mut head = Vec::new();
    match fm.revisions.last() {
        None => {
            let author = fm.author.as_deref().unwrap_or("?");
            let day = fm.date.to_string();
            head.push(format!("By {author} · {}", day.get(..10).unwrap_or(&day)));
            if !fm.tags.is_empty() {
                head.push(format!("Topics: {}", fm.tags.join(", ")));
            }
            if let Some(d) = &fm.description {
                head.push(d.clone());
            }
        }
        Some(mark) => {
            let day = mark.date.to_string();
            head.push(format!(
                "{} by {} · {}",
                kind.head(),
                mark.by,
                day.get(..10).unwrap_or(&day)
            ));
            head.push(format!("Reason: {}", mark.reason));
        }
    }
    // A line each: two spaces at a line's end keep GitHub from running them together.
    let mut head = head.join("  \n");
    if !warnings.is_empty() {
        head.push_str("\n\n**Warnings from the journal's checks:**\n");
        for w in warnings {
            head.push_str(&format!("\n- {w}"));
        }
    }
    let head = harmless(&head);
    if kind == Kind::Withdrawal {
        return format!("{head}\n\n{FOOT}");
    }
    let body = harmless(body_of(text).trim_matches(['\n', '\r']));
    // What stands around the body, at its longest.
    let around = length(&head) + length(CUT) + length(FOOT) + 32;
    let (body, cut) = fit(&body, MOST_DESCRIPTION.saturating_sub(around));
    let note = if cut {
        format!("{CUT}\n\n")
    } else {
        String::new()
    };
    format!("{head}\n\n---\n\n{body}\n\n---\n\n{note}{FOOT}")
}

/// As GitHub counts, or more: never less.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The longest beginning of `text` of at most `most`, ending between two characters.
fn prefix(text: &str, most: usize) -> &str {
    let mut taken = 0;
    for (i, c) in text.char_indices() {
        taken += c.len_utf16();
        if taken > most {
            return &text[..i];
        }
    }
    text
}

/// The fence a line opens, if it opens one: at least three of one mark, at most three spaces in.
fn fence(line: &str) -> Option<(char, usize)> {
    let inside = line.trim_start_matches(' ');
    if line.len() - inside.len() > 3 {
        return None;
    }
    let mark = inside.chars().next().filter(|&c| c == '`' || c == '~')?;
    let many = inside.chars().take_while(|&c| c == mark).count();
    (many >= 3 && !(mark == '`' && inside[many..].contains('`'))).then_some((mark, many))
}

/// The fence that is still open after `text`.
fn open_fence(text: &str) -> Option<(char, usize)> {
    let mut open: Option<(char, usize)> = None;
    for line in text.lines() {
        match open {
            None => open = fence(line),
            Some((mark, many)) => {
                let closing = line.trim();
                if closing.len() >= many && closing.chars().all(|c| c == mark) {
                    open = None;
                }
            }
        }
    }
    open
}

/// `text` closed: a fence left open would swallow what follows it.
fn closed(text: &str) -> String {
    let text = text.trim_end();
    match open_fence(text) {
        Some((mark, many)) => format!("{text}\n{}", String::from(mark).repeat(many)),
        None => text.to_owned(),
    }
}

/// As much of `body` as fits in `most`, cut between two paragraphs; whether it was cut.
fn fit(body: &str, most: usize) -> (String, bool) {
    let whole = closed(body);
    if length(&whole) <= most {
        return (whole, false);
    }
    // Room for a fence to be closed.
    let room = most.saturating_sub(64);
    let mut taken = 0;
    let mut end = 0;
    let mut between = 0;
    let mut open = None;
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let blank = line.trim().is_empty();
        if blank && open.is_none() {
            between = at;
        }
        taken += length(line);
        if taken > room {
            break;
        }
        at += line.len();
        end = at;
        open = match open {
            None => fence(line.trim_end_matches(['\n', '\r'])),
            Some((mark, many)) => {
                let closing = line.trim();
                let ends = closing.len() >= many && closing.chars().all(|c| c == mark);
                (!ends).then_some((mark, many))
            }
        };
    }
    // Between two paragraphs; else between two lines; else in the one line there is.
    let kept = if between > 0 {
        &body[..between]
    } else if end > 0 {
        &body[..end]
    } else {
        prefix(body, room)
    };
    (closed(kept), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_tale_core::parse_tale;

    fn fm(text: &str) -> Frontmatter {
        parse_tale("a.md", text)
            .frontmatter
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    #[test]
    fn nothing_in_a_description_can_act() {
        let hostile = "@someone closes #1, fixes a/b#22, GH-3 gh-4 <!-- hidden --> <script>x</script> &#64;me &commat;you https://github.com/a/b/issues/5\n\n```\n@in-code #9\n```";
        let out = harmless(hostile);
        for bad in [
            "@s", "#1", "#22", "GH-3", "gh-4", "<!", "<s", "&#", "&c", "/5", "@i", "#9",
        ] {
            assert!(!out.contains(bad), "{bad}: {out}");
        }
        // Nothing is taken out: the joiner is all that was added.
        assert_eq!(out.replace(JOINER, ""), hostile);
        // A heading, a `#` in prose and an `&` on its own are left.
        let plain = "# Heading\n\nC# and A & B, well-and-truly, e-mail";
        assert_eq!(harmless(plain), plain);
    }

    #[test]
    fn nothing_in_a_description_can_skip_the_checks() {
        for skip in [
            "[skip ci]",
            "[ci skip]",
            "[no ci]",
            "[skip actions]",
            "[actions skip]",
            "[Skip CI]",
            "[CI Skip]",
            "[No Ci]",
            "[SKIP ACTIONS]",
            "[Actions Skip]",
        ] {
            let said = format!("How {skip} works");
            let out = harmless(&said);
            assert_eq!(out, said.replacen('[', &format!("[{JOINER}"), 1), "{skip}");
        }
        for left in [
            "[skip this]",
            "[skip ci",
            "[a link](https://example.com)",
            "[^1]",
            "[[harbour]]",
            "[ก]",
        ] {
            assert_eq!(harmless(left), left);
        }
    }

    #[test]
    fn a_long_tale_is_cut_between_two_paragraphs_and_says_where_the_rest_is() {
        let paragraph = "Words and more words, on and on.\nA second line of them.\n\n";
        let body = paragraph.repeat(4000);
        let text = format!("---\ntitle: Long\ndate: 2026-12-24\nauthor: ann\n---\n{body}");
        let out = description(&fm(&text), &text, &[]);
        assert!(length(&out) <= MOST_DESCRIPTION, "{}", length(&out));
        assert!(length(&out) > MOST_DESCRIPTION - 200, "{}", length(&out));
        assert!(
            out.ends_with(&format!("A second line of them.\n\n---\n\n{CUT}\n\n{FOOT}")),
            "{}",
            &out[out.len() - 300..]
        );
    }

    #[test]
    fn a_fence_that_is_cut_or_left_open_is_closed() {
        // One paragraph, a fence with blank lines in it, over the limit.
        let body = format!("Before.\n\n~~~~\n{}~~~~\n", "code\n\n".repeat(20_000));
        let (kept, cut) = fit(&body, 1000);
        assert!(cut);
        assert_eq!(kept, "Before.", "not inside the fence");
        let (kept, _) = fit(&format!("```\n{}", "line\n".repeat(1000)), 1000);
        assert!(
            kept.starts_with("```\n") && kept.ends_with("\n```"),
            "{kept}"
        );
        let (kept, cut) = fit("```\nnever closed", 1000);
        assert_eq!((kept.as_str(), cut), ("```\nnever closed\n```", false));
        // A line longer than everything.
        let (kept, cut) = fit(&"ก".repeat(5000), 1000);
        assert!(cut && length(&kept) <= 1000 && !kept.is_empty());
    }

    #[test]
    fn titles_say_what_waits_and_stay_in_bounds() {
        let long = format!(
            "---\ntitle: \"{}\"\ndate: 2026-12-24\nauthor: ann\n---\n",
            "@ab ".repeat(50)
        );
        let t = title(&fm(&long));
        assert!(length(&t) <= MOST_TITLE && t.ends_with('…'), "{t}");
        assert!(!t.contains("@a"), "{t}");
        let (kind, rest) = Kind::read(&title(&fm(
            "---\ntitle: \"Fix #2\"\ndate: 2026-12-24\nauthor: ann\n---\n",
        )));
        assert_eq!((kind, rest.as_str()), (Some(Kind::New), "Fix #2"));
        assert_eq!(
            Kind::read("my own words"),
            (None, "my own words".to_owned())
        );
    }
}
