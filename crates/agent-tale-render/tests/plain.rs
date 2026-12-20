//! The test that decides: in plain mode (our additions off) the HTML must equal what the
//! `markdown` crate writes itself, byte for byte, with the same parse options and its safe
//! defaults. That crate's writer is tested against the whole CommonMark suite, so it is the judge.
//!
//! Inputs: every tale in the three corpora and in `fixtures/journals/examples-blog/content/memory`, and every
//! snippet in `tests/snippets/` (one construct each). Each is checked twice: safe (raw HTML
//! shown as text) and with raw HTML allowed.

use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{parse_options, read_body, read_tales};
use agent_tale_render::{Options, render};
use markdown::{CompileOptions, to_html_with_options};

/// Folders of tales, from the repo root.
const CORPORA: [&str; 4] = [
    "fixtures/journals/vra-lab/content/posts",
    "fixtures/journals/examples-blog/content/posts",
    "reference/corpora/edge-cases",
    "fixtures/journals/examples-blog/content/memory",
];

/// Cases left out, by name, each with the reason. Empty: every case matches.
const LEFT_OUT: [(&str, &str); 0] = [];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What the `markdown` crate writes for this body.
fn library(markdown: &str, allow_html: bool) -> String {
    let options = markdown::Options {
        parse: parse_options(),
        compile: CompileOptions {
            allow_dangerous_html: allow_html,
            ..CompileOptions::default()
        },
    };
    to_html_with_options(markdown, &options).unwrap_or_else(|e| panic!("{e}"))
}

/// What we write for it, in plain mode.
fn ours(markdown: &str, allow_html: bool) -> String {
    let body = read_body(markdown).unwrap_or_else(|| panic!("unreadable body"));
    let options = Options {
        plain: true,
        allow_html,
    };
    render(&body, &|_| None, &options).html
}

/// Compare one case both ways; describe the first difference, if any.
fn compare(name: &str, markdown: &str) -> Option<String> {
    for allow_html in [false, true] {
        let expected = library(markdown, allow_html);
        let actual = ours(markdown, allow_html);
        if expected != actual {
            let at = expected
                .bytes()
                .zip(actual.bytes())
                .position(|(a, b)| a != b)
                .unwrap_or(expected.len().min(actual.len()));
            let start = at.saturating_sub(60);
            let around = |s: &str| {
                let end = (at + 60).min(s.len());
                let mut a = start;
                while !s.is_char_boundary(a) {
                    a -= 1;
                }
                let mut b = end;
                while !s.is_char_boundary(b) {
                    b += 1;
                }
                format!("{:?}", &s[a..b])
            };
            return Some(format!(
                "{name} (allow_html: {allow_html}), byte {at}\n  library: {}\n  ours:    {}",
                around(&expected),
                around(&actual)
            ));
        }
    }
    None
}

fn check(cases: Vec<(String, String)>, what: &str) {
    let mut failures = Vec::new();
    let mut matched = 0;
    for (name, markdown) in &cases {
        if LEFT_OUT.iter().any(|(n, _)| n == name) {
            continue;
        }
        match compare(name, markdown) {
            Some(failure) => failures.push(failure),
            None => matched += 1,
        }
    }
    println!(
        "{what}: {matched} of {} match byte for byte ({} left out)",
        cases.len(),
        cases.len() - matched - failures.len()
    );
    assert!(
        failures.is_empty(),
        "{} {what} differ:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn every_tale_matches_the_library() {
    let mut cases = Vec::new();
    for dir in CORPORA {
        let tales = read_tales(&repo_root().join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}"));
        assert!(!tales.is_empty(), "{dir}: no tales");
        for tale in tales {
            let body = tale
                .body
                .unwrap_or_else(|| panic!("{}: no body", tale.file));
            cases.push((format!("{dir}/{}", tale.file), body.markdown));
        }
    }
    check(cases, "tales");
}

#[test]
fn every_snippet_matches_the_library() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snippets");
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    entries.sort();
    let cases: Vec<_> = entries
        .iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = fs::read_to_string(p).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, text)
        })
        .collect();
    assert!(cases.len() >= 40, "only {} snippets", cases.len());
    check(cases, "snippets");
}
