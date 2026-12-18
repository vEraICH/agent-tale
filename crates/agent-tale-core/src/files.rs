//! Finding a journal's files without following a link out of it (safety rule 2).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::author::Authors;
use crate::tale::{Tale, is_tale_file, parse_tale, relative_file};

/// What a walk found: the files, and the links it did not follow because they lead outside the
/// folder it must stay in (or nowhere).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub files: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

/// Every file under `dir`, depth first, each folder's names in byte order. A link, to a file or
/// a folder, is followed only when it leads somewhere inside `boundary`; otherwise it is skipped
/// and listed. `leave_out` (the output folder) is never entered. Both are real paths
/// (canonicalised). A folder reached twice through links is read once.
pub fn find_files_inside(dir: &Path, boundary: &Path, leave_out: Option<&Path>) -> Found {
    let mut found = Found::default();
    let mut seen = BTreeSet::new();
    if let Ok(real) = dir.canonicalize() {
        seen.insert(real);
    }
    walk(dir, boundary, leave_out, &mut seen, &mut found);
    found
}

fn walk(
    dir: &Path,
    boundary: &Path,
    leave_out: Option<&Path>,
    seen: &mut BTreeSet<PathBuf>,
    found: &mut Found,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    for path in paths {
        let Ok(own) = fs::symlink_metadata(&path) else {
            continue;
        };
        let Ok(real) = path.canonicalize() else {
            // A link that leads nowhere.
            found.skipped.push(path);
            continue;
        };
        if leave_out.is_some_and(|out| real.starts_with(out)) {
            continue;
        }
        if own.file_type().is_symlink() && !real.starts_with(boundary) {
            found.skipped.push(path);
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            if seen.insert(real) {
                walk(&path, boundary, leave_out, seen, found);
            }
        } else {
            found.files.push(path);
        }
    }
}

/// Every tale under `dir`, as [`crate::read_tales`] reads them, without following a link out of
/// `boundary`; and the links skipped.
pub fn read_tales_inside(
    dir: &Path,
    boundary: &Path,
    leave_out: Option<&Path>,
) -> io::Result<(Vec<Tale>, Vec<PathBuf>)> {
    let found = find_files_inside(dir, boundary, leave_out);
    let mut tales = Vec::new();
    for path in found.files.iter().filter(|p| is_tale_file(p)) {
        let bytes = fs::read(path)?;
        let raw = String::from_utf8_lossy(&bytes);
        tales.push(parse_tale(&relative_file(dir, path), &raw));
    }
    Ok((tales, found.skipped))
}

/// The authors read from a folder: the authors, each file's text by its path (for the secrets
/// check), and the links skipped.
#[derive(Debug, Clone)]
pub struct AuthorsRead {
    pub authors: Authors,
    pub files: Vec<(String, String)>,
    pub skipped: Vec<PathBuf>,
}

/// Every author file under `dir`, as [`crate::read_authors`] reads them, without following a link
/// out of `boundary`.
pub fn read_authors_inside(
    dir: &Path,
    boundary: &Path,
    leave_out: Option<&Path>,
) -> io::Result<AuthorsRead> {
    let found = find_files_inside(dir, boundary, leave_out);
    let mut files = Vec::new();
    for path in found.files.iter().filter(|p| is_tale_file(p)) {
        let bytes = fs::read(path)?;
        files.push((
            relative_file(dir, path),
            String::from_utf8_lossy(&bytes).into_owned(),
        ));
    }
    let authors = Authors::from_files(files.iter().map(|(f, raw)| (f.as_str(), raw.as_str())));
    Ok(AuthorsRead {
        authors,
        files,
        skipped: found.skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp(name: &str) -> Temp {
        let dir =
            std::env::temp_dir().join(format!("agent-tale-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Temp(dir.canonicalize().unwrap_or(dir))
    }
    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap_or(path)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_is_skipped_a_link_inside_is_followed() {
        use std::os::unix::fs::symlink;
        let journal = temp("journal");
        let outside = temp("outside");
        let j = &journal.0;
        write(
            &j.join("tales/a.md"),
            "---\ntitle: A\ndate: 2026-01-01\n---\n",
        );
        write(
            &j.join("other/b.md"),
            "---\ntitle: B\ndate: 2026-01-01\n---\n",
        );
        write(
            &outside.0.join("secret.md"),
            "---\ntitle: S\ndate: 2026-01-01\n---\n",
        );
        symlink(outside.0.join("secret.md"), j.join("tales/out.md"))
            .unwrap_or_else(|e| panic!("{e}"));
        symlink(&outside.0, j.join("tales/out-dir")).unwrap_or_else(|e| panic!("{e}"));
        symlink(j.join("other"), j.join("tales/in-dir")).unwrap_or_else(|e| panic!("{e}"));
        symlink(j.join("tales"), j.join("tales/loop")).unwrap_or_else(|e| panic!("{e}"));
        symlink(j.join("nowhere"), j.join("tales/dangling.md")).unwrap_or_else(|e| panic!("{e}"));
        let found = find_files_inside(&j.join("tales"), j, None);
        let names = |v: &[PathBuf]| -> Vec<String> {
            v.iter()
                .map(|p| relative_file(&j.join("tales"), p))
                .collect()
        };
        assert_eq!(names(&found.files), ["a.md", "in-dir/b.md"]);
        assert_eq!(names(&found.skipped), ["dangling.md", "out-dir", "out.md"]);
    }

    #[test]
    fn the_output_folder_is_never_entered() {
        let journal = temp("leave-out");
        let j = &journal.0;
        write(&j.join("public/a.txt"), "a");
        write(&j.join("public/_site/old.txt"), "old");
        let found = find_files_inside(&j.join("public"), j, Some(&j.join("public/_site")));
        assert_eq!(found.files, [j.join("public/a.txt")]);
    }
}
