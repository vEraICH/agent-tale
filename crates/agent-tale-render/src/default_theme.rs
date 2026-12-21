//! Agent-Tale's own theme, `default`, compiled into the program (rust-09, D35, D39, D43).
//!
//! Its files live in `crates/agent-tale-render/themes/default/`, laid out as any theme's are
//! (`theme.yaml`, `templates/`, `assets/`), and each is compiled in with `include_bytes!`: nothing
//! is read from disk for it when the program runs, and nothing is downloaded. The list below is
//! the whole theme; a test fails if a file in the folder is missing from it, or the other way
//! round. [`crate::Theme::built_in`] loads it through the same code as a theme in a folder.
//!
//! Where its fonts and icons came from, with their licences and checksums, is in the folder's
//! `SOURCES.md` (not part of the theme, so not compiled in).

use crate::theme::{Error, Files};

/// How messages name it.
pub(crate) const LABEL: &str = "the built-in theme (default)";

macro_rules! theme_files {
    ($($path:literal),* $(,)?) => {
        /// Every file of the theme: its path in the theme's folder, and its bytes.
        pub(crate) const FILES: &[(&str, &[u8])] = &[
            $(($path, include_bytes!(concat!("../themes/default/", $path)))),*
        ];
    };
}

theme_files![
    "theme.yaml",
    "templates/author.html",
    "templates/authors.html",
    "templates/base.html",
    "templates/graph.html",
    "templates/home.html",
    "templates/icons/arrow-left.html",
    "templates/icons/arrow-right.html",
    "templates/icons/arrow-up-right.html",
    "templates/icons/corner-down-left.html",
    "templates/icons/menu.html",
    "templates/icons/rotate-ccw-clock.html",
    "templates/icons/rss.html",
    "templates/icons/waypoints.html",
    "templates/list.html",
    "templates/not-found.html",
    "templates/parts/count.html",
    "templates/parts/cover.html",
    "templates/parts/greeting-news.html",
    "templates/parts/head-diary.html",
    "templates/parts/head-news.html",
    "templates/parts/home-diary.html",
    "templates/parts/home-news.html",
    "templates/parts/kind.html",
    "templates/parts/meta.html",
    "templates/parts/most-linked.html",
    "templates/parts/rail.html",
    "templates/parts/row.html",
    "templates/parts/section-label.html",
    "templates/parts/series-counts.html",
    "templates/parts/spotlight.html",
    "templates/series-list.html",
    "templates/series.html",
    "templates/style/diary.html",
    "templates/style/modern.html",
    "templates/style/news.html",
    "templates/tale.html",
    "templates/topics.html",
    "templates/words/en.html",
    "templates/words/th.html",
    "assets/default.css",
    "assets/icons/LICENSE.txt",
    "assets/map.css",
    "assets/map.js",
    "assets/mode.js",
    "assets/style-diary/IBMPlexMono-Medium.woff2",
    "assets/style-diary/IBMPlexMono-Regular.woff2",
    "assets/style-diary/IBMPlexSans-Italic.woff2",
    "assets/style-diary/IBMPlexSans-Medium.woff2",
    "assets/style-diary/IBMPlexSans-Regular.woff2",
    "assets/style-diary/IBMPlexSans-SemiBold.woff2",
    "assets/style-diary/LICENSE.txt",
    "assets/style-diary/diary.css",
    "assets/style-modern/OFL.txt",
    "assets/style-modern/fonts.css",
    "assets/style-modern/instrument-sans-italic.woff2",
    "assets/style-modern/instrument-sans.woff2",
    "assets/style-news/Archivo-Bold.woff2",
    "assets/style-news/Archivo-ExtraBold.woff2",
    "assets/style-news/Archivo-Italic.woff2",
    "assets/style-news/Archivo-Medium.woff2",
    "assets/style-news/Archivo-Regular.woff2",
    "assets/style-news/Archivo-SemiBold.woff2",
    "assets/style-news/OFL.txt",
    "assets/style-news/news.css",
    "assets/thai-anuphan/OFL.txt",
    "assets/thai-anuphan/anuphan.woff2",
    "assets/thai-plex/IBMPlexSansThai-Bold.woff2",
    "assets/thai-plex/IBMPlexSansThai-Medium.woff2",
    "assets/thai-plex/IBMPlexSansThai-Regular.woff2",
    "assets/thai-plex/IBMPlexSansThai-SemiBold.woff2",
    "assets/thai-plex/LICENSE.txt",
];

/// The theme's files, read from the program.
pub(crate) fn files() -> Result<Files, Error> {
    let mut files = Files {
        label: LABEL.to_owned(),
        description: None,
        templates: Vec::new(),
        generated: Vec::new(),
        assets: Vec::new(),
        skipped: Vec::new(),
    };
    for (path, bytes) in FILES {
        let text = || {
            String::from_utf8(bytes.to_vec())
                .map_err(|_| Error(format!("{LABEL}/{path}: is not UTF-8 text")))
        };
        if *path == agent_tale_core::THEME_FILE {
            files.description = Some(bytes.to_vec());
        } else if let Some(name) = path.strip_prefix("templates/") {
            files.templates.push((name.to_owned(), text()?));
        } else if let Some(name) = path.strip_prefix("generated/") {
            files.generated.push((name.to_owned(), text()?));
        } else if let Some(name) = path.strip_prefix("assets/") {
            files.assets.push((name.to_owned(), bytes.to_vec()));
        } else {
            return Err(Error(format!("{LABEL}/{path}: is not a file a theme has")));
        }
    }
    files.templates.sort();
    files.assets.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Every file under the theme's folder that the theme is made of (not `SOURCES.md` and the
    /// drawings' originals in `sources/`, which record where things came from).
    fn on_disk() -> Vec<String> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir)
                .unwrap_or_else(|e| panic!("{e}"))
                .flatten()
            {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                } else if let Ok(rel) = path.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes/default");
        let mut out = Vec::new();
        walk(&base, &base, &mut out);
        out.retain(|p| p != "SOURCES.md" && !p.starts_with("sources/"));
        out.sort();
        out
    }

    #[test]
    fn every_file_of_the_folder_is_compiled_in_and_nothing_else() {
        let mut listed: Vec<String> = FILES.iter().map(|(p, _)| (*p).to_owned()).collect();
        listed.sort();
        assert_eq!(listed, on_disk());
    }

    #[test]
    fn its_version_is_the_program_s() {
        let theme = crate::Theme::built_in().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(theme.description().version, env!("CARGO_PKG_VERSION"));
        assert_eq!(theme.description().name, "default");
    }
}
