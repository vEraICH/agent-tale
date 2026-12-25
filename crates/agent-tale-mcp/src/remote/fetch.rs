//! One commit of the journal's repo, fetched into a folder of its own (rust-07d1), so that the
//! local door's code reads it: the settings, the tales, the authors and the series. Pictures are
//! never downloaded: a cover is only checked for being there, so each file of the public folder is
//! written empty.
//!
//! Nothing GitHub sends is trusted: a path that is not a plain relative name is left out, as are
//! links and submodules; and every limit is checked before anything it guards is done.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use agent_tale_core::{SETTINGS_FILE, is_tale_file, parse_settings};
use agent_tale_door::Door;
use serde::Deserialize;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::giveback::Access;
use crate::github::{GitHub, Said, is_object_name};
use crate::server::{Mode, Server};

/// The most a journal may be.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    /// Entries in the commit's tree, folders and all.
    pub entries: usize,
    /// Text files: the settings, the tales, the authors and the series.
    pub files: usize,
    /// One text file.
    pub file_bytes: u64,
    /// All the text together.
    pub all_bytes: u64,
}

impl Bounds {
    pub const DEFAULT: Self = Self {
        entries: 20_000,
        // GitHub allows 900 reads a minute.
        files: 800,
        file_bytes: 1024 * 1024,
        all_bytes: 32 * 1024 * 1024,
    };
}

/// Why there is no copy of a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// What GitHub said.
    GitHub(Said),
    /// GitHub did not give the whole tree.
    Truncated,
    TooManyEntries,
    TooManyFiles,
    FileTooBig,
    TooMuchText,
    /// No settings file at the top of the repo.
    NotAJournal,
    /// The settings file, or a folder it names, does not read as a journal's.
    BadJournal,
    /// GitHub's answer was not the tree of a commit.
    BadTree,
    /// Two files differ only in the case of their letters, on a disk that takes them for one.
    Clash,
    /// The disk would not take it.
    Disk,
    /// The sign-in ended while it was being fetched.
    Gone,
}

impl Why {
    /// Is it about the commit itself, so that asking again cannot mend it? A list that cannot
    /// be read may only have come badly, so it is asked for again.
    pub fn is_the_journal_s(self) -> bool {
        !matches!(
            self,
            Self::GitHub(_) | Self::BadTree | Self::Disk | Self::Gone
        )
    }

    /// Is it about the account or the sign-in that fetched, so that another may do better?
    pub fn is_the_fetcher_s(self) -> bool {
        matches!(
            self,
            Self::Gone | Self::GitHub(Said::SignedOut | Said::NotAllowed(_) | Said::Wait(..))
        )
    }
}

/// A commit of the journal, in a folder, ready to be read. Its folder goes when the last holder
/// lets go: a call that is reading it finishes on it.
pub struct Copy {
    pub commit: String,
    pub server: Server,
    /// The journal's tales folder, as a path in the repo.
    pub tales: String,
    /// Every path the commit has under that folder: files, folders and links, those the copy
    /// leaves out included.
    pub in_tales: HashSet<String>,
    /// It goes when the copy does.
    folder: Folder,
    /// Each text file's blob, and where it is here.
    blobs: HashMap<String, PathBuf>,
}

impl Copy {
    /// The bytes of the file at `path` in the repo, as this commit has it: a text file the copy
    /// holds, or `None`.
    pub fn text_of(&self, path: &str) -> Option<Vec<u8>> {
        is_plain(path)
            .then(|| fs::read(self.folder.0.join(path)).ok())
            .flatten()
    }
}

/// A folder that is removed with everything in it when dropped.
struct Folder(PathBuf);

impl Drop for Folder {
    /// Removing many files takes a while, and the last holder may be on the thread that answers
    /// everyone: the removal is given a thread of its own.
    fn drop(&mut self) {
        let folder = std::mem::take(&mut self.0);
        let remove = move || {
            let _ = fs::remove_dir_all(folder);
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => drop(runtime.spawn_blocking(remove)),
            Err(_) => remove(),
        }
    }
}

/// What a fetch did, for the log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fetched {
    /// Text files in the copy.
    pub files: usize,
    /// Their bytes.
    pub bytes: u64,
    /// Of them, asked of GitHub; the rest were in the copy before.
    pub asked: usize,
    /// Paths that were not plain relative names, and links, and submodules.
    pub left_out: usize,
}

/// Where and how to fetch.
pub struct Source {
    pub github: Arc<GitHub>,
    pub repo: String,
    /// The few calls at once that are for reading the journal.
    pub turns: Arc<Semaphore>,
    /// How long one call may take.
    pub time: Duration,
    /// The token to ask with, as it stands now: it is renewed while a sign-in lasts.
    pub token: Box<dyn Fn() -> Option<Access> + Send + Sync>,
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<Entry>,
    truncated: bool,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
    sha: String,
    size: Option<u64>,
}

impl Entry {
    /// A file, and not a link (`120000`) or a submodule (`160000`).
    fn is_file(&self) -> bool {
        self.kind == "blob" && matches!(self.mode.as_str(), "100644" | "100755")
    }
}

/// A plain relative name, which lands inside the folder it is joined to.
fn is_plain(path: &str) -> bool {
    path.len() <= 2048
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".." && part.len() <= 255)
}

/// A text file to have: its blob and its length.
struct Text {
    sha: String,
    size: u64,
}

/// Fetch `commit` into `dir`, which must not be there yet. What `old` holds already, by its
/// blob's name, is not asked for again. Nothing is left in `dir` on failure.
pub async fn fetch(
    source: Arc<Source>,
    commit: String,
    old: Option<Arc<Copy>>,
    dir: PathBuf,
    bounds: Bounds,
) -> Result<(Copy, Fetched), Why> {
    // Removed with all in it unless a copy takes it.
    let folder = Folder(dir.clone());
    fs::create_dir(&dir).map_err(|_| Why::Disk)?;
    let entries = tree(&source, &commit, bounds).await?;
    let mut fetched = Fetched::default();
    let mut files: BTreeMap<&str, &Entry> = BTreeMap::new();
    for entry in &entries {
        if entry.kind == "tree" {
            continue;
        }
        if entry.is_file() && is_plain(&entry.path) && is_object_name(&entry.sha) {
            files.insert(&entry.path, entry);
        } else {
            fetched.left_out += 1;
        }
    }

    // The settings first: they say which folders are the journal's.
    let settings = files.get(SETTINGS_FILE).ok_or(Why::NotAJournal)?;
    let settings = text_of(settings, bounds)?;
    let mut blobs = HashMap::new();
    let first = [(
        settings.sha.clone(),
        (settings.size, vec![SETTINGS_FILE.to_owned()]),
    )];
    bring(
        &source,
        old.as_deref(),
        &dir,
        first.into(),
        &mut blobs,
        &mut fetched,
    )
    .await?;
    let raw = fs::read(dir.join(SETTINGS_FILE)).map_err(|_| Why::Disk)?;
    let folders = parse_settings(&String::from_utf8_lossy(&raw))
        .settings
        .ok_or(Why::BadJournal)?
        .folders;

    let under = |folder: &str| format!("{}/", folder.trim_end_matches('/'));
    let (tales, authors) = (under(&folders.tales), under(&folders.authors));
    let (series, public) = (under(&folders.series), under(&folders.public));
    // Each blob once, with its length and every place it goes.
    let mut wanted: Wanted = BTreeMap::new();
    let mut pictures = Vec::new();
    let mut all = settings.size;
    let mut count = 1;
    for (&path, &entry) in &files {
        if path == SETTINGS_FILE {
            continue;
        }
        let is_text = (path.starts_with(&tales) || path.starts_with(&authors))
            && is_tale_file(Path::new(path))
            || path.strip_prefix(&series).is_some_and(|rest| {
                rest.split_once('/')
                    .is_some_and(|(_, file)| file == "series.md")
            });
        if is_text {
            let text = text_of(entry, bounds)?;
            count += 1;
            all = all.saturating_add(text.size);
            if count > bounds.files {
                return Err(Why::TooManyFiles);
            }
            if all > bounds.all_bytes {
                return Err(Why::TooMuchText);
            }
            let blob = wanted.entry(text.sha).or_insert((text.size, Vec::new()));
            blob.1.push(path.to_owned());
        } else if path.starts_with(&public) {
            pictures.push(path.to_owned());
        }
    }
    bring(
        &source,
        old.as_deref(),
        &dir,
        wanted,
        &mut blobs,
        &mut fetched,
    )
    .await?;

    let tales = folders.tales.trim_end_matches('/').to_owned();
    let under_tales = format!("{tales}/");
    let in_tales = entries
        .iter()
        .filter(|e| e.path.starts_with(&under_tales))
        .map(|e| e.path.clone())
        .collect();
    let commit_dir = dir.clone();
    let server = tokio::task::spawn_blocking(move || {
        for picture in pictures {
            match new_file(&commit_dir, &picture) {
                // A text file of that name is there already.
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(Why::Disk),
                _ => {}
            }
        }
        let door = Door::open(&commit_dir).map_err(|_| Why::BadJournal)?;
        let mode = Mode {
            as_author: None,
            read_only: false,
            remote: true,
        };
        Ok(Server::new(door, mode, crate::now))
    })
    .await
    .map_err(|_| Why::Disk)??;
    let copy = Copy {
        commit,
        server,
        tales,
        in_tales,
        folder,
        blobs,
    };
    Ok((copy, fetched))
}

fn text_of(entry: &Entry, bounds: Bounds) -> Result<Text, Why> {
    let size = entry.size.ok_or(Why::BadTree)?;
    if size > bounds.file_bytes {
        return Err(Why::FileTooBig);
    }
    Ok(Text {
        sha: entry.sha.clone(),
        size,
    })
}

async fn tree(source: &Arc<Source>, commit: &str, bounds: Bounds) -> Result<Vec<Entry>, Why> {
    let turn = Arc::clone(&source.turns)
        .acquire_owned()
        .await
        .map_err(|_| Why::Disk)?;
    let (source, commit) = (Arc::clone(source), commit.to_owned());
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        let token = (source.token)().ok_or(Why::Gone)?;
        let by = Instant::now() + source.time;
        let answer = source
            .github
            .tree(token.secret(), &source.repo, &commit, by)
            .map_err(Why::GitHub)?;
        let tree: Tree = serde_json::from_slice(&answer).map_err(|_| Why::BadTree)?;
        if tree.truncated {
            return Err(Why::Truncated);
        }
        if tree.tree.len() > bounds.entries {
            return Err(Why::TooManyEntries);
        }
        Ok(tree.tree)
    })
    .await
    .map_err(|_| Why::Disk)?
}

/// An empty file at `path` under `dir`, with the folders it needs; it must not be there.
fn new_file(dir: &Path, path: &str) -> io::Result<fs::File> {
    let path = dir.join(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

fn put(dir: &Path, paths: &[String], bytes: &[u8]) -> Result<(), Why> {
    for path in paths {
        let why = |e: io::Error| match e.kind() {
            io::ErrorKind::AlreadyExists => Why::Clash,
            _ => Why::Disk,
        };
        new_file(dir, path)
            .map_err(why)?
            .write_all(bytes)
            .map_err(why)?;
    }
    Ok(())
}

/// Blobs to have, by name: each with its length and every path it goes to.
type Wanted = BTreeMap<String, (u64, Vec<String>)>;

/// Put each of `wanted` into `dir`: from the old copy where it
/// is there, else from GitHub, a few at once. The first failure is the answer, once every call in
/// hand has ended, so that nothing writes into the folder after it is removed.
async fn bring(
    source: &Arc<Source>,
    old: Option<&Copy>,
    dir: &Path,
    wanted: Wanted,
    blobs: &mut HashMap<String, PathBuf>,
    fetched: &mut Fetched,
) -> Result<(), Why> {
    let failed: Arc<Mutex<Option<Why>>> = Arc::default();
    let stop = Arc::new(AtomicBool::new(false));
    let fail = {
        let (failed, stop) = (Arc::clone(&failed), Arc::clone(&stop));
        move |why| {
            failed
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert(why);
            stop.store(true, Ordering::Relaxed);
        }
    };
    let mut calls = JoinSet::new();
    let mut got = Vec::new();
    for (sha, (size, paths)) in wanted {
        let kept = blobs
            .get(&sha)
            .cloned()
            .or_else(|| old.and_then(|old| old.blobs.get(&sha).cloned()));
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let Ok(turn) = Arc::clone(&source.turns).acquire_owned().await else {
            fail(Why::Disk);
            break;
        };
        // A failure may have come while waiting for the turn.
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let (source, dir, fail) = (Arc::clone(source), dir.to_path_buf(), fail.clone());
        calls.spawn_blocking(move || {
            let _turn = turn;
            let one = || -> Result<(u64, bool), Why> {
                let (bytes, asked) = match &kept {
                    Some(at) => (fs::read(at).map_err(|_| Why::Disk)?, false),
                    None => {
                        let token = (source.token)().ok_or(Why::Gone)?;
                        let by = Instant::now() + source.time;
                        // No more than the tree said it is, which was within the limits.
                        let bytes = source
                            .github
                            .blob(token.secret(), &source.repo, &sha, size, by)
                            .map_err(Why::GitHub)?;
                        (bytes, true)
                    }
                };
                put(&dir, &paths, &bytes)?;
                Ok((bytes.len() as u64 * paths.len() as u64, asked))
            };
            match one() {
                Ok((bytes, asked)) => Some((sha, dir.join(&paths[0]), paths.len(), bytes, asked)),
                Err(why) => {
                    fail(why);
                    None
                }
            }
        });
    }
    while let Some(done) = calls.join_next().await {
        match done {
            Ok(Some(one)) => got.push(one),
            Ok(None) => {}
            Err(_) => fail(Why::Disk),
        }
    }
    if let Some(why) = *failed.lock().unwrap_or_else(PoisonError::into_inner) {
        return Err(why);
    }
    for (sha, at, files, bytes, asked) in got {
        blobs.insert(sha, at);
        fetched.files += files;
        fetched.bytes += bytes;
        fetched.asked += usize::from(asked);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_removed_on_a_thread_of_its_own() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .build()
            .unwrap_or_else(|e| panic!("{e}"));
        let dir =
            std::env::temp_dir().join(format!("agent-tale-mcp-remove-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
        runtime.block_on(async {
            // The one thread there is for it is busy, so the removal has to wait for it.
            let (end, ended) = std::sync::mpsc::channel::<()>();
            let busy = tokio::task::spawn_blocking(move || ended.recv());
            drop(Folder(dir.clone()));
            assert!(dir.exists(), "it was removed where it was let go");
            let _ = end.send(());
            let _ = busy.await;
            // Behind it in the line.
            let _ = tokio::task::spawn_blocking(|| ()).await;
            assert!(!dir.exists());
        });
    }
}
