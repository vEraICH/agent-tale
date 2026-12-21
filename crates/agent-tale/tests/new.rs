//! `agent-tale new` (rust-09e), run as the real program in temporary folders: what it writes,
//! what it refuses, and that what it makes builds at once.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_agent-tale");

/// A temporary folder of its own for each test, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "agent-tale-new-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
    }
    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .unwrap_or_else(|e| panic!("{e}"))
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

fn err(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Every file under `dir`, by its path from it, sorted.
fn files(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                out.push(
                    path.strip_prefix(base)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

const FOUR: [&str; 4] = [
    "agent-tale.yaml",
    "authors/assistant.md",
    "authors/your-name.md",
    "tales/welcome.md",
];

const ADDRESS: &str = "the site has no address (url)";

// ─── 1. Into a missing folder, and an empty one: the four files and nothing else ───

#[test]
fn new_makes_four_files_in_a_missing_folder_and_in_an_empty_one() {
    let t = Temp::new("four");
    let out = run_in(&t.0, &["new", "missing/my-journal"]);
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert_eq!(files(&t.0), FOUR.map(|f| format!("missing/my-journal/{f}")));
    fs::create_dir(t.path("empty")).unwrap_or_else(|e| panic!("{e}"));
    let out = run_in(&t.0, &["new", "empty"]);
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert_eq!(files(&t.path("empty")), FOUR);
    // Nothing printed on standard output: what it made goes to standard error.
    assert!(out.stdout.is_empty());
    let printed = err(&out);
    for line in [
        "Made a journal in empty:",
        "  agent-tale.yaml",
        "  cd empty\n  agent-tale dev",
        "It has no address yet, so the build will say so. When you publish it, put its address in the address line of agent-tale.yaml.",
        "agent-tale-mcp empty --as assistant (see docs/door.md).",
        "Put your own name in authors/your-name.md.",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
    let settings = read(&t.path("missing/my-journal/agent-tale.yaml"));
    assert!(settings.starts_with("# This journal's settings."));
    assert!(settings.contains("title: \"My journal\"\n"));
    assert!(settings.contains("language: en\n"));
    assert!(settings.contains("# address: https://your-journal.example/\n"));
    assert!(!settings.contains("\naddress:"));
    assert!(
        !settings.contains("theme:"),
        "modern says nothing about the theme"
    );
    assert!(settings.contains("  - { label: \"Tales\", to: /tales/ }\n  - { label: \"Authors\", to: /authors/ }\n  - { label: \"Map\", to: /graph/ }\n  # When the journal has a series: - { label: \"Series\", to: /series/ }\n"));
    assert_eq!(
        read(&t.path("empty/authors/assistant.md")),
        "---\nname: Assistant\nkind: agent\n---\nAn assistant that writes through the door, as its own author.\n"
    );
    assert!(
        read(&t.path("empty/authors/your-name.md"))
            .starts_with("---\nname: \"Your Name\"\nkind: human\n---\n")
    );
}

// ─── 2. Into a folder that holds anything: refused, nothing written or changed ───

#[test]
fn new_refuses_a_folder_that_holds_anything_and_changes_nothing() {
    let t = Temp::new("refused");
    for (folder, file) in [
        ("one", "notes.txt"),
        ("hidden", ".keep"),
        ("journal", "agent-tale.yaml"),
    ] {
        fs::create_dir(t.path(folder)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(t.path(&format!("{folder}/{file}")), "mine\n").unwrap_or_else(|e| panic!("{e}"));
        let out = run_in(&t.0, &["new", folder]);
        assert_eq!(code(&out), 2, "{folder}");
        assert!(
            err(&out)
                .contains("is not empty; new never writes over anything, so nothing was written"),
            "{}",
            err(&out)
        );
        assert_eq!(files(&t.path(folder)), [file]);
        assert_eq!(read(&t.path(&format!("{folder}/{file}"))), "mine\n");
    }
    // A file where the folder should be.
    fs::write(t.path("a-file"), "mine\n").unwrap_or_else(|e| panic!("{e}"));
    let out = run_in(&t.0, &["new", "a-file"]);
    assert_eq!(code(&out), 2);
    assert_eq!(read(&t.path("a-file")), "mine\n");
    // A link to an empty folder: never written through.
    #[cfg(unix)]
    {
        fs::create_dir(t.path("target")).unwrap_or_else(|e| panic!("{e}"));
        std::os::unix::fs::symlink(t.path("target"), t.path("link"))
            .unwrap_or_else(|e| panic!("{e}"));
        let out = run_in(&t.0, &["new", "link"]);
        assert_eq!(code(&out), 2);
        assert!(err(&out).contains("is a link"), "{}", err(&out));
        assert!(files(&t.path("target")).is_empty());
    }
}

// ─── 3. Each style with each language: it builds at once, with the one honest warning ───

#[test]
fn every_style_and_language_builds_at_once_and_passes_strict_once_it_has_an_address() {
    for style in ["modern", "news", "diary"] {
        for language in ["en", "th"] {
            let t = Temp::new("styles");
            let out = run_in(
                &t.0,
                &["new", "j", "--style", style, "--language", language],
            );
            assert_eq!(code(&out), 0, "{style} {language}: {}", err(&out));
            let settings = read(&t.path("j/agent-tale.yaml"));
            assert_eq!(
                settings.contains(&format!("theme:\n  style: {style}\n")),
                style != "modern"
            );
            assert!(settings.contains(&format!("language: {language}\n")));
            // check: passes, with exactly one warning, the address.
            let out = run_in(&t.0, &["check", "j"]);
            assert_eq!(code(&out), 0, "{style} {language}: {}", err(&out));
            let printed = err(&out);
            assert_eq!(printed.matches("warning:").count(), 1, "{printed}");
            assert!(printed.contains(ADDRESS), "{printed}");
            assert!(
                printed.contains("Checked 1 tale and 10 pages: 1 warning."),
                "{printed}"
            );
            // build: succeeds, with that one warning.
            let out = run_in(&t.0, &["build", "j"]);
            assert_eq!(code(&out), 0, "{style} {language}: {}", err(&out));
            assert!(t.path("j/_site/tales/welcome/index.html").is_file());
            // With an address, check --strict passes too.
            fs::write(
                t.path("j/agent-tale.yaml"),
                settings.replace(
                    "# address: https://your-journal.example/",
                    "address: https://journal.example/",
                ),
            )
            .unwrap_or_else(|e| panic!("{e}"));
            let out = run_in(&t.0, &["check", "j", "--strict"]);
            assert_eq!(code(&out), 0, "{style} {language}: {}", err(&out));
            // And --strict without one does not: the warning is honest, and stays.
            let t2 = Temp::new("strict");
            assert_eq!(
                code(&run_in(
                    &t2.0,
                    &["new", "j", "--style", style, "--language", language]
                )),
                0
            );
            assert_eq!(code(&run_in(&t2.0, &["check", "j", "--strict"])), 1);
        }
    }
}

// ─── 4. The welcome tale is the approved text, byte for byte ───

const WELCOME_EN: &str = "---
title: Welcome to your journal
description: Your journal is ready. Here is how to write your first tale.
---

This is your journal. Every tale is a plain text file in the `tales` folder, and this is the first one.

## Write a tale

Make a new file in `tales`, such as `my-first-tale.md`. Start it the way this file starts: a title, a date and an author. Then write.

## Link your tales

Put another tale's file name in double square brackets, and the two are linked. The map page shows every link.

## See it, then publish it

- `agent-tale dev` shows your journal on your own machine while you write.
- `agent-tale check` tells you if anything is wrong.
- `agent-tale build` makes the finished site, ready for any web host.

## Let an assistant write too

A coding assistant can write through the door, `agent-tale-mcp`, as its own author. Its tales are marked as an agent's, never as yours.

When you have written your own first tale, delete this one.
";

const WELCOME_TH: &str = "---
title: ยินดีต้อนรับสู่ journal ของคุณ
description: journal ของคุณพร้อมแล้ว นี่คือวิธีเขียน Tale เรื่องแรก
---

นี่คือ journal ของคุณ Tale แต่ละเรื่องคือไฟล์ข้อความธรรมดาในโฟลเดอร์ `tales` และนี่คือเรื่องแรก

## เขียน Tale

สร้างไฟล์ใหม่ใน `tales` เช่น `my-first-tale.md` เริ่มต้นแบบเดียวกับไฟล์นี้ คือมีชื่อเรื่อง วันที่ และผู้เขียน แล้วลงมือเขียน

## ลิงก์ Tale เข้าด้วยกัน

ใส่ชื่อไฟล์ของ Tale อีกเรื่องไว้ในวงเล็บเหลี่ยมสองชั้น ทั้งสองเรื่องก็จะลิงก์ถึงกัน หน้าแผนที่จะแสดงทุกลิงก์

## ดูผลงาน แล้วเผยแพร่

- `agent-tale dev` แสดง journal บนเครื่องของคุณระหว่างที่เขียน
- `agent-tale check` บอกว่ามีอะไรผิดพลาดหรือไม่
- `agent-tale build` สร้างเว็บไซต์ที่เสร็จสมบูรณ์ พร้อมนำไปวางบนโฮสต์ใดก็ได้

## ให้ agent ช่วยเขียนด้วย

ผู้ช่วยเขียนโค้ดสามารถเขียนผ่าน `agent-tale-mcp` ในฐานะผู้เขียนของตัวเอง Tale ของมันจะถูกระบุว่าเป็นของ agent ไม่ใช่ของคุณ

เมื่อคุณเขียน Tale เรื่องแรกของตัวเองแล้ว ให้ลบเรื่องนี้ทิ้ง
";

#[test]
fn the_welcome_tale_is_the_approved_text_byte_for_byte() {
    for (language, approved) in [("en", WELCOME_EN), ("th", WELCOME_TH)] {
        let t = Temp::new("welcome");
        assert_eq!(
            code(&run_in(&t.0, &["new", "j", "--language", language])),
            0
        );
        let written = read(&t.path("j/tales/welcome.md"));
        // The approved text, with the two lines it leaves to new: the date and the author.
        let lines: Vec<&str> = written.lines().collect();
        assert!(
            lines[3].starts_with("date: 20") && lines[3].len() == "date: 2026-12-21".len(),
            "{}",
            lines[3]
        );
        assert_eq!(lines[4], "author: \"your-name\"");
        let without: String = written
            .split_inclusive('\n')
            .enumerate()
            .filter(|(i, _)| *i != 3 && *i != 4)
            .map(|(_, l)| l)
            .collect();
        assert_eq!(without, approved, "{language}");
    }
}

// ─── 5. Bad options: exit code 2, the choices named, nothing written ───

#[test]
fn bad_options_are_refused_with_exit_code_two_and_nothing_written() {
    let t = Temp::new("options");
    let long = "x".repeat(101);
    for (args, says) in [
        (
            vec!["new", "j", "--style", "magazine"],
            "--style must be modern, news or diary, not \"magazine\"",
        ),
        (
            vec!["new", "j", "--language", "fr"],
            "--language must be en or th",
        ),
        (
            vec!["new", "j", "--colour", "red"],
            "unknown option --colour",
        ),
        (vec!["new"], "new needs the folder to make the journal in"),
        (vec!["new", "j", "k"], "more than one folder given (k)"),
        (
            vec!["new", "j", "--title"],
            "--title needs the journal's title after it",
        ),
        (
            vec!["new", "j", "--title", &long],
            "agent-tale.yaml would be refused: title: must be at most 100 characters long",
        ),
        (
            vec!["new", "j", "--title", "two\nlines"],
            "--title must be one line of plain text",
        ),
        (
            vec!["new", "j", "--author", "a\u{7}b"],
            "--author must be one line of plain text",
        ),
    ] {
        let out = run_in(&t.0, &args);
        assert_eq!(code(&out), 2, "{args:?}");
        assert!(err(&out).contains(says), "{args:?}: {}", err(&out));
        assert!(files(&t.0).is_empty(), "{args:?}");
        assert!(!t.path("j").exists() && !t.path("k").exists(), "{args:?}");
    }
    let help = run_in(&t.0, &["--help"]);
    let help = String::from_utf8_lossy(&help.stdout);
    assert!(help.contains(
        "agent-tale new   <folder> [--title <text>] [--author <name>] [--style modern|news|diary]"
    ));
}

// ─── 6. A title and an author with marks in them: they read back the same, shown as letters ───

#[test]
fn a_title_and_an_author_with_marks_read_back_the_same_and_show_as_letters() {
    let t = Temp::new("marks");
    let title = "He said \"hi\": #1 <script>alert(1)</script> \\ back";
    let author = "Ann \"A\": #2 <b>x</b>";
    let out = run_in(&t.0, &["new", "j", "--title", title, "--author", author]);
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert!(
        read(&t.path("j/agent-tale.yaml"))
            .contains("title: \"He said \\\"hi\\\": #1 <script>alert(1)</script> \\\\ back\"\n")
    );
    assert!(
        read(&t.path("j/authors/ann-a-2-bxb.md"))
            .contains("name: \"Ann \\\"A\\\": #2 <b>x</b>\"\n")
    );
    assert!(!err(&out).contains("Put your own name"));
    assert_eq!(code(&run_in(&t.0, &["build", "j"])), 0);
    let home = read(&t.path("j/_site/index.html"));
    assert!(
        home.contains("He said &quot;hi&quot;: #1 &lt;script&gt;alert(1)&lt;/script&gt; \\ back")
    );
    assert!(home.contains("Ann &quot;A&quot;: #2 &lt;b&gt;x&lt;/b&gt;"));
    assert!(!home.contains("<script>alert"));
    // A name of marks only gives no slug: author.md, the name as written.
    let out = run_in(&t.0, &["new", "marks-only", "--author", "~!?"]);
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert!(
        read(&t.path("marks-only/authors/author.md"))
            .starts_with("---\nname: \"~!?\"\nkind: human\n")
    );
    assert!(read(&t.path("marks-only/tales/welcome.md")).contains("\nauthor: \"author\"\n"));
    // A name whose slug is the assistant's does not take its file.
    let out = run_in(&t.0, &["new", "assistant-name", "--author", "Assistant"]);
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert!(t.path("assistant-name/authors/author.md").is_file());
}

// ─── 7. Folder names that are paths ───

#[test]
fn a_folder_name_that_is_a_path_writes_only_inside_the_folder_named() {
    let t = Temp::new("paths");
    fs::create_dir(t.path("work")).unwrap_or_else(|e| panic!("{e}"));
    let work = t.path("work");
    // a/b/c: the parents are made, and the journal is in c.
    assert_eq!(code(&run_in(&work, &["new", "a/b/c"])), 0);
    assert_eq!(files(&work.join("a")), FOUR.map(|f| format!("b/c/{f}")));
    assert!(read(&work.join("a/b/c/agent-tale.yaml")).contains("title: \"C\"\n"));
    // A name with spaces.
    assert_eq!(code(&run_in(&work, &["new", "my journal"])), 0);
    assert!(read(&work.join("my journal/agent-tale.yaml")).contains("title: \"My journal\"\n"));
    // `.` in an empty folder: there, named after the folder.
    fs::create_dir(work.join("here")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(code(&run_in(&work.join("here"), &["new", "."])), 0);
    assert_eq!(files(&work.join("here")), FOUR);
    assert!(read(&work.join("here/agent-tale.yaml")).contains("title: \"Here\"\n"));
    // `.` in a folder that holds anything: refused.
    assert_eq!(code(&run_in(&work, &["new", "."])), 2);
    // `..` out of the current folder: the folder it names, and nothing else.
    let before = files(&t.0).len();
    assert_eq!(code(&run_in(&work, &["new", "../outside"])), 0);
    assert_eq!(files(&t.path("outside")), FOUR);
    assert_eq!(files(&t.0).len(), before + 4);
}

// ─── After the review of #83 ───

#[test]
fn an_empty_title_or_name_is_refused_and_spaces_around_them_are_trimmed() {
    let t = Temp::new("empty");
    for args in [
        vec!["new", "j", "--title", ""],
        vec!["new", "j", "--title", "   "],
        vec!["new", "j", "--author", ""],
        vec!["new", "j", "--author", " \t "],
    ] {
        let out = run_in(&t.0, &args);
        assert_eq!(code(&out), 2, "{args:?}");
        assert!(
            err(&out).contains("is empty; give it some words"),
            "{args:?}: {}",
            err(&out)
        );
        assert!(files(&t.0).is_empty(), "{args:?}");
    }
    let out = run_in(
        &t.0,
        &[
            "new",
            "j",
            "--title",
            "  spaced  ",
            "--author",
            "  Ann Lee  ",
        ],
    );
    assert_eq!(code(&out), 0, "{}", err(&out));
    assert!(read(&t.path("j/agent-tale.yaml")).contains("title: \"spaced\"\n"));
    assert!(read(&t.path("j/authors/ann-lee.md")).contains("name: \"Ann Lee\"\n"));
}

#[test]
fn a_repeated_option_is_refused_naming_it() {
    let t = Temp::new("twice");
    for (args, name) in [
        (
            vec!["new", "j", "--style", "news", "--style", "diary"],
            "--style",
        ),
        (
            vec!["new", "j", "--language=en", "--language", "th"],
            "--language",
        ),
        (vec!["new", "j", "--title", "A", "--title=B"], "--title"),
        (
            vec!["new", "j", "--author", "A", "--author", "B"],
            "--author",
        ),
    ] {
        let out = run_in(&t.0, &args);
        assert_eq!(code(&out), 2, "{args:?}");
        assert!(
            err(&out).contains(&format!("{name} is given twice; give it once")),
            "{}",
            err(&out)
        );
        assert!(files(&t.0).is_empty());
    }
}

#[test]
fn a_name_or_title_that_yaml_would_read_as_something_else_makes_a_journal_that_builds() {
    for value in ["True", "Null", "No", "123", "~"] {
        let t = Temp::new("yaml");
        let out = run_in(&t.0, &["new", "j", "--title", value, "--author", value]);
        assert_eq!(code(&out), 0, "{value}: {}", err(&out));
        assert!(
            read(&t.path("j/agent-tale.yaml")).contains(&format!("title: \"{value}\"\n")),
            "{value}"
        );
        let out = run_in(&t.0, &["check", "j"]);
        assert_eq!(code(&out), 0, "{value}: {}", err(&out));
        assert_eq!(
            err(&out).matches("warning:").count(),
            1,
            "{value}: {}",
            err(&out)
        );
        assert_eq!(code(&run_in(&t.0, &["build", "j"])), 0, "{value}");
    }
}

#[test]
fn a_thai_and_an_accented_name_keep_their_letters_and_the_welcome_tale_finds_its_author() {
    for (name, slug) in [("สมชาย ใจดี", "สมชาย-ใจดี"), ("José María", "josé-maría")]
    {
        let t = Temp::new("letters");
        let out = run_in(&t.0, &["new", "j", "--author", name]);
        assert_eq!(code(&out), 0, "{name}: {}", err(&out));
        assert!(t.path(&format!("j/authors/{slug}.md")).is_file(), "{name}");
        assert!(read(&t.path("j/tales/welcome.md")).contains(&format!("\nauthor: \"{slug}\"\n")));
        // The welcome tale finds its author: no warning but the address.
        let out = run_in(&t.0, &["check", "j"]);
        assert_eq!(code(&out), 0, "{name}: {}", err(&out));
        assert_eq!(
            err(&out).matches("warning:").count(),
            1,
            "{name}: {}",
            err(&out)
        );
        assert_eq!(code(&run_in(&t.0, &["build", "j"])), 0);
        let authors = read(&t.path("j/_site/authors/index.html"));
        assert!(
            authors.contains(&format!("<a href=\"/authors/{slug}/\">{name}</a>")),
            "{name}"
        );
        assert!(
            t.path(&format!("j/_site/authors/{slug}/index.html"))
                .is_file(),
            "{name}"
        );
        let welcome = read(&t.path("j/_site/tales/welcome/index.html"));
        assert!(
            welcome.contains(&format!("<a href=\"/authors/{slug}/\">{name}</a>")),
            "{name}"
        );
    }
}

#[test]
fn a_thai_journal_s_line_and_authors_words_are_in_thai() {
    let t = Temp::new("thai-words");
    assert_eq!(code(&run_in(&t.0, &["new", "j", "--language", "th"])), 0);
    assert!(
        read(&t.path("j/agent-tale.yaml"))
            .contains("description: \"journal ของ Tale โดยคนและ agent\"\n")
    );
    assert!(
        read(&t.path("j/authors/your-name.md")).ends_with("---\nแนะนำตัวคุณสั้น ๆ สำหรับหน้าผู้เขียน\n")
    );
    assert!(
        read(&t.path("j/authors/assistant.md"))
            .ends_with("---\nผู้ช่วยที่เขียนผ่าน agent-tale-mcp ในฐานะผู้เขียนของตัวเอง\n")
    );
    let t = Temp::new("en-words");
    assert_eq!(code(&run_in(&t.0, &["new", "j"])), 0);
    assert!(
        read(&t.path("j/agent-tale.yaml"))
            .contains("description: \"A journal of tales, by people and agents.\"\n")
    );
}
