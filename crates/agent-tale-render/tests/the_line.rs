//! The line between engine and journal (decision D12): nothing under `crates/`, the programs
//! (`crates/agent-tale`, `crates/agent-tale-mcp`) and the door included, may carry a journal's name, words or pictures, or name its theme. Only the files listed in `EXCEPTIONS`
//! may, each with its reason.

use std::fs;
use std::path::{Path, PathBuf};

/// A journal's or a theme's words, matched without regard to case.
const WORDS: [&str; 7] = [
    "VRA Lab",
    "vra-lab.tech",
    "Sathana",
    "flask",
    "Front desk",
    "Crew",
    "Lab readout",
];

/// Files under `crates/` allowed to carry them, from the repo root.
const EXCEPTIONS: [(&str, &str); 3] = [
    (
        "crates/agent-tale-render/tests/front_desk.rs",
        "Front desk's own tests, with VRA Lab's tales; they leave with the theme",
    ),
    (
        "crates/agent-tale/tests/vra_lab.rs",
        "VRA Lab built by the real program from its own settings; it leaves with the theme",
    ),
    (
        "crates/agent-tale-render/tests/the_line.rs",
        "this test, which has to name the words",
    ),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|n| n == "target") {
            continue;
        }
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn no_journal_or_theme_word_is_in_the_engine() {
    let root = repo_root();
    let mut all = Vec::new();
    files(&root.join("crates"), &mut all);
    assert!(all.len() > 20, "found only {} files", all.len());
    // Every crate is scanned, the door and its program included.
    for file in [
        "crates/agent-tale-door/src/lib.rs",
        "crates/agent-tale-mcp/src/main.rs",
        "crates/agent-tale-mcp/src/prompts.rs",
        "crates/agent-tale-mcp/src/server.rs",
    ] {
        assert!(all.contains(&root.join(file)), "{file} is not scanned");
    }
    let mut found = Vec::new();
    for path in all {
        let relative = path
            .strip_prefix(&root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if EXCEPTIONS.iter().any(|(file, _)| *file == relative) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue; // not text
        };
        let lower = text.to_lowercase();
        for word in WORDS {
            if let Some(at) = lower.find(&word.to_lowercase()) {
                let line = text[..at].lines().count().max(1);
                found.push(format!("{relative}:{line}: {word:?}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a journal's or theme's word in the engine:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_exception_still_exists() {
    for (file, reason) in EXCEPTIONS {
        assert!(repo_root().join(file).is_file(), "{file} ({reason})");
    }
}
