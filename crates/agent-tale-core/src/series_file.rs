//! A series' own file: `series/<slug>/series.md`, holding what tales can't say about it.
//!
//! ```text
//! ---
//! name: Building a Journal     required, up to 100 characters; must give the folder's slug
//! description: …               optional, up to 300 characters
//! ---
//! (the body is not used yet)
//! ```
//!
//! A series exists because tales name it; the file only adds to it. A file with a problem is
//! left out and reported, as an author's is, and the series works without it. Nothing outside
//! `series/<slug>/` is read for a series: a folder or file that leads out of it is refused.

use std::fs;
use std::io;
use std::path::Path;

use saphyr::YamlOwned;

use crate::frontmatter::{Check, FrontmatterError, Issue};
use crate::id::heading_id;
use crate::matter;

/// Most characters in a series' name.
const MAX_NAME: usize = 100;
/// Most characters in its description.
const MAX_DESCRIPTION: usize = 300;

/// What a series' file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesFile {
    /// The folder's name.
    pub slug: String,
    /// The path from the series folder: `building-a-journal/series.md`.
    pub file: String,
    pub name: String,
    pub description: Option<String>,
}

/// A series file left out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesFileProblem {
    pub file: String,
    pub slug: String,
    pub problem: FrontmatterError,
}

impl SeriesFileProblem {
    /// One line for a build's report.
    pub fn describe(&self) -> String {
        let why = match &self.problem {
            FrontmatterError::Unreadable(message) => format!("Failed to read it: {message}"),
            FrontmatterError::Invalid { issues, .. } => issues
                .iter()
                .map(Issue::describe)
                .collect::<Vec<_>>()
                .join("; "),
        };
        format!("{}: {why}", self.file)
    }
}

/// Every series file a journal has, and the ones left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesFiles {
    files: Vec<SeriesFile>,
    problems: Vec<SeriesFileProblem>,
}

impl SeriesFiles {
    /// Gather from files already read: (folder slug, its `series.md` text), in this order.
    pub fn from_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut set = Self::default();
        for (slug, raw) in files {
            let file = format!("{slug}/series.md");
            match parse_series_file(slug, raw) {
                Ok(found) => set.files.push(found),
                Err(problem) => set.problems.push(SeriesFileProblem {
                    file,
                    slug: slug.to_owned(),
                    problem,
                }),
            }
        }
        set
    }

    /// Every good file, by slug.
    pub fn all(&self) -> &[SeriesFile] {
        &self.files
    }

    /// The files left out.
    pub fn problems(&self) -> &[SeriesFileProblem] {
        &self.problems
    }

    /// The file of the series with this slug.
    pub fn get(&self, slug: &str) -> Option<&SeriesFile> {
        self.files.iter().find(|f| f.slug == slug)
    }
}

/// Read `dir/<slug>/series.md` for every folder in `dir`, in byte order. A missing `dir` has no
/// series files; a folder with no `series.md` is skipped. A folder or file that leads outside
/// `dir/<slug>/` is refused and reported.
pub fn read_series_files(dir: &Path) -> io::Result<SeriesFiles> {
    let Ok(root) = dir.canonicalize() else {
        return Ok(SeriesFiles::default());
    };
    let mut entries: Vec<_> = fs::read_dir(&root)?.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut read: Vec<(String, String)> = Vec::new();
    let mut refused: Vec<SeriesFileProblem> = Vec::new();
    for entry in entries {
        let slug = entry.file_name().to_string_lossy().into_owned();
        let folder = entry.path();
        if !folder.is_dir() || slug.starts_with('.') {
            continue;
        }
        let file = folder.join("series.md");
        if !file.is_file() {
            continue;
        }
        let inside = folder
            .canonicalize()
            .ok()
            .zip(file.canonicalize().ok())
            .is_some_and(|(f, m)| {
                f.starts_with(&root) && f == root.join(&slug) && m.starts_with(&f)
            });
        if !inside {
            refused.push(SeriesFileProblem {
                file: format!("{slug}/series.md"),
                slug: slug.clone(),
                problem: FrontmatterError::Unreadable(
                    "it leads outside its folder, so it is not read".to_owned(),
                ),
            });
            continue;
        }
        let bytes = fs::read(&file)?;
        read.push((slug, String::from_utf8_lossy(&bytes).into_owned()));
    }
    let mut set = SeriesFiles::from_files(read.iter().map(|(s, r)| (s.as_str(), r.as_str())));
    set.problems.extend(refused);
    Ok(set)
}

/// Read one series file, from its folder's slug and its text.
pub fn parse_series_file(slug: &str, raw: &str) -> Result<SeriesFile, FrontmatterError> {
    let split = matter::split(raw);
    let data = split.data.map_err(FrontmatterError::Unreadable)?;
    if data.as_mapping().is_none() {
        return Err(FrontmatterError::Invalid {
            title: None,
            issues: vec![Issue {
                path: vec![],
                message: "frontmatter must be a list of `key: value` lines".to_owned(),
            }],
        });
    }
    let mut check = Check {
        data: &data,
        issues: Vec::new(),
    };
    let name = check.required_text("name", MAX_NAME);
    let description = check.optional(|c, k| c.text(k, MAX_DESCRIPTION), "description");
    if check.issues.is_empty() && heading_id(&name) != slug {
        check.refuse_key(
            "name",
            &format!(
                "gives the slug \"{}\", but its folder is \"{slug}\"",
                heading_id(&name)
            ),
        );
    }
    if check.issues.is_empty() {
        Ok(SeriesFile {
            slug: slug.to_owned(),
            file: format!("{slug}/series.md"),
            name,
            description,
        })
    } else {
        Err(FrontmatterError::Invalid {
            title: data
                .as_mapping_get("name")
                .and_then(YamlOwned::as_str)
                .map(str::to_owned),
            issues: check.issues,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issues(slug: &str, frontmatter: &str) -> Vec<String> {
        match parse_series_file(slug, &format!("---\n{frontmatter}\n---\n")) {
            Err(FrontmatterError::Invalid { issues, .. }) => {
                issues.iter().map(Issue::describe).collect()
            }
            other => panic!("expected issues, got {other:?}"),
        }
    }

    #[test]
    fn a_name_and_a_description() {
        let file = parse_series_file(
            "building-a-journal",
            "---\nname: Building a Journal\ndescription: How it got built.\n---\nBody.\n",
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(file.name, "Building a Journal");
        assert_eq!(file.description.as_deref(), Some("How it got built."));
        assert_eq!(file.file, "building-a-journal/series.md");
    }

    #[test]
    fn the_name_is_required_and_holds_100_characters() {
        assert_eq!(issues("x", "description: d"), ["name: is required"]);
        assert_eq!(
            issues("x", &format!("name: {}", "n".repeat(101))),
            ["name: must be at most 100 characters long (an emoji counts as two)"]
        );
    }

    #[test]
    fn the_description_holds_300_characters() {
        assert_eq!(
            issues("s", &format!("name: S\ndescription: {}", "d".repeat(301))),
            ["description: must be at most 300 characters long (an emoji counts as two)"]
        );
    }

    #[test]
    fn the_name_must_give_the_folder_s_slug() {
        assert_eq!(
            issues("building-a-journal", "name: Something Else"),
            ["name: gives the slug \"something-else\", but its folder is \"building-a-journal\""]
        );
    }

    #[test]
    fn a_file_with_a_problem_is_left_out_and_reported() {
        let set = SeriesFiles::from_files([
            ("good", "---\nname: Good\n---\n"),
            ("bad", "---\nname: Other\n---\n"),
        ]);
        assert_eq!(set.all().len(), 1);
        assert!(set.get("bad").is_none());
        assert_eq!(
            set.problems()[0].describe(),
            "bad/series.md: name: gives the slug \"other\", but its folder is \"bad\""
        );
    }

    #[test]
    fn a_missing_folder_has_no_series_files() {
        let set = read_series_files(Path::new("/no/such/folder")).unwrap_or_else(|e| panic!("{e}"));
        assert!(set.all().is_empty() && set.problems().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_series_file_that_leads_outside_its_folder_is_refused() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("agent-tale-series-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let series = base.join("series");
        fs::create_dir_all(series.join("linked")).unwrap_or_else(|e| panic!("{e}"));
        fs::create_dir_all(series.join("good")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(base.join("outside.md"), "---\nname: Linked\n---\n")
            .unwrap_or_else(|e| panic!("{e}"));
        fs::write(series.join("good/series.md"), "---\nname: Good\n---\n")
            .unwrap_or_else(|e| panic!("{e}"));
        symlink(base.join("outside.md"), series.join("linked/series.md"))
            .unwrap_or_else(|e| panic!("{e}"));
        let set = read_series_files(&series);
        let _ = fs::remove_dir_all(&base);
        let set = set.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(set.all().len(), 1);
        assert_eq!(
            set.problems()[0].describe(),
            "linked/series.md: Failed to read it: it leads outside its folder, so it is not read"
        );
    }
}
