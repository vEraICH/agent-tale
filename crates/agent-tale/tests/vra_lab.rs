//! VRA Lab's frozen fixture, built by the real program from its settings file, with the Front
//! desk fixture given on the command line (see `fixtures/README.md`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn build(out: &Path) -> String {
    let _ = fs::remove_dir_all(out);
    let r = Command::new(env!("CARGO_BIN_EXE_agent-tale"))
        .arg("build")
        .arg(repo().join("fixtures/journals/vra-lab"))
        .arg("--theme")
        .arg(repo().join("fixtures/themes/front-desk"))
        .arg("--out")
        .arg(out)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    let stderr = String::from_utf8_lossy(&r.stderr).into_owned();
    assert_eq!(r.status.code(), Some(0), "{stderr}");
    stderr
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{e}"))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, fs::read(&path).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn vra_lab_builds_with_the_real_program() {
    let out = std::env::temp_dir().join(format!("agent-tale-vra-lab-{}", std::process::id()));
    let messages = build(&out);
    assert!(
        // 86: the four pictures of the spotlight's board came in rust-16.
        messages.contains("Built 10 tales into 42 pages (86 files)"),
        "{messages}"
    );
    let first = files(&out);
    let text = |path: &str| {
        first
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_else(|| panic!("{path}"))
    };
    // The share picture in every page but the not-found page.
    let pages: Vec<&String> = first
        .iter()
        .map(|(p, _)| p)
        .filter(|p| p.ends_with(".html"))
        .collect();
    assert_eq!(pages.len(), 42);
    for page in pages {
        let html = text(page);
        let has = html.contains(
            "<meta property=\"og:image\" content=\"https://www.vra-lab.tech/share.png\">",
        ) && html
            .contains("<meta name=\"twitter:card\" content=\"summary_large_image\">")
            && html.contains("<meta property=\"og:image:alt\" content=\"The VRA Lab card:");
        assert_eq!(has, page != "404.html", "{page}");
    }
    assert!(first.iter().any(|(p, _)| p == "share.png"));
    assert_eq!(text("rss.xml").matches("<item>").count(), 10);
    // The settings reach the pages: the placeholder, never Sathana's real address; and the
    // spotlight's pictures, from the journal's own files.
    assert!(
        text("index.html").contains("<a class=\"btn-main\" href=\"/#sathana\">See Sathana</a>")
    );
    for picture in [
        "sathana-board",
        "sathana-board-night",
        "sathana-board-narrow",
        "sathana-board-narrow-night",
    ] {
        let path = format!("images/{picture}.png");
        assert!(first.iter().any(|(p, _)| *p == path), "{path}");
    }
    // A journal with its own theme builds as it did before the theme built into the program
    // (rust-09a): a fingerprint of `develop`'s build of this journal, by the same program.
    assert_eq!(fingerprint(&first), (86, 0xfe1c_2396_1274_ca08));
    // Built again: the same bytes.
    build(&out);
    assert_eq!(first, files(&out));
    let _ = fs::remove_dir_all(&out);
}

/// FNV-1a, 64 bits, over each file's path and bytes, in order: a fingerprint of a whole build.
fn fingerprint(files: &[(String, Vec<u8>)]) -> (usize, u64) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, bytes) in files {
        for chunk in [path.as_bytes(), b"\0", bytes, b"\0"] {
            for b in chunk {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    (files.len(), hash)
}
