//! `agent-tale new <folder>`: a journal a person can build at once (rust-09e). Just enough to start:
//! its settings, the person and an assistant as authors, and a welcome tale.
//!
//! It never writes over anything: the folder must be missing or empty, and every file is made
//! with `create_new`. It writes only inside the folder it is given (making the folder, and its
//! parents, if they are missing). It runs nothing, reaches nothing, and reads nothing about the
//! person: no name, no git, no environment. Every value is checked with the core's own rules
//! before the first file is written. If writing fails part way, it says what was written and
//! stops; it deletes nothing.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use agent_tale_core::{Date, parse_author, parse_settings, parse_tale, slug_from_title};

pub const STYLES: [&str; 3] = ["modern", "news", "diary"];
pub const LANGUAGES: [&str; 2] = ["en", "th"];

/// What `new` was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub folder: PathBuf,
    pub title: Option<String>,
    pub author: Option<String>,
    pub style: String,
    pub language: String,
}

/// Why `new` did not make a journal. `Usage` is the command used wrongly, or a folder that is
/// not empty (exit code 2); `Failed` is the machine refusing part way (exit code 1).
#[derive(Debug)]
pub enum Refused {
    Usage(String),
    Failed { written: Vec<String>, why: String },
}

/// What `new` made: the folder as given, and each file, in the order written.
#[derive(Debug)]
pub struct Made {
    pub folder: PathBuf,
    pub files: Vec<String>,
    pub author_file: String,
    pub author_given: bool,
}

/// Read `new`'s arguments (after the word `new`), by hand, as the other commands are.
pub fn parse(args: &[String]) -> Result<Request, String> {
    let mut folder: Option<PathBuf> = None;
    let mut title = None;
    let mut author = None;
    let mut style = "modern".to_owned();
    let mut language = "en".to_owned();
    let mut seen: Vec<String> = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (arg.as_str(), None),
        };
        if matches!(name, "--title" | "--author" | "--style" | "--language") {
            if seen.iter().any(|s| s == name) {
                return Err(format!("{name} is given twice; give it once"));
            }
            seen.push(name.to_owned());
        }
        let mut value = |name: &str, what: &str| -> Result<String, String> {
            match inline.clone().or_else(|| rest.next().cloned()) {
                Some(v) if !v.starts_with("--") => Ok(v),
                _ => Err(format!("{name} needs {what} after it")),
            }
        };
        match name {
            "--title" => title = Some(value("--title", "the journal's title")?),
            "--author" => author = Some(value("--author", "your name")?),
            "--style" => {
                let v = value("--style", "a style")?;
                if !STYLES.contains(&v.as_str()) {
                    return Err(format!("--style must be modern, news or diary, not {v:?}"));
                }
                style = v;
            }
            "--language" => {
                let v = value("--language", "a language")?;
                if !LANGUAGES.contains(&v.as_str()) {
                    return Err(format!(
                        "--language must be en or th, the languages the welcome tale is written in, not {v:?}"
                    ));
                }
                language = v;
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(format!("unknown option {arg}"));
            }
            _ if folder.is_some() => {
                return Err(format!("more than one folder given ({arg})"));
            }
            _ if arg.is_empty() => return Err("the folder's name is empty".to_owned()),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let folder = folder.ok_or_else(|| "new needs the folder to make the journal in".to_owned())?;
    Ok(Request {
        folder,
        title,
        author,
        style,
        language,
    })
}

/// The journal's files, each by its path in the folder, with its text: checked, not written.
pub struct Files {
    pub files: Vec<(String, String)>,
    pub author_file: String,
}

/// A folder's name made readable: `my-journal` gives "My journal".
fn readable(name: &str) -> String {
    let words: String = name
        .chars()
        .map(|c| if c == '-' || c == '_' { ' ' } else { c })
        .collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "My journal".to_owned(),
    }
}

/// The folder's own name, for a title: the last part of the path as given, or of the folder
/// itself when the path ends in `.` or `..`.
fn folder_name(folder: &Path) -> String {
    let named = folder.file_name().map(|n| n.to_string_lossy().into_owned());
    match named {
        Some(n) if n != "." && n != ".." => n,
        _ => folder
            .canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default(),
    }
}

/// Text written as a YAML string in double quotes, so it reads back as the same text.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{FEFF}') => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value of one line: no line break and no other control character.
fn one_line(option: &str, text: &str) -> Result<(), String> {
    if text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(format!(
            "{option} must be one line of plain text: it holds a line break or another control character"
        ));
    }
    Ok(())
}

/// The person's file name: their name as the engine makes a slug, whatever its letters (Vashira,
/// 21 Dec): "สมชาย ใจดี" gives `สมชาย-ใจดี`. `author` when the slug is empty (marks only), or when
/// it is the assistant's, so the two files never meet.
fn author_slug(name: &str) -> String {
    match slug_from_title(name) {
        Some(slug) if slug != "assistant" => slug,
        _ => "author".to_owned(),
    }
}

/// Today, as a tale's date (`2026-12-21`), in UTC: the day `new` was run.
fn today() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    let (y, m, d) = Date::from_millisecond(ms).map_or((1970, 1, 1), Date::ymd);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The journal's line and the authors' words, in English and in Thai (Vashira, 21 Dec).
fn words(language: &str) -> (&'static str, &'static str, &'static str) {
    if language == "th" {
        (
            "journal ของ Tale โดยคนและ agent",
            "แนะนำตัวคุณสั้น ๆ สำหรับหน้าผู้เขียน",
            "ผู้ช่วยที่เขียนผ่าน agent-tale-mcp ในฐานะผู้เขียนของตัวเอง",
        )
    } else {
        (
            "A journal of tales, by people and agents.",
            "A line about who you are, for the authors page.",
            "An assistant that writes through the door, as its own author.",
        )
    }
}

const WELCOME_EN: &str = "This is your journal. Every tale is a plain text file in the `tales` folder, and this is the first one.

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

const WELCOME_TH: &str = "นี่คือ journal ของคุณ Tale แต่ละเรื่องคือไฟล์ข้อความธรรมดาในโฟลเดอร์ `tales` และนี่คือเรื่องแรก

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

/// The welcome tale's title, description and text, in the journal's language.
fn welcome(language: &str) -> (&'static str, &'static str, &'static str) {
    if language == "th" {
        (
            "ยินดีต้อนรับสู่ journal ของคุณ",
            "journal ของคุณพร้อมแล้ว นี่คือวิธีเขียน Tale เรื่องแรก",
            WELCOME_TH,
        )
    } else {
        (
            "Welcome to your journal",
            "Your journal is ready. Here is how to write your first tale.",
            WELCOME_EN,
        )
    }
}

/// Every file of the new journal, made from the request and checked by the core's own rules:
/// a value the settings file or an author's file would refuse is refused here, in their words.
pub fn compose(request: &Request, today: &str) -> Result<Files, String> {
    let title = request.title.as_deref().map_or_else(
        || readable(&folder_name(&request.folder)),
        |t| t.trim().to_owned(),
    );
    let name = request
        .author
        .as_deref()
        .map_or_else(|| "Your Name".to_owned(), |a| a.trim().to_owned());
    for (option, value) in [("--title", &title), ("--author", &name)] {
        if value.is_empty() {
            return Err(format!("{option} is empty; give it some words"));
        }
        one_line(option, value)?;
    }
    let slug = if request.author.is_some() {
        author_slug(&name)
    } else {
        "your-name".to_owned()
    };
    let th = request.language == "th";
    let (description, person_words, assistant_words) = words(&request.language);
    let (tales, authors, map) = if th {
        ("Tale", "ผู้เขียน", "แผนที่")
    } else {
        ("Tales", "Authors", "Map")
    };
    let series = if th { "ซีรีส์" } else { "Series" };

    let mut settings = String::new();
    settings.push_str(
        "# This journal's settings. Every setting is explained in Agent-Tale's docs/journal.md.\n",
    );
    let _ = writeln!(settings, "title: {}", quoted(&title));
    let _ = writeln!(settings, "description: {}", quoted(description));
    let _ = writeln!(settings, "language: {}", request.language);
    settings.push_str("# The journal's address on the web, when you publish it: with it, the build adds the feed,\n");
    settings.push_str("# the sitemap, canonical links and share tags.\n");
    settings.push_str("# address: https://your-journal.example/\n");
    settings.push_str("menu:\n");
    let _ = writeln!(settings, "  - {{ label: {}, to: /tales/ }}", quoted(tales));
    let _ = writeln!(
        settings,
        "  - {{ label: {}, to: /authors/ }}",
        quoted(authors)
    );
    let _ = writeln!(settings, "  - {{ label: {}, to: /graph/ }}", quoted(map));
    let _ = writeln!(
        settings,
        "  # When the journal has a series: - {{ label: {}, to: /series/ }}",
        quoted(series)
    );
    if request.style != "modern" {
        let _ = writeln!(settings, "theme:\n  style: {}", request.style);
    }
    let read = parse_settings(&settings);
    if let Some(issue) = read.errors.first() {
        return Err(format!(
            "agent-tale.yaml would be refused: {}",
            issue.describe()
        ));
    }
    if read.settings.as_ref().map(|s| s.title.as_str()) != Some(title.as_str()) {
        return Err("the title does not read back as written".to_owned());
    }

    let person_file = format!("authors/{slug}.md");
    let person = format!(
        "---\nname: {}\nkind: human\n---\n{person_words}\n",
        quoted(&name)
    );
    match parse_author(&person_file, &person) {
        Ok(a) if a.name == name => {}
        Ok(_) => return Err("the name does not read back as written".to_owned()),
        Err(e) => return Err(format!("{person_file} would be refused: {}", describe(&e))),
    }
    let assistant = format!("---\nname: Assistant\nkind: agent\n---\n{assistant_words}\n");

    let (w_title, w_description, w_body) = welcome(&request.language);
    let tale = format!(
        "---\ntitle: {w_title}\ndescription: {w_description}\ndate: {today}\nauthor: {}\n---\n\n{w_body}",
        quoted(&slug)
    );
    if let Err(e) = parse_tale("welcome.md", &tale).frontmatter {
        return Err(format!(
            "tales/welcome.md would be refused: {}",
            describe(&e)
        ));
    }
    Ok(Files {
        files: vec![
            ("agent-tale.yaml".to_owned(), settings),
            (person_file.clone(), person),
            ("authors/assistant.md".to_owned(), assistant),
            ("tales/welcome.md".to_owned(), tale),
        ],
        author_file: person_file,
    })
}

fn describe(e: &agent_tale_core::FrontmatterError) -> String {
    match e {
        agent_tale_core::FrontmatterError::Unreadable(why) => why.clone(),
        agent_tale_core::FrontmatterError::Invalid { issues, .. } => issues
            .iter()
            .map(agent_tale_core::Issue::describe)
            .collect::<Vec<_>>()
            .join("; "),
    }
}

/// The folder may be missing, or there and empty; never a file, a link, or a folder holding
/// anything at all, hidden files included.
fn folder_is_free(folder: &Path) -> Result<bool, String> {
    let shown = folder.display();
    match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{shown} cannot be read: {e}")),
        Ok(m) if m.file_type().is_symlink() => Err(format!(
            "{shown} is a link; new writes only into a folder of its own, never through a link"
        )),
        Ok(m) if !m.is_dir() => Err(format!(
            "{shown} is a file, not a folder; nothing was written"
        )),
        Ok(_) => {
            let mut entries =
                fs::read_dir(folder).map_err(|e| format!("{shown} cannot be read: {e}"))?;
            if entries.next().is_some() {
                return Err(format!(
                    "{shown} is not empty; new never writes over anything, so nothing was written"
                ));
            }
            Ok(true)
        }
    }
}

/// Make the journal: check everything, then write each file, never over one.
pub fn make(request: &Request) -> Result<Made, Refused> {
    let files = compose(request, &today()).map_err(Refused::Usage)?;
    let exists = folder_is_free(&request.folder).map_err(Refused::Usage)?;
    let mut written: Vec<String> = Vec::new();
    let fail = |written: &[String], why: String| Refused::Failed {
        written: written.to_vec(),
        why,
    };
    if !exists {
        fs::create_dir_all(&request.folder)
            .map_err(|e| fail(&written, format!("the folder could not be made: {e}")))?;
        // Made just now, by this run: it must still be an empty folder of its own.
        folder_is_free(&request.folder).map_err(|why| fail(&written, why))?;
    }
    for dir in ["authors", "tales"] {
        fs::create_dir(request.folder.join(dir))
            .map_err(|e| fail(&written, format!("{dir}/ could not be made: {e}")))?;
    }
    for (path, text) in &files.files {
        let target = request.folder.join(path);
        let result = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()));
        if let Err(e) = result {
            return Err(fail(&written, format!("{path} could not be written: {e}")));
        }
        written.push(path.clone());
    }
    Ok(Made {
        folder: request.folder.clone(),
        files: written,
        author_file: files.author_file,
        author_given: request.author.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_s_name_is_made_readable() {
        assert_eq!(readable("my-journal"), "My journal");
        assert_eq!(readable("field_notes 2027"), "Field notes 2027");
        assert_eq!(readable("--"), "My journal");
        assert_eq!(readable("บันทึก"), "บันทึก");
    }

    #[test]
    fn a_name_gives_a_file_name_or_author() {
        assert_eq!(author_slug("Ann Lee"), "ann-lee");
        assert_eq!(author_slug("José María"), "josé-maría");
        assert_eq!(author_slug("สมชาย ใจดี"), "สมชาย-ใจดี");
        assert_eq!(author_slug("Assistant"), "author");
        assert_eq!(author_slug("!!!"), "author");
    }
}
