//! The look of the sign-in pages: the one place a colour, a font or a measure lives. The pages
//! (`pages.rs`) hold the words and the classes; this holds the stylesheet and the files it needs.
//! A look cannot change a page's HTML, so not its words or its form. A stylesheet can still hide,
//! move and add to what a person sees, so a look is trusted as far as the door itself is.
//!
//! The door has a look of its own, built in. An owner may give a folder that holds theirs
//! (`AGENT_TALE_DOOR_LOOK`, rust-07f). The folder is read once, at start, and never again. Its
//! rules are in `docs/door.md`. A folder that breaks one stops the door: the built-in look is
//! never used in its place, so an owner does not hear of it from a visitor.
//!
//! The files are served by the door itself, from one address part that is a hash of all of them,
//! so a browser may keep them for a year: change any file and every address changes. A
//! stylesheet asks for its files by name, beside itself.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

use bytes::Bytes;

use crate::seal;

/// Where the files are served from.
pub const PREFIX: &str = "/look/";
const STYLESHEET: &str = "sign-in.css";
const STYLESHEET_TYPE: &str = "text/css; charset=utf-8";

/// A file over this, the stylesheet apart, has a count in all as well (`remote.rs`).
const BIG: usize = 8 * 1024;

// What a folder may hold.
const STYLESHEET_BYTES: usize = 64 * 1024;
const FILE_BYTES: usize = 256 * 1024;
const ALL_BYTES: usize = 1024 * 1024;
const FILES: usize = 16;
const NAME_LETTERS: usize = 64;
/// The files beside the stylesheet, by the ending of the name.
const TYPES: [(&str, &str); 4] = [
    (".woff2", "font/woff2"),
    (".svg", "image/svg+xml"),
    (".png", "image/png"),
    (".txt", "text/plain; charset=utf-8"),
];

/// The door's own look, the default theme's `modern` style. The font and its licence are that
/// theme's own files, so the repo keeps one copy.
const CSS: &[u8] = include_bytes!("look/sign-in.css");
const FONT: &[u8] = include_bytes!(
    "../../../agent-tale-render/themes/default/assets/style-modern/instrument-sans.woff2"
);
const FONT_LICENCE: &[u8] =
    include_bytes!("../../../agent-tale-render/themes/default/assets/style-modern/OFL.txt");

/// One file of a look.
#[derive(Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub content_type: &'static str,
    pub body: Bytes,
}

impl File {
    /// Big enough to be worth a count in all. The stylesheet never is: without it a page is bare.
    pub fn is_big(&self) -> bool {
        self.body.len() > BIG && self.name != STYLESHEET
    }
}

/// Its size, not its bytes.
impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({} bytes)", self.name, self.body.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// `/look/<hash of the files>/`.
    folder: String,
    files: Vec<File>,
}

impl Look {
    pub fn built_in() -> Self {
        Self::of_built_in(CSS, FONT, FONT_LICENCE)
    }

    fn of_built_in(css: &'static [u8], font: &'static [u8], licence: &'static [u8]) -> Self {
        let file = |name: &str, content_type, body| File {
            name: name.to_owned(),
            content_type,
            body: Bytes::from_static(body),
        };
        let files = vec![
            file(STYLESHEET, STYLESHEET_TYPE, css),
            file("instrument-sans.woff2", "font/woff2", font),
            file("OFL.txt", "text/plain; charset=utf-8", licence),
        ];
        // The files' own hashes, side by side, so no byte can move from one file to the next.
        // Their names are the program's, and do not change without the stylesheet changing too.
        let hashes: Vec<u8> = files.iter().flat_map(|f| seal::hash(&f.body)).collect();
        Self::at(&hashes, files)
    }

    /// The look in an owner's folder. The error is the rest of a sentence that starts with the
    /// setting's name: it names the file, and never the folder.
    pub fn read(folder: &Path) -> Result<Self, String> {
        if !folder.is_absolute() {
            return Err("must be the full path of a folder, such as /look".to_owned());
        }
        let names = names(folder)?;
        let mut files: Vec<File> = Vec::new();
        let mut all = 0;
        for name in &names {
            let file = read_file(folder, name)?;
            all += file.body.len();
            if all > ALL_BYTES {
                return Err(format!(
                    "{} takes the folder over {} MB, the most a look holds in all",
                    file.name,
                    ALL_BYTES / (1024 * 1024)
                ));
            }
            files.push(file);
        }
        check_stylesheet(&files)?;
        // The names are the owner's, so the address covers them too. `names` is in order, so the
        // same files make the same address however the disk lists them.
        let hashes: Vec<u8> = files
            .iter()
            .flat_map(|f| [seal::hash(&f.name), seal::hash(&f.body)])
            .flatten()
            .collect();
        Ok(Self::at(&hashes, files))
    }

    fn at(hashes: &[u8], files: Vec<File>) -> Self {
        let folder = format!("{PREFIX}{}/", seal::text(&seal::hash(hashes)[..12]));
        Self { folder, files }
    }

    /// The address a page links to.
    pub fn stylesheet(&self) -> String {
        format!("{}{STYLESHEET}", self.folder)
    }

    /// The file at this address, if it is one.
    pub fn file(&self, path: &str) -> Option<&File> {
        let name = path.strip_prefix(&self.folder)?;
        self.files.iter().find(|f| f.name == name)
    }
}

/// A name from the disk or the stylesheet, fit to print: one line, and not without end.
fn shown(name: &str) -> String {
    name.chars()
        .take(80)
        .collect::<String>()
        .escape_default()
        .to_string()
}

/// The folder's names in order, those that start with a dot left out. However much the folder
/// holds, no more than one name past the limit is kept.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let unreadable = |e: io::Error| format!("the folder cannot be read ({})", e.kind());
    let mut names: BTreeSet<OsString> = BTreeSet::new();
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        let name = entry.map_err(unreadable)?.file_name();
        if name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        names.insert(name);
        if names.len() > FILES + 1 {
            names.pop_last();
        }
    }
    if let Some(one_more) = names.iter().nth(FILES) {
        return Err(format!(
            "{} is one file too many: a look holds {FILES} at most",
            shown(&one_more.to_string_lossy())
        ));
    }
    if !names.contains(&OsString::from(STYLESHEET)) {
        return Err(format!("{STYLESHEET} is missing: a look must have it"));
    }
    names
        .into_iter()
        .map(|name| {
            let lossy = name.to_string_lossy();
            let proper = lossy.len() <= NAME_LETTERS
                && lossy.starts_with(|c: char| c.is_ascii_alphanumeric())
                && lossy
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
            match name.to_str() {
                Some(name) if proper => Ok(name.to_owned()),
                _ => Err(format!(
                    "{} is not a name a look may use: up to {NAME_LETTERS} of A-Z, a-z, 0-9, dot, \
                     hyphen and underscore, starting with a letter or a digit",
                    shown(&lossy)
                )),
            }
        })
        .collect()
}

/// One file, if it is a plain file, of a kind a look holds, and small enough. Its size is looked
/// at before it is read, and no more than the limit is read.
fn read_file(folder: &Path, name: &str) -> Result<File, String> {
    let path = folder.join(name);
    let unreadable = |e: io::Error| format!("{name} cannot be read ({})", e.kind());
    // Not followed: a link is refused, wherever it points.
    let about = fs::symlink_metadata(&path).map_err(unreadable)?;
    let plain = "a look holds plain files only";
    if about.is_symlink() {
        return Err(format!("{name} is a link: {plain}"));
    }
    if about.is_dir() {
        return Err(format!("{name} is a folder: {plain}"));
    }
    if !about.is_file() {
        return Err(format!("{name} is not a plain file: {plain}"));
    }
    let (content_type, most) = if name == STYLESHEET {
        (STYLESHEET_TYPE, STYLESHEET_BYTES)
    } else {
        let Some((_, content_type)) = TYPES.iter().find(|(end, _)| name.ends_with(end)) else {
            return Err(format!(
                "{name} is not a kind of file a look holds: beside {STYLESHEET}, only .woff2, \
                 .svg, .png and .txt"
            ));
        };
        (*content_type, FILE_BYTES)
    };
    let too_big = || format!("{name} is larger than {} KB", most / 1024);
    if about.len() > most as u64 {
        return Err(too_big());
    }
    let mut body = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(most as u64 + 1).read_to_end(&mut body))
        .map_err(unreadable)?;
    // It may have grown since it was looked at.
    if body.len() > most {
        return Err(too_big());
    }
    Ok(File {
        name: name.to_owned(),
        content_type,
        body: body.into(),
    })
}

/// A help to the owner, so that a typo is found at start and not by a visitor: no `@import`, and
/// every `url(…)` names a file of the folder. It is not a CSS parser, so it reads comments too,
/// and it is not the fence: the pages' security header is.
fn check_stylesheet(files: &[File]) -> Result<(), String> {
    let css = files.iter().find(|f| f.name == STYLESHEET);
    let Some(Ok(css)) = css.map(|f| std::str::from_utf8(&f.body)) else {
        return Err(format!("{STYLESHEET} is not UTF-8 text"));
    };
    // Lower case byte for byte, so a place found in one is the same place in the other.
    let lower = css.to_ascii_lowercase();
    if lower.contains("@import") {
        return Err(format!(
            "{STYLESHEET} has an @import: a look's styles are all in that one file"
        ));
    }
    for (at, found) in lower.match_indices("url(") {
        let asked = css[at + found.len()..]
            .split(')')
            .next()
            .unwrap_or_default()
            .trim();
        let name = ['"', '\'']
            .iter()
            .find_map(|&q| asked.strip_prefix(q)?.strip_suffix(q))
            .unwrap_or(asked);
        if !files.iter().any(|f| f.name == name) {
            return Err(format!(
                "{STYLESHEET} asks for a file that is not in the folder: url({})",
                shown(asked)
            ));
        }
    }
    Ok(())
}

/// Folders of made-up looks, for tests.
#[cfg(test)]
pub mod for_tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder of its own, gone when dropped.
    pub struct Folder(PathBuf);

    impl Folder {
        pub fn with(files: &[(&str, &[u8])]) -> Self {
            static MADE: AtomicU32 = AtomicU32::new(0);
            let at = std::env::temp_dir().join(format!(
                "agent-tale-look-{}-{}",
                std::process::id(),
                MADE.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&at);
            fs::create_dir(&at).unwrap_or_else(|e| panic!("{e}"));
            let folder = Self(at);
            for (name, body) in files {
                folder.write(name, body);
            }
            folder
        }

        pub fn write(&self, name: &str, body: &[u8]) {
            fs::write(self.0.join(name), body).unwrap_or_else(|e| panic!("{e}"));
        }

        pub fn path(&self) -> &Path {
            &self.0
        }

        pub fn setting(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::for_tests::Folder;
    use super::*;

    const SMALL: &[u8] = b"body { background: url(\"dot.svg\"); }";
    const SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

    fn good() -> Folder {
        Folder::with(&[("sign-in.css", SMALL), ("dot.svg", SVG)])
    }

    fn refused(folder: &Folder) -> String {
        match Look::read(folder.path()) {
            Ok(look) => panic!("taken: {look:?}"),
            Err(why) => why,
        }
    }

    #[test]
    fn a_file_s_address_changes_when_its_content_does() {
        let built = Look::built_in();
        for other in [
            Look::of_built_in(b"a{}", FONT, FONT_LICENCE),
            Look::of_built_in(CSS, b"another font", FONT_LICENCE),
            Look::of_built_in(CSS, FONT, b"another licence"),
        ] {
            assert_ne!(built.stylesheet(), other.stylesheet());
            let old = built.stylesheet().replace(STYLESHEET, "");
            for file in &other.files {
                assert!(built.file(&format!("{old}{}", file.name)).is_some());
                assert!(other.file(&format!("{old}{}", file.name)).is_none());
            }
        }
        assert_eq!(built.stylesheet(), Look::built_in().stylesheet());
        // A byte moved from one file to the next is another look.
        assert_ne!(
            Look::of_built_in(b"ab", b"c", b"").stylesheet(),
            Look::of_built_in(b"a", b"bc", b"").stylesheet()
        );
    }

    /// The built-in look keeps the address it had before a folder could be given: a hash of
    /// what its files hold.
    #[test]
    fn the_built_in_look_s_address_is_of_what_its_files_hold() {
        let hashes = [CSS, FONT, FONT_LICENCE].map(seal::hash).concat();
        let folder = seal::text(&seal::hash(hashes)[..12]);
        assert_eq!(
            Look::built_in().stylesheet(),
            format!("/look/{folder}/sign-in.css")
        );
    }

    #[test]
    fn a_folder_s_address_covers_the_names_too() {
        let read = |folder: &Folder| {
            Look::read(folder.path())
                .unwrap_or_else(|e| panic!("{e}"))
                .stylesheet()
        };
        let one = read(&good());
        // The same files, written in the other order: the same address.
        assert_eq!(
            read(&Folder::with(&[("dot.svg", SVG), ("sign-in.css", SMALL)])),
            one
        );
        let with = |name: &str| {
            Folder::with(&[("sign-in.css", SMALL), ("dot.svg", SVG), (name, b"licence")])
        };
        // A file renamed, its contents and every other file the same.
        assert_ne!(read(&with("OFL.txt")), read(&with("LICENCE.txt")));
        assert_ne!(read(&with("OFL.txt")), one);
        assert_eq!(read(&with("OFL.txt")), read(&with("OFL.txt")));
    }

    #[test]
    fn only_its_own_files_are_served() {
        let look = Look::built_in();
        let css = look.stylesheet();
        let folder = css.strip_suffix(STYLESHEET).unwrap_or_default();
        assert!(folder.starts_with(PREFIX) && folder.len() == PREFIX.len() + 17);
        assert!(look.file(&css).is_some());
        for wrong in [
            "",
            PREFIX,
            folder,
            "/look/sign-in.css",
            &format!("{folder}../sign-in.css"),
            &format!("{folder}sign-in.css/"),
            &format!("{folder}pages.rs"),
            "/look/AAAAAAAAAAAAAAAA/sign-in.css",
        ] {
            assert!(look.file(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn what_a_folder_may_hold_is_taken_and_dot_names_are_not_looked_at() {
        let full = vec![b'x'; FILE_BYTES];
        let css = [
            b"/* a */ @font-face { src: URL( 'f.woff2' ) } a { b: url(p.png) }".to_vec(),
            vec![b' '; STYLESHEET_BYTES],
        ]
        .concat();
        let folder = Folder::with(&[
            ("sign-in.css", &css[..STYLESHEET_BYTES]),
            ("f.woff2", &full),
            ("p.png", &full),
            ("A-b_c.2.svg", SVG),
            ("OFL.txt", b"licence"),
            (".DS_Store", b"x"),
            (".gitattributes", b"x"),
        ]);
        fs::create_dir(folder.path().join(".git")).unwrap_or_else(|e| panic!("{e}"));
        let long = format!("{}.txt", "n".repeat(NAME_LETTERS - 4));
        folder.write(&long, b"");
        let look = Look::read(folder.path()).unwrap_or_else(|e| panic!("{e}"));
        let mut kinds: Vec<(&str, &str)> = look
            .files
            .iter()
            .map(|f| (f.name.as_str(), f.content_type))
            .collect();
        kinds.sort_unstable();
        assert_eq!(
            kinds,
            [
                ("A-b_c.2.svg", "image/svg+xml"),
                ("OFL.txt", "text/plain; charset=utf-8"),
                ("f.woff2", "font/woff2"),
                (long.as_str(), "text/plain; charset=utf-8"),
                ("p.png", "image/png"),
                ("sign-in.css", "text/css; charset=utf-8"),
            ]
        );
        // Sixteen files are taken.
        let folder = good();
        for n in 0..FILES - 2 {
            folder.write(&format!("{n:02}.txt"), b"x");
        }
        assert!(Look::read(folder.path()).is_ok());
    }

    #[test]
    fn each_rule_broken_names_the_file() {
        // No stylesheet.
        let why = refused(&Folder::with(&[("dot.svg", SVG)]));
        assert_eq!(why, "sign-in.css is missing: a look must have it");
        // Not UTF-8.
        let folder = good();
        folder.write("sign-in.css", b"a { } \xff");
        assert_eq!(refused(&folder), "sign-in.css is not UTF-8 text");
        // The stylesheet too large.
        folder.write("sign-in.css", &vec![b' '; STYLESHEET_BYTES + 1]);
        assert_eq!(refused(&folder), "sign-in.css is larger than 64 KB");
        // Another kind of file, and endings are as written.
        for name in ["site.css", "run.js", "page.html", "README", "SKY.SVG"] {
            let folder = good();
            folder.write(name, b"x");
            let why = refused(&folder);
            assert!(
                why.starts_with(&format!("{name} is not a kind of file")),
                "{why}"
            );
        }
        // One file too large.
        let folder = good();
        folder.write("big.png", &vec![0; FILE_BYTES + 1]);
        assert_eq!(refused(&folder), "big.png is larger than 256 KB");
        // All together too large: four full files, and the two of `good` besides.
        let folder = good();
        for n in 1..=5 {
            folder.write(&format!("{n}.png"), &vec![0; FILE_BYTES]);
        }
        let why = refused(&folder);
        assert!(why.starts_with("5.png takes the folder over 1 MB"), "{why}");
        // A seventeenth file: the last of them by name.
        let folder = good();
        for n in 0..FILES - 1 {
            folder.write(&format!("{n:02}.txt"), b"x");
        }
        assert_eq!(
            refused(&folder),
            "sign-in.css is one file too many: a look holds 16 at most"
        );
        // Names.
        let long = format!("{}.txt", "n".repeat(NAME_LETTERS - 3));
        for name in ["a b.svg", "-a.svg", "_a.svg", "é.svg", "a(1).png", &long] {
            let folder = good();
            folder.write(name, b"x");
            let why = refused(&folder);
            assert!(why.starts_with(&shown(name)), "{why}");
            assert!(why.contains("is not a name a look may use"), "{why}");
        }
        // A sub-folder, whatever it is called.
        for name in ["fonts", "fonts.svg"] {
            let folder = good();
            fs::create_dir(folder.path().join(name)).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(
                refused(&folder),
                format!("{name} is a folder: a look holds plain files only")
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_refused_wherever_it_points() {
        let link = |folder: &Folder, to: &Path, name: &str| {
            std::os::unix::fs::symlink(to, folder.path().join(name))
                .unwrap_or_else(|e| panic!("{e}"));
        };
        let outside = good();
        for (name, to) in [
            ("out.svg", outside.path().join("dot.svg")),
            ("in.svg", Path::new("dot.svg").to_owned()),
            ("gone.svg", Path::new("/nowhere").to_owned()),
        ] {
            let folder = good();
            link(&folder, &to, name);
            assert_eq!(
                refused(&folder),
                format!("{name} is a link: a look holds plain files only")
            );
        }
        // The stylesheet too.
        let folder = Folder::with(&[("dot.svg", SVG)]);
        link(&folder, &outside.path().join("sign-in.css"), "sign-in.css");
        assert!(refused(&folder).starts_with("sign-in.css is a link"));
        // The folder named in the setting may itself be a link: it is what the owner named.
        let to = good();
        let around = Folder::with(&[]);
        link(&around, to.path(), "look");
        assert!(Look::read(&around.path().join("look")).is_ok());
    }

    #[test]
    fn a_folder_that_is_none_is_refused_without_its_path() {
        let folder = good();
        for (path, why) in [
            (Path::new("look"), "must be the full path of a folder"),
            (&folder.path().join("nowhere"), "the folder cannot be read"),
            (&folder.path().join("dot.svg"), "the folder cannot be read"),
        ] {
            let said = Look::read(path).map(|_| ()).err().unwrap_or_default();
            assert!(said.starts_with(why), "{said}");
            assert!(!said.contains(&folder.setting()), "{said}");
        }
    }

    #[test]
    fn a_stylesheet_asks_for_its_own_files_only() {
        let with = |css: &str| {
            let folder = good();
            folder.write("sign-in.css", css.as_bytes());
            Look::read(folder.path()).map(|_| ())
        };
        for good in [
            "a{b:url(dot.svg)}",
            "a{b:url( \"dot.svg\" )}",
            "a{b:url('dot.svg'), url(sign-in.css)}",
            "a{content:\"no address\"}",
        ] {
            assert_eq!(with(good), Ok(()), "{good}");
        }
        for (css, asked) in [
            ("a{b:url(dot.sgv)}", "url(dot.sgv)"),
            ("a{b:URL(\"Dot.svg\")}", "url(\\\"Dot.svg\\\")"),
            ("a{b:url(dot.svg#a)}", "url(dot.svg#a)"),
            ("a{b:url(./dot.svg)}", "url(./dot.svg)"),
            ("a{b:url(/look/x/dot.svg)}", "url(/look/x/dot.svg)"),
            (
                "a{b:url(https://example.com/a.png)}",
                "url(https://example.com/a.png)",
            ),
            (
                "a{b:url(data:image/png;base64,AA)}",
                "url(data:image/png;base64,AA)",
            ),
            ("a{b:url(dot.svg)} c{d:url(e.svg", "url(e.svg)"),
        ] {
            assert_eq!(
                with(css),
                Err(format!(
                    "sign-in.css asks for a file that is not in the folder: {asked}"
                )),
                "{css}"
            );
        }
        for css in ["@import 'a.css';", "@IMPORT url(dot.svg);", "/* @import */"] {
            let why = with(css).err().unwrap_or_default();
            assert!(
                why.starts_with("sign-in.css has an @import"),
                "{css}: {why}"
            );
        }
    }

    #[test]
    fn the_stylesheet_asks_only_for_the_file_beside_it() {
        let css = String::from_utf8_lossy(CSS);
        assert_eq!(css.matches("url(").count(), 1);
        assert!(css.contains("url(\"instrument-sans.woff2\")"));
        assert!(!css.contains("//") && !css.contains("data:") && !css.contains("@import"));
    }

    /// The colours `name: #rrggbb;` of one `:root` block.
    fn colours(block: &str) -> impl Fn(&str) -> [f64; 3] + '_ {
        move |name| {
            let hex = block
                .split_once(&format!("--{name}: #"))
                .and_then(|(_, rest)| rest.get(..6))
                .unwrap_or_else(|| panic!("no --{name}"));
            [0, 2, 4].map(|at| {
                let byte = u8::from_str_radix(&hex[at..at + 2], 16).unwrap_or_default();
                let c = f64::from(byte) / 255.0;
                if c <= 0.040_45 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })
        }
    }

    /// Every pair of colours the stylesheet sets text in passes 4.5:1, light and dark (WCAG AA).
    #[test]
    fn every_text_colour_can_be_read() {
        let css = String::from_utf8_lossy(CSS);
        let (light, dark) = css
            .split_once("prefers-color-scheme: dark")
            .unwrap_or_else(|| panic!("no dark"));
        for (scheme, block) in [("light", light), ("dark", dark)] {
            let colour = colours(block);
            for (text, on) in [
                ("text", "ground"),
                ("text", "soft"),
                ("quiet", "ground"),
                ("quiet", "soft"),
                // A step's number, in its panel.
                ("accent", "soft"),
                ("on-accent", "accent"),
                ("on-alert", "alert"),
            ] {
                let luminance = |name: &str| {
                    let [r, g, b] = colour(name);
                    0.2126 * r + 0.7152 * g + 0.0722 * b
                };
                let (a, b) = (luminance(text), luminance(on));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{scheme}: {text} on {on} is {ratio:.2}:1");
            }
        }
    }
}
