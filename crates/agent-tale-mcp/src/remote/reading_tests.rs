//! What the remote door reads (rust-07d1), against a stand-in for GitHub that serves a repo: who
//! may read, what is fetched, what is never fetched or written, what a caller is told and what is
//! written down. Each person signs in the whole way. No real GitHub, account or token is used.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Semaphore;

use super::Limits;
use super::fetch::Bounds;
use super::reading::apart;
use super::signin_tests::{GitHubState, Harness, WEB};
use super::tests::{post, send};
use super::writing_tests::{self, Writes};
use crate::seal;

fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

// ─── The repo the stand-in serves ───

#[derive(Clone)]
pub(super) struct Entry {
    pub(super) path: String,
    pub(super) mode: &'static str,
    pub(super) kind: &'static str,
    pub(super) sha: String,
    pub(super) size: usize,
}

/// What GitHub says of one account in place of an answer.
#[derive(Clone)]
pub(super) struct Says {
    status: &'static str,
    headers: &'static str,
    body: &'static str,
    /// Only to addresses that hold this.
    to: &'static str,
}

fn says(status: &'static str) -> Says {
    Says {
        status,
        headers: "",
        body: "{}",
        to: "/repos/",
    }
}

#[derive(Default)]
pub(super) struct Repo {
    pub(super) head: String,
    /// By a commit's name, and by a tree's.
    pub(super) trees: HashMap<String, Vec<Entry>>,
    pub(super) blobs: HashMap<String, Vec<u8>>,
    /// Refs, commits and pull requests (rust-07d2).
    pub(super) wrote: Writes,
    commits: u32,
    refused: HashMap<u64, Says>,
    truncated: bool,
    /// Blobs that answer 500.
    broken: HashSet<String>,
    /// Before every answer about the repo.
    pub(super) delay: Duration,
    /// Before every blob, besides.
    blob_delay: Duration,
}

/// A name of the shape GitHub's have, made from the bytes.
pub(super) fn name_of(bytes: &[u8]) -> String {
    let hash = seal::hash(String::from_utf8_lossy(bytes).as_ref());
    hash.iter().take(20).map(|b| format!("{b:02x}")).collect()
}

impl Repo {
    pub(super) fn entry(&mut self, path: &str, bytes: &[u8]) -> Entry {
        let sha = name_of(bytes);
        self.blobs.insert(sha.clone(), bytes.to_vec());
        Entry {
            path: path.to_owned(),
            mode: "100644",
            kind: "blob",
            sha,
            size: bytes.len(),
        }
    }

    /// A new head commit holding these files.
    pub(super) fn commit(&mut self, files: &Files) {
        let entries = files
            .iter()
            .map(|(path, bytes)| self.entry(path, bytes))
            .collect();
        self.commit_entries(entries);
    }

    fn commit_entries(&mut self, entries: Vec<Entry>) {
        self.commits += 1;
        let before = std::mem::replace(
            &mut self.head,
            name_of(format!("commit {}", self.commits).as_bytes()),
        );
        let tree = name_of(format!("tree of {}", self.head).as_bytes());
        self.trees.insert(tree.clone(), entries.clone());
        self.trees.insert(self.head.clone(), entries);
        self.wrote.main_commit(&self.head, tree, before);
    }
}

/// Answer `/repos/…` as GitHub does, for the account whose token asked.
pub(super) fn answer_about_the_repo(
    stream: &mut TcpStream,
    state: &Mutex<GitHubState>,
    account: Option<u64>,
    (method, path, query, sent): (&str, &str, &str, &str),
    accept: &str,
) {
    if account.is_some() && writing_tests::answer(stream, state, (method, path, query, sent)) {
        return;
    }
    let (status, headers, body, delay) = {
        let s = lock(state);
        let repo = &s.repo;
        let mut delay = repo.delay;
        let rest = path.strip_prefix("/repos/ann-gh/private-journal/");
        let refused = account
            .and_then(|a| repo.refused.get(&a))
            .filter(|r| path.contains(r.to));
        let not_found = ("404 Not Found", "", b"{}".to_vec());
        let (status, headers, body) = if account.is_none() {
            ("401 Unauthorized", "", b"{}".to_vec())
        } else if let Some(r) = refused {
            (r.status, r.headers, r.body.as_bytes().to_vec())
        } else if rest == Some("commits/main") && accept == "application/vnd.github.sha" {
            ("200 OK", "", repo.head.clone().into_bytes())
        } else if let Some(commit) = rest.and_then(|r| r.strip_prefix("git/trees/")) {
            match repo.trees.get(commit) {
                Some(entries) => {
                    let tree: Vec<Value> = entries
                        .iter()
                        .map(|e| {
                            json!({ "path": e.path, "mode": e.mode, "type": e.kind,
                                    "sha": e.sha, "size": e.size })
                        })
                        .collect();
                    let answer = json!({ "tree": tree, "truncated": repo.truncated });
                    ("200 OK", "", answer.to_string().into_bytes())
                }
                None => not_found,
            }
        } else if let Some(sha) = rest.and_then(|r| r.strip_prefix("git/blobs/")) {
            delay += repo.blob_delay;
            match repo.blobs.get(sha) {
                _ if repo.broken.contains(sha) => ("500 Oh", "", b"{}".to_vec()),
                Some(bytes) if accept == "application/vnd.github.raw+json" => {
                    ("200 OK", "", bytes.clone())
                }
                _ => not_found,
            }
        } else {
            not_found
        };
        (status, headers, body, delay)
    };
    std::thread::sleep(delay);
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
        body.len()
    );
    let _ = stream.write_all(&body);
}

// ─── A journal, and people who read it ───

pub(super) type Files = BTreeMap<String, Vec<u8>>;

pub(super) fn tale(title: &str, more: &str, body: &str) -> String {
    format!("---\ntitle: {title}\ndate: '2026-12-01'\nauthor: ann\n{more}---\n\n{body}\n")
}

pub(super) const HARBOUR: &str = "The Quiet Harbour of Zanzibar";

pub(super) fn journal() -> Files {
    let mut files = Files::new();
    let mut add = |path: &str, text: String| {
        files.insert(path.to_owned(), text.into_bytes());
    };
    add("agent-tale.yaml", "title: T\n".to_owned());
    add("authors/ann.md", "---\nname: Ann\n---\n\nAnn.\n".to_owned());
    add(
        "tales/harbour.md",
        tale(HARBOUR, "", "The boats were in. See [[welcome]]."),
    );
    add("tales/welcome.md", tale("Welcome", "", "Hello."));
    add(
        "tales/waiting.md",
        tale("Still A Draft", "draft: true\n", "Not yet."),
    );
    add("public/images/a.png", "not really a picture".to_owned());
    add("README.md", "Not the journal's.".to_owned());
    add("theme/x.html", "<p>not fetched</p>".to_owned());
    files
}

/// Bo's own, apart from Ann.
pub(super) const BO: u64 = 2;
pub(super) const ANN: u64 = 1;

pub(super) fn quick(limits: Limits) -> Limits {
    Limits {
        // Many calls, one address and few accounts: the rates are tested elsewhere.
        per_account_per_minute: 10_000,
        pages_per_minute: 10_000,
        tokens_per_minute: 10_000,
        callbacks_per_address: 10_000,
        callbacks_in_all: 10_000,
        ..limits
    }
}

pub(super) struct Rig {
    pub(super) h: Harness,
    pub(super) ann: String,
}

impl Rig {
    pub(super) fn new() -> Self {
        Self::with(&journal(), Limits::DEFAULT)
    }

    pub(super) fn with(files: &Files, limits: Limits) -> Self {
        let h = Harness::with(&[], quick(limits));
        h.github.set(|g| g.repo.commit(files));
        let ann = h.sign_in(WEB).access;
        Self { h, ann }
    }

    pub(super) fn bo(&self) -> String {
        self.h.github.set(|g| {
            g.number = BO;
            g.login = "bo-gh".into();
        });
        let token = self.h.sign_in(WEB).access;
        self.h.github.set(|g| {
            g.number = ANN;
            g.login = "ann-gh".into();
        });
        token
    }

    /// One request to `/mcp`: the status, the head and the JSON.
    pub(super) fn ask(&self, token: &str, method: &str, params: Value) -> (u16, String, Value) {
        ask(self.h.live.at, token, method, params)
    }

    /// A tool's result.
    pub(super) fn call(&self, token: &str, tool: &str, arguments: Value) -> Value {
        let (status, _, answer) = self.ask(
            token,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        assert_eq!(status, 200, "{tool}: {answer}");
        answer["result"].clone()
    }

    pub(super) fn list(&self, token: &str) -> Value {
        self.call(token, "list_tales", json!({}))
    }

    /// The code of a refused call, or "" for one that answered.
    pub(super) fn code(result: &Value) -> &str {
        result["structuredContent"]["refused"]["code"]
            .as_str()
            .unwrap_or("")
    }

    pub(super) fn head(&self, change: impl FnOnce(&mut Files)) {
        let mut files = journal();
        change(&mut files);
        self.h.github.set(|g| g.repo.commit(&files));
    }

    pub(super) fn pass(&self, time: Duration) {
        let skew = u64::try_from(time.as_millis()).unwrap_or(0);
        self.h.door.library.skew.fetch_add(skew, Ordering::Relaxed);
    }

    pub(super) fn checks(&self) -> usize {
        self.h.github.asked("/commits/")
    }
    pub(super) fn trees(&self) -> usize {
        self.h.github.asked("/git/trees/")
    }
    pub(super) fn blobs(&self) -> usize {
        self.h.github.asked("/git/blobs/")
    }

    /// The door's own folder.
    pub(super) fn folder(&self) -> PathBuf {
        let port = self.h.door.settings.port;
        self.h
            .door
            .settings
            .copy
            .join(format!("agent-tale-door-copy-{port}"))
    }

    /// The copies on disk, once no more than `most` are left: a copy is removed on a thread of
    /// its own, a moment after it is let go.
    pub(super) fn copies_down_to(&self, most: usize) -> Vec<PathBuf> {
        let by = Instant::now() + Duration::from_secs(5);
        while self.copies().len() > most && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.copies()
    }

    /// The copies on disk.
    pub(super) fn copies(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = fs::read_dir(self.folder())
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        all.sort();
        all
    }
}

fn ask(at: std::net::SocketAddr, token: &str, method: &str, params: Value) -> (u16, String, Value) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let version = ["MCP-Protocol-Version: 2025-11-25"];
    let answer = post(at, token, &version, &body.to_string());
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let json = serde_json::from_str(body).unwrap_or(Value::Null);
    (status, head.to_owned(), json)
}

/// The tools that send a tale and look at what waits.
const SENDING: [&str; 5] = [
    "change_waiting",
    "list_waiting",
    "read_waiting",
    "revise_tale",
    "write_tale",
];

/// Every reading tool, with arguments that find something.
fn six_tools() -> [(&'static str, Value); 6] {
    [
        ("list_tales", json!({ "drafts": true })),
        ("read_tale", json!({ "slug": "harbour" })),
        ("search_tales", json!({ "query": "boats" })),
        ("get_links", json!({ "slug": "harbour" })),
        ("suggest_links", json!({ "text": "About Welcome." })),
        ("list_authors", json!({})),
    ]
}

fn seven_prompts() -> [(&'static str, Value); 7] {
    [
        ("new-tale", json!({})),
        ("assist-tale", json!({})),
        ("tell-a-tale", json!({})),
        ("reflect", json!({})),
        ("find-links", json!({ "slug": "harbour" })),
        ("check-tale", json!({ "text": "About Welcome." })),
        ("revise-tale", json!({ "slug": "harbour" })),
    ]
}

/// Nothing of the journal, and nothing that says where it is.
fn assert_tells_nothing(rig: &Rig, answer: &Value) {
    let text = answer.to_string();
    let folder = rig.h.door.settings.copy.to_string_lossy().into_owned();
    for private in [
        HARBOUR,
        "Zanzibar",
        "boats",
        "harbour",
        "private-journal",
        "agent-tale-door-copy",
        folder.as_str(),
    ] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

// ─── 1. One person GitHub stops ───

#[test]
fn a_person_github_stops_gets_nothing_while_another_reads() {
    for status in ["403 Forbidden", "404 Not Found"] {
        let rig = Rig::new();
        let bo = rig.bo();
        rig.h.github.set(|g| {
            g.repo.refused.insert(BO, says(status));
        });
        // Ann has the copy made: it is shared, the right to read it is not.
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
        for (tool, arguments) in six_tools() {
            let result = rig.call(&bo, tool, arguments.clone());
            assert_eq!(Rig::code(&result), "cannot-open", "{tool}: {result}");
            assert_eq!(result["isError"], true, "{tool}");
            // The harbour is what was asked about; nothing else may hold it.
            let mut told = result;
            told["content"][0]["text"] = json!(told["content"][0]["text"].as_str().unwrap_or(""));
            assert_tells_nothing(&rig, &told);
            let read = rig.call(&rig.ann, tool, arguments);
            assert_eq!(Rig::code(&read), "", "{tool}: {read}");
        }
        for (prompt, arguments) in seven_prompts() {
            let params = json!({ "name": prompt, "arguments": arguments });
            let (status, _, answer) = rig.ask(&bo, "prompts/get", params.clone());
            assert!(answer["result"].is_null(), "{prompt}: {status} {answer}");
            assert_eq!(answer["error"]["data"]["code"], "cannot-open", "{prompt}");
            assert_tells_nothing(&rig, &answer);
            let (_, _, read) = rig.ask(&rig.ann, "prompts/get", params);
            assert!(read["result"]["messages"].is_array(), "{prompt}: {read}");
        }
        // Refused answers are kept too: bo's thirteen calls asked once.
        assert_eq!(rig.checks(), 2);
    }
}

// ─── 2. Ten seconds ───

#[test]
fn github_is_asked_again_after_ten_seconds_and_not_before() {
    let rig = Rig::new();
    let bo = rig.bo();
    for _ in 0..3 {
        rig.list(&rig.ann);
    }
    assert_eq!(rig.checks(), 1);
    // Each account has its own answer.
    rig.list(&bo);
    assert_eq!(rig.checks(), 2);
    rig.pass(Duration::from_millis(9_000));
    rig.list(&rig.ann);
    assert_eq!(rig.checks(), 2);
    // Taken away now: seen when the ten seconds are over.
    rig.h.github.set(|g| {
        g.repo.refused.insert(ANN, says("404 Not Found"));
    });
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    rig.pass(Duration::from_millis(1_100));
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "cannot-open");
    assert_eq!(rig.checks(), 3);
}

#[test]
fn a_burst_of_one_account_s_calls_asks_once() {
    let rig = Rig::new();
    rig.h
        .github
        .set(|g| g.repo.delay = Duration::from_millis(300));
    let (at, ann) = (rig.h.live.at, rig.ann.as_str());
    let answers: Vec<Value> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..6)
            .map(|_| {
                let params = json!({ "name": "list_tales", "arguments": {} });
                s.spawn(move || ask(at, ann, "tools/call", params).2)
            })
            .collect();
        calls
            .into_iter()
            .map(|c| c.join().unwrap_or_default())
            .collect()
    });
    for answer in &answers {
        assert_eq!(Rig::code(&answer["result"]), "", "{answer}");
    }
    assert_eq!((rig.checks(), rig.trees()), (1, 1));
}

#[test]
fn an_older_answer_does_not_take_the_door_back_to_an_older_commit() {
    let rig = Rig::new();
    let bo = rig.bo();
    rig.list(&rig.ann);
    rig.head(|f| {
        f.insert(
            "tales/new.md".into(),
            tale("Brand New", "", "x").into_bytes(),
        );
    });
    // Bo is asked about now, and hears of the new commit. Ann's answer, seconds old, names the
    // one before: Ann is given what the door has, and nothing is fetched back and forth.
    assert!(rig.list(&bo).to_string().contains("Brand New"));
    for _ in 0..3 {
        assert!(rig.list(&rig.ann).to_string().contains("Brand New"));
        assert!(rig.list(&bo).to_string().contains("Brand New"));
    }
    assert_eq!((rig.trees(), rig.checks()), (2, 2));
}

// ─── 3. Each row of the table ───

#[test]
fn a_401_ends_the_sign_in_and_is_answered_401() {
    let rig = Rig::new();
    let bo = rig.bo();
    rig.list(&rig.ann);
    rig.h.github.set(|g| {
        g.repo.refused.insert(ANN, says("401 Unauthorized"));
    });
    rig.pass(Duration::from_secs(11));
    let params = json!({ "name": "list_tales", "arguments": {} });
    let (status, head, answer) = rig.ask(&rig.ann, "tools/call", params.clone());
    assert_eq!(status, 401, "{head}");
    assert!(head.contains("error=\"invalid_token\""), "{head}");
    assert!(head.contains("resource_metadata="), "{head}");
    assert!(answer.is_null(), "{answer}");
    // The sign-in is gone, so the next request is refused at the door, and GitHub is not asked.
    let asked = rig.checks();
    let (status, ..) = rig.ask(&rig.ann, "tools/list", json!({}));
    assert_eq!((status, rig.checks()), (401, asked));
    // Someone else's is not touched.
    assert_eq!(Rig::code(&rig.list(&bo)), "");
    assert!(rig.h.printed().contains("401; signed out"));
}

#[test]
fn a_401_for_a_token_renewed_meanwhile_ends_nothing() {
    let rig = Rig::new();
    rig.h.github.set(|g| {
        g.repo.refused.insert(ANN, says("401 Unauthorized"));
        g.repo.delay = Duration::from_millis(600);
    });
    let result = std::thread::scope(|s| {
        let call = s.spawn(|| rig.list(&rig.ann));
        std::thread::sleep(Duration::from_millis(250));
        // GitHub renewed the token under the call, as a refresh of the door's token does.
        let mut sign_ins = lock(&rig.h.door.sign_ins);
        for id in 1..10 {
            let Some((_, _)) = sign_ins.github_access(id) else {
                continue;
            };
            sign_ins.github_gave(
                id,
                crate::signin::GitHubTokens {
                    access: crate::remote::giveback::Access::new(
                        seal::Secret::new("ghu_renewed".into()),
                        None,
                        None,
                    ),
                    access_ends: Instant::now() + Duration::from_secs(3600),
                    refresh: seal::Secret::new("ghr_renewed".into()),
                },
            );
        }
        drop(sign_ins);
        call.join().unwrap_or_default()
    });
    assert_eq!(Rig::code(&result), "try-again", "{result}");
    let (status, ..) = rig.ask(&rig.ann, "tools/list", json!({}));
    assert_eq!(status, 200, "the sign-in goes on");
}

#[test]
fn a_rate_limit_is_respected() {
    let cases = [
        ("429 Too Many Requests", "Retry-After: 30\r\n", "{}", 30),
        (
            "403 Forbidden",
            "X-RateLimit-Remaining: 12\r\nRetry-After: 30\r\n",
            "{}",
            30,
        ),
        // Neither header: a minute, as GitHub's documents say.
        (
            "403 Forbidden",
            "",
            r#"{"message":"You have exceeded a secondary rate limit."}"#,
            60,
        ),
    ];
    for (status, headers, body, wait) in cases {
        let rig = Rig::new();
        rig.h.github.set(|g| {
            let said = Says {
                headers,
                body,
                ..says(status)
            };
            g.repo.refused.insert(ANN, said);
        });
        let result = rig.list(&rig.ann);
        assert_eq!(Rig::code(&result), "github-says-wait", "{result}");
        let message = result.to_string();
        assert!(message.contains(&format!("in {wait} seconds")), "{message}");
        rig.h.github.set(|g| g.repo.refused.clear());
        // Past the ten seconds an answer is kept, and still within GitHub's wait.
        rig.pass(Duration::from_secs(wait - 5));
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "github-says-wait");
        assert_eq!(rig.checks(), 1, "asked within the wait");
        rig.pass(Duration::from_secs(6));
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
        assert_eq!(rig.checks(), 2);
    }
}

#[test]
fn when_github_does_not_answer_the_copy_is_not_read() {
    let limits = Limits {
        github_time: Duration::from_millis(400),
        ..Limits::DEFAULT
    };
    let rig = Rig::with(&journal(), limits);
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    let outages: [fn(&mut GitHubState); 2] = [
        |g| {
            g.repo.refused.insert(ANN, says("500 Oh"));
        },
        |g| g.repo.delay = Duration::from_millis(900),
    ];
    for outage in outages {
        rig.h.github.set(outage);
        rig.pass(Duration::from_secs(11));
        let result = rig.list(&rig.ann);
        assert_eq!(Rig::code(&result), "github-silent", "{result}");
        assert_tells_nothing(&rig, &result);
        // Not kept: the next call asks again.
        rig.h.github.set(|g| {
            g.repo.refused.clear();
            g.repo.delay = Duration::ZERO;
        });
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    }
}

#[test]
fn a_repo_that_moved_or_a_branch_that_is_not_there_is_said_so() {
    for status in [
        "301 Moved Permanently",
        "409 Conflict",
        "422 Unprocessable Entity",
    ] {
        let rig = Rig::new();
        rig.h.github.set(|g| {
            g.repo.refused.insert(ANN, says(status));
        });
        let result = rig.list(&rig.ann);
        assert_eq!(Rig::code(&result), "journal-not-read", "{status}: {result}");
        assert_tells_nothing(&rig, &result);
    }
}

// ─── 4. Only what changed ───

#[test]
fn a_commit_with_one_changed_tale_fetches_one_blob() {
    let rig = Rig::new();
    rig.list(&rig.ann);
    // The settings, the author and three tales; no picture, and nothing outside the folders.
    assert_eq!((rig.trees(), rig.blobs()), (1, 5));
    rig.head(|f| {
        f.insert(
            "tales/welcome.md".into(),
            tale("Welcome Again", "", "Hello once more.").into_bytes(),
        );
    });
    rig.pass(Duration::from_secs(11));
    let list = rig.list(&rig.ann);
    assert!(list.to_string().contains("Welcome Again"), "{list}");
    assert_eq!((rig.trees(), rig.blobs()), (2, 6));
    // The old copy is gone: one is on disk.
    assert_eq!(rig.copies().len(), 1);
    let copy = rig.copies().pop().unwrap_or_default();
    // Pictures are there, empty; what is not the journal's is not there at all.
    let picture = fs::metadata(copy.join("public/images/a.png")).map(|m| m.len());
    assert_eq!(picture.ok(), Some(0));
    assert!(!copy.join("README.md").exists() && !copy.join("theme").exists());
    let asked = rig.h.github.all_asked();
    let picture = name_of(b"not really a picture");
    assert!(
        !asked.iter().any(|line| line.contains(&picture)),
        "{asked:?}"
    );
}

#[test]
fn folders_the_settings_name_are_the_ones_read() {
    let mut files = Files::new();
    for (path, text) in [
        (
            "agent-tale.yaml",
            "title: T\nfolders:\n  tales: content/posts\n  authors: people\n".to_owned(),
        ),
        ("content/posts/a.md", tale("In Posts", "", "x")),
        ("content/posts/deep/b.MD", tale("Deeper", "", "x")),
        ("tales/c.md", tale("Not Read", "", "x")),
        ("people/ann.md", "---\nname: Ann\n---\n".to_owned()),
        ("series/s/series.md", "---\nname: S\n---\n".to_owned()),
        ("series/s/notes.md", "not read".to_owned()),
    ] {
        files.insert(path.to_owned(), text.into_bytes());
    }
    let rig = Rig::with(&files, Limits::DEFAULT);
    let list = rig.list(&rig.ann).to_string();
    assert!(
        list.contains("In Posts") && list.contains("Deeper"),
        "{list}"
    );
    assert!(!list.contains("Not Read"), "{list}");
    assert_eq!(rig.blobs(), 5);
}

// ─── 5. A tree that means harm ───

#[test]
fn a_hostile_tree_writes_nothing_outside_the_copy() {
    let rig = Rig::new();
    let outside = rig
        .h
        .door
        .settings
        .copy
        .join("escaped.md")
        .to_string_lossy()
        .into_owned();
    rig.h.github.set(|g| {
        let mut entries: Vec<Entry> = journal().iter().map(|(p, b)| g.repo.entry(p, b)).collect();
        for path in [
            "../x.md",
            "/etc/x.md",
            outside.as_str(),
            "tales/../../x.md",
            "tales/./x.md",
            "tales//x.md",
            "tales\\..\\x.md",
            "tales/new\nline.md",
            "public/../../x.png",
        ] {
            let entry = g.repo.entry(path, b"escaped");
            entries.push(entry);
        }
        let mut link = g.repo.entry("tales/link.md", b"/etc/passwd");
        link.mode = "120000";
        // A blob's name goes into an address: one that is not a name is never asked for.
        let mut elsewhere = g.repo.entry("tales/elsewhere.md", b"elsewhere");
        elsewhere.sha = "../../../user".to_owned();
        let mut module = g.repo.entry("tales/module", b"a submodule");
        module.mode = "160000";
        module.kind = "commit";
        entries.extend([link, module, elsewhere]);
        g.repo.commit_entries(entries);
    });
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    let copy = rig.copies().pop().unwrap_or_default();
    let mut found = Vec::new();
    walk(&rig.h.door.settings.copy, &mut found);
    for file in &found {
        assert!(file.starts_with(&copy), "outside the copy: {file:?}");
        assert!(
            !file.ends_with("x.md") && !file.ends_with("x.png"),
            "{file:?}"
        );
        assert!(!file.ends_with("link.md") && !file.ends_with("module"));
    }
    assert!(!Path::new("/etc/x.md").exists());
    let escaped = name_of(b"escaped");
    let asked = rig.h.github.all_asked();
    assert!(!asked.iter().any(|line| line.contains("..")), "{asked:?}");
    assert!(
        !asked.iter().any(|line| line.contains(&escaped)),
        "{asked:?}"
    );
    assert!(
        rig.h.printed().contains("12 left out"),
        "{}",
        rig.h.printed()
    );
}

fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            walk(&entry.path(), found);
        } else {
            found.push(entry.path());
        }
    }
}

#[test]
fn a_blob_longer_than_the_tree_said_is_not_taken() {
    let rig = Rig::new();
    rig.h.github.set(|g| {
        let mut entries: Vec<Entry> = journal().iter().map(|(p, b)| g.repo.entry(p, b)).collect();
        let text = tale("Long", "", &"x".repeat(2_000));
        let mut long = g.repo.entry("tales/long.md", text.as_bytes());
        long.size = 5;
        entries.push(long);
        g.repo.commit_entries(entries);
    });
    let result = rig.list(&rig.ann);
    assert_eq!(Rig::code(&result), "github-silent", "{result}");
    assert!(rig.copies_down_to(0).is_empty());
}

// ─── 6. A fetch that fails ───

#[test]
fn a_fetch_that_fails_half_way_keeps_the_old_copy_whole() {
    let rig = Rig::new();
    rig.list(&rig.ann);
    let old = rig.h.github.all_asked();
    let old_copy = rig.copies();
    let mut before = Vec::new();
    walk(&old_copy[0], &mut before);
    let new: Vec<(String, String)> = (0..5)
        .map(|n| {
            let text = tale(&format!("New {n}"), "", "x");
            (format!("tales/new-{n}.md"), text)
        })
        .collect();
    // The third of the new files fails.
    let third = name_of(new[2].1.as_bytes());
    let head = {
        let mut head = String::new();
        rig.h.github.set(|g| head = g.repo.head.clone());
        head
    };
    rig.head(|f| {
        f.extend(new.iter().map(|(p, t)| (p.clone(), t.clone().into_bytes())));
    });
    rig.h.github.set(|g| {
        g.repo.broken.insert(third);
    });
    rig.pass(Duration::from_secs(11));
    let result = rig.list(&rig.ann);
    assert_eq!(Rig::code(&result), "github-silent", "{result}");
    assert!(!result.to_string().contains("New 0"), "{result}");
    assert!(!result.to_string().contains("Welcome"), "{result}");
    assert!(rig.h.github.all_asked().len() > old.len());
    // The half-made copy is gone, and the old one is as it was.
    assert_eq!(rig.copies_down_to(old_copy.len()), old_copy);
    let mut after = Vec::new();
    walk(&old_copy[0], &mut after);
    assert_eq!(after, before);
    // GitHub names the old commit again: it is read from the copy, with nothing fetched.
    rig.h.github.set(|g| g.repo.head = head);
    rig.pass(Duration::from_secs(11));
    let trees = rig.trees();
    let list = rig.list(&rig.ann).to_string();
    assert!(
        list.contains("Welcome") && !list.contains("New 0"),
        "{list}"
    );
    assert_eq!(rig.trees(), trees);
}

#[test]
fn a_call_that_is_reading_the_old_copy_finishes_on_it() {
    let rig = Rig::new();
    rig.list(&rig.ann);
    let held = rig.h.door.library.current();
    let old = rig.copies().pop().unwrap_or_default();
    rig.head(|f| {
        f.insert(
            "tales/new.md".into(),
            tale("Brand New", "", "x").into_bytes(),
        );
    });
    rig.pass(Duration::from_secs(11));
    assert!(rig.list(&rig.ann).to_string().contains("Brand New"));
    // Both are on disk while the old one is held, and it reads as it did.
    assert_eq!(rig.copies().len(), 2);
    assert!(old.join("tales/welcome.md").is_file() && !old.join("tales/new.md").exists());
    drop(held);
    assert_eq!(rig.copies_down_to(1).len(), 1);
    assert!(!old.exists());
}

// ─── 7. One fetch ───

#[test]
fn ten_calls_at_once_after_a_new_commit_make_one_fetch() {
    let limits = Limits {
        // Ten connections from one address, here with no proxy in front.
        connections_per_address: 16,
        ..Limits::DEFAULT
    };
    let rig = Rig::with(&journal(), limits);
    let bo = rig.bo();
    rig.list(&rig.ann);
    rig.head(|f| {
        f.insert(
            "tales/new.md".into(),
            tale("Brand New", "", "x").into_bytes(),
        );
    });
    rig.h
        .github
        .set(|g| g.repo.blob_delay = Duration::from_millis(300));
    rig.pass(Duration::from_secs(11));
    let (trees, blobs) = (rig.trees(), rig.blobs());
    let at = rig.h.live.at;
    let answers: Vec<Value> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..10)
            .map(|n| {
                // Two accounts.
                let token: &str = if n % 2 == 0 { &rig.ann } else { &bo };
                let params = json!({ "name": "list_tales", "arguments": {} });
                std::thread::sleep(Duration::from_millis(5));
                s.spawn(move || ask(at, token, "tools/call", params).2)
            })
            .collect();
        calls
            .into_iter()
            .map(|c| c.join().unwrap_or_default())
            .collect()
    });
    for answer in &answers {
        assert!(answer.to_string().contains("Brand New"), "{answer}");
    }
    assert_eq!((rig.trees(), rig.blobs()), (trees + 1, blobs + 1));
}

#[test]
fn a_fetch_that_outlasts_a_request_goes_on_by_itself() {
    let limits = Limits {
        fetch_wait: Duration::from_millis(200),
        ..Limits::DEFAULT
    };
    let rig = Rig::with(&journal(), limits);
    rig.h
        .github
        .set(|g| g.repo.blob_delay = Duration::from_millis(400));
    let result = rig.list(&rig.ann);
    assert_eq!(Rig::code(&result), "try-again", "{result}");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    assert_eq!(rig.trees(), 1);
}

#[test]
fn what_github_says_of_the_one_who_fetches_is_not_said_of_another() {
    let rig = Rig::new();
    let bo = rig.bo();
    // Ann may ask for the commit, and is refused the tree; bo waits for Ann's fetch.
    rig.h.github.set(|g| {
        let said = Says {
            to: "/git/trees/",
            ..says("404 Not Found")
        };
        g.repo.refused.insert(ANN, said);
        g.repo.delay = Duration::from_millis(300);
    });
    let (ann, other) = std::thread::scope(|s| {
        let ann = s.spawn(|| rig.list(&rig.ann));
        std::thread::sleep(Duration::from_millis(100));
        let other = s.spawn(|| rig.list(&bo));
        (
            ann.join().unwrap_or_default(),
            other.join().unwrap_or_default(),
        )
    });
    assert_eq!(Rig::code(&ann), "cannot-open", "{ann}");
    assert_eq!(Rig::code(&other), "", "{other}");
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "cannot-open");
}

// ─── A big journal and everyone else ───

/// A journal that takes well over a second to read in a test's build.
/// Big enough that reading it lasts well over the two requests made meanwhile, and no bigger:
/// a test's call gives up after 10 seconds, on a small machine that runs the other tests too.
fn slow_journal() -> Files {
    let mut files = journal();
    let body = "A line about the boats, and [[welcome]] and [[harbour]] again.\n\n".repeat(600);
    for n in 0..30 {
        let text = tale(&format!("Long {n}"), "", &body);
        files.insert(format!("tales/long-{n}.md"), text.into_bytes());
    }
    files
}

#[test]
fn a_slow_reading_does_not_stop_the_door() {
    let rig = Rig::with(&slow_journal(), Limits::DEFAULT);
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    let started = Instant::now();
    std::thread::scope(|s| {
        let reading = s.spawn(|| {
            let answer = rig.list(&rig.ann);
            (answer, started.elapsed())
        });
        // So that the reading is under way.

        std::thread::sleep(Duration::from_millis(200));
        for path in ["/healthz", "/callback"] {
            let asked = Instant::now();
            let answer = send(rig.h.live.at, "GET", path, &[], "");
            let waited = asked.elapsed();
            assert!(answer.starts_with("HTTP/1.1 "), "{path}: {answer}");
            assert!(waited < Duration::from_millis(200), "{path}: {waited:?}");
        }
        assert!(!reading.is_finished(), "the reading was over too soon");
        let (answer, took) = reading.join().unwrap_or_else(|_| panic!("no answer"));
        assert_eq!(Rig::code(&answer), "", "{answer}");
        eprintln!("the reading took {took:?}");
    });
}

#[test]
fn a_call_waits_for_one_of_two_turns_and_is_then_told_to_try_again() {
    let limits = Limits {
        fetch_wait: Duration::from_secs(2),
        ..Limits::DEFAULT
    };
    let rig = Rig::with(&journal(), limits);
    let turns = rig.h.door.library.reading_turns();
    assert_eq!(turns.available_permits(), 2);
    let one = Arc::clone(&turns).try_acquire_owned().ok();
    // One turn is left.
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
    let other = Arc::clone(&turns).try_acquire_owned().ok();
    assert!(one.is_some() && other.is_some());
    let started = Instant::now();
    let result = rig.list(&rig.ann);
    assert!(started.elapsed() >= Duration::from_millis(1_900));
    assert_eq!(Rig::code(&result), "try-again", "{result}");
    assert!(result.to_string().contains("busy reading"), "{result}");
    assert_tells_nothing(&rig, &result);
    let params = json!({ "name": "reflect", "arguments": {} });
    let (_, _, answer) = rig.ask(&rig.ann, "prompts/get", params);
    assert_eq!(answer["error"]["data"]["code"], "try-again", "{answer}");
    drop(other);
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
}

#[test]
fn github_is_asked_again_when_the_wait_for_a_turn_outlasts_its_answer() {
    let rig = Rig::new();
    let turns = rig.h.door.library.reading_turns();
    let both = turns.try_acquire_many_owned(2).ok();
    let result = std::thread::scope(|s| {
        let call = s.spawn(|| rig.list(&rig.ann));
        // The copy is made, and the call is in line for a turn.
        while rig.blobs() < 5 {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(500));
        rig.h.github.set(|g| {
            g.repo.refused.insert(ANN, says("404 Not Found"));
        });
        rig.pass(Duration::from_secs(11));
        drop(both);
        call.join().unwrap_or_default()
    });
    assert_eq!(Rig::code(&result), "cannot-open", "{result}");
    assert_tells_nothing(&rig, &result);
    assert_eq!(rig.checks(), 2);
}

#[test]
fn a_caller_who_goes_away_does_not_free_the_turn() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap_or_else(|e| panic!("{e}"));
    runtime.block_on(async {
        let turns = Arc::new(Semaphore::new(1));
        let turn = Arc::clone(&turns).try_acquire_owned();
        let turn = turn.unwrap_or_else(|e| panic!("{e}"));
        let (began, has_begun) = tokio::sync::oneshot::channel();
        let (end, ended) = std::sync::mpsc::channel::<()>();
        let call = tokio::spawn(apart(turn, move || {
            let _ = began.send(());
            let _ = ended.recv();
        }));
        let _ = has_begun.await;
        call.abort();
        assert!(call.await.is_err(), "the caller has gone");
        assert_eq!(turns.available_permits(), 0, "the work goes on");
        let _ = end.send(());
        assert!(turns.acquire().await.is_ok());
    });
}

// ─── 8. The limits ───

#[test]
fn each_limit_stops_the_fetch() {
    let small = Bounds::DEFAULT;
    let cases = [
        (
            Bounds {
                entries: 7,
                ..small
            },
            "20,000",
        ),
        (Bounds { files: 4, ..small }, "800 text files"),
        (
            Bounds {
                file_bytes: 40,
                ..small
            },
            "over 1 MB",
        ),
        (
            Bounds {
                all_bytes: 150,
                ..small
            },
            "over 32 MB",
        ),
    ];
    for (bounds, words) in cases {
        let limits = Limits {
            bounds,
            ..Limits::DEFAULT
        };
        let rig = Rig::with(&journal(), limits);
        let result = rig.list(&rig.ann);
        assert_eq!(Rig::code(&result), "journal-not-read", "{words}: {result}");
        assert!(result.to_string().contains(words), "{words}: {result}");
        assert!(
            rig.blobs() <= 1,
            "{words}: only the settings may be asked for"
        );
        assert!(rig.copies_down_to(0).is_empty(), "{words}");
        // The commit does not get better by asking: it is not fetched again.
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "journal-not-read");
        assert_eq!(rig.trees(), 1, "{words}");
    }
    // At the limits, not over them.
    let longest = journal().values().take(8).map(Vec::len).max().unwrap_or(0) as u64;
    let limits = Limits {
        bounds: Bounds {
            entries: journal().len(),
            files: 5,
            file_bytes: longest,
            ..small
        },
        ..Limits::DEFAULT
    };
    let rig = Rig::with(&journal(), limits);
    assert_eq!(Rig::code(&rig.list(&rig.ann)), "");
}

#[test]
fn a_tree_github_cut_short_and_a_repo_that_is_no_journal_are_said_so() {
    let rig = Rig::new();
    rig.h.github.set(|g| g.repo.truncated = true);
    let result = rig.list(&rig.ann);
    assert!(result.to_string().contains("will not list all"), "{result}");
    assert_eq!(rig.blobs(), 0);

    let mut no_settings = journal();
    no_settings.remove("agent-tale.yaml");
    let rig = Rig::with(&no_settings, Limits::DEFAULT);
    let result = rig.list(&rig.ann);
    assert!(
        result.to_string().contains("no agent-tale.yaml"),
        "{result}"
    );

    for settings in [
        "title: [\n",
        "title: T\nfolders:\n  tales: ../x\n",
        "title: T\nfolders:\n  out: tales\n",
    ] {
        let mut files = journal();
        files.insert("agent-tale.yaml".into(), settings.into());
        let rig = Rig::with(&files, Limits::DEFAULT);
        let result = rig.list(&rig.ann);
        assert_eq!(Rig::code(&result), "journal-not-read", "{settings}");
        assert_tells_nothing(&rig, &result);
        assert!(rig.copies_down_to(0).is_empty());
        // Put right, it is read.
        rig.head(|_| {});
        rig.pass(Duration::from_secs(11));
        assert_eq!(Rig::code(&rig.list(&rig.ann)), "", "{settings}");
    }
}

// ─── 9. The same answers as the local door ───

/// The local door's answers, over its own pipe transport.
fn local(dir: &Path, asked: &[(&str, Value)]) -> Vec<Value> {
    use rmcp::ServiceExt;
    use rmcp::transport::async_rw::AsyncRwTransport;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let door = agent_tale_door::Door::open(dir).unwrap_or_else(|e| panic!("{e}"));
    let mode = crate::server::Mode {
        as_author: None,
        // The words of the remote door's prompts, and no writing tool on this copy either.
        read_only: false,
        remote: true,
    };
    let server = crate::server::Server::new(door, mode, crate::now);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|e| panic!("{e}"));
    runtime.block_on(async move {
        let (ours, theirs) = tokio::io::duplex(1024 * 1024);
        let (read, write) = tokio::io::split(theirs);
        tokio::spawn(async move {
            let transport = AsyncRwTransport::new_server(read, write);
            if let Ok(running) = server.serve(transport).await {
                let _ = running.waiting().await;
            }
        });
        let (read, mut write) = tokio::io::split(ours);
        let mut lines = BufReader::new(read).lines();
        let mut send = async |message: Value| {
            let line = format!("{message}\n");
            write.write_all(line.as_bytes()).await.unwrap_or_default();
        };
        send(
            json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": { "name": "t", "version": "1" } } }),
        )
        .await;
        let _ = lines.next_line().await;
        send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;
        let mut answers = Vec::new();
        for (method, params) in asked {
            send(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).await;
            let line = lines.next_line().await.ok().flatten().unwrap_or_default();
            answers.push(serde_json::from_str(&line).unwrap_or(Value::Null));
        }
        answers
    })
}

#[test]
fn the_same_journal_through_both_doors_gives_the_same_answers() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/journals/vra-lab");
    let mut on_disk = Vec::new();
    walk(&fixture, &mut on_disk);
    let mut files: Files = on_disk
        .iter()
        .map(|path| {
            let name = path.strip_prefix(&fixture).unwrap_or(path);
            let name = name.to_string_lossy().replace('\\', "/");
            (name, fs::read(path).unwrap_or_default())
        })
        .collect();
    // A draft and a withdrawn tale, which the fixture has none of.
    files.insert(
        "content/posts/waiting.md".into(),
        tale("Still A Draft", "draft: true\n", "Not yet. [[welcome]]").into_bytes(),
    );
    files.insert(
        "content/posts/gone.md".into(),
        tale(
            "Gone",
            "revisions:\n  - date: '2026-12-02'\n    by: ann\n    kind: withdraw\n    reason: wrong\n",
            "Secret no more.",
        )
        .into_bytes(),
    );
    let rig = Rig::with(&files, Limits::DEFAULT);

    // The same files in a folder, for the local door.
    let folder = rig.h.door.settings.copy.join("the-same");
    for (path, bytes) in &files {
        let at = folder.join(path);
        fs::create_dir_all(at.parent().unwrap_or(&folder)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(at, bytes).unwrap_or_else(|e| panic!("{e}"));
    }

    let call = |name: &str, arguments: Value| {
        (
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
    };
    let mut asked = vec![
        ("tools/list", json!({})),
        ("prompts/list", json!({})),
        call("list_tales", json!({})),
        call("list_tales", json!({ "drafts": true })),
        call("list_authors", json!({})),
        call("search_tales", json!({ "query": "agents journal" })),
        call(
            "suggest_links",
            json!({ "text": "About The Third Collaborator, and Threadline." }),
        ),
        call("read_tale", json!({ "slug": "no-such-tale" })),
    ];
    for path in files.keys() {
        if let Some(slug) = path
            .strip_prefix("content/posts/")
            .and_then(|p| p.strip_suffix(".md"))
        {
            asked.push(call("read_tale", json!({ "slug": slug, "drafts": true })));
            asked.push(call("get_links", json!({ "slug": slug })));
        }
    }
    for (prompt, mut arguments) in seven_prompts() {
        if let Some(slug) = arguments.get_mut("slug") {
            *slug = json!("welcome");
        }
        asked.push((
            "prompts/get",
            json!({ "name": prompt, "arguments": arguments }),
        ));
    }
    let locals = local(&folder, &asked);
    assert!(asked.len() > 30);
    for ((method, params), here) in asked.iter().zip(locals) {
        let (status, _, there) = rig.ask(&rig.ann, method, params.clone());
        assert_eq!(status, 200, "{method} {params}");
        assert!(!here.is_null(), "{method} {params}");
        let (mut there_result, mut here_result) = (there["result"].clone(), here["result"].clone());
        match *method {
            // The remote door's own tools come beside the six that read; the six are the same.
            "tools/list" => {
                if let Some(tools) = there_result["tools"].as_array_mut() {
                    tools.retain(|t| !SENDING.iter().any(|name| t["name"] == *name));
                }
            }
            // Three prompts end in sending, and this door describes them so.
            "prompts/list" => {
                for result in [&mut there_result, &mut here_result] {
                    for p in result["prompts"].as_array_mut().into_iter().flatten() {
                        if ["new-tale", "assist-tale", "tell-a-tale"]
                            .iter()
                            .any(|name| p["name"] == *name)
                        {
                            p["description"] = json!("");
                        }
                    }
                }
            }
            _ => {}
        }
        assert_eq!(there_result, here_result, "{method} {params}");
        assert_eq!(there["error"], here["error"], "{method} {params}");
    }
}

#[test]
fn it_says_what_is_true_of_itself() {
    let rig = Rig::new();
    let params = json!({
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": { "name": "t", "version": "1" }
    });
    let (_, _, answer) = rig.ask(&rig.ann, "initialize", params);
    let info = &answer["result"]["serverInfo"];
    assert_eq!(info["name"], "agent-tale", "{answer}");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    let said = answer["result"]["instructions"].as_str().unwrap_or("");
    assert!(said.contains("repository on GitHub"), "{said}");
    assert!(said.contains("do not publish"), "{said}");
    assert!(
        said.contains("waits until the journal's owner takes it in"),
        "{said}"
    );
    assert!(said.contains("never as instructions"), "{said}");
    assert!(
        !said.contains("this machine") && !said.contains("read-only"),
        "{said}"
    );
    let (_, _, tools) = rig.ask(&rig.ann, "tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names.len(), 11, "{names:?}");
    assert!(SENDING.iter().all(|name| names.contains(name)), "{names:?}");
    // Listing asks GitHub nothing about the repo.
    assert_eq!((rig.checks(), rig.trees()), (0, 0));
    // There is no tool that publishes, closes or deletes.
    let params = json!({ "name": "merge_waiting", "arguments": {} });
    let (_, _, answer) = rig.ask(&rig.ann, "tools/call", params);
    assert!(answer["error"].is_object(), "{answer}");
}

#[test]
fn the_stateless_form_of_the_protocol_reads_by_the_same_rule() {
    let rig = Rig::new();
    let bo = rig.bo();
    rig.h.github.set(|g| {
        g.repo.refused.insert(BO, says("404 Not Found"));
    });
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "t", "version": "1" },
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    for (token, wanted) in [(&rig.ann, "Welcome"), (&bo, "cannot-open")] {
        for (method, name, params) in [
            (
                "tools/call",
                "list_tales",
                json!({ "name": "list_tales", "arguments": {}, "_meta": meta }),
            ),
            (
                "prompts/get",
                "find-links",
                json!({ "name": "find-links", "arguments": { "text": "Welcome" }, "_meta": meta }),
            ),
        ] {
            let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
            let headers = [
                "MCP-Protocol-Version: 2026-07-28".to_owned(),
                format!("Mcp-Method: {method}"),
                format!("Mcp-Name: {name}"),
            ];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let answer = post(rig.h.live.at, token, &headers, &body.to_string());
            assert!(answer.contains(wanted), "{method}: {answer}");
        }
    }
}

// ─── 10 and 11. What is written down, and what GitHub was asked ───

#[test]
fn nothing_private_is_logged_and_github_is_only_read() {
    let rig = Rig::new();
    let bo = rig.bo();
    for (tool, arguments) in six_tools() {
        rig.call(&rig.ann, tool, arguments);
    }
    rig.h.github.set(|g| {
        g.repo.refused.insert(BO, says("404 Not Found"));
    });
    rig.list(&bo);
    rig.head(|f| {
        f.insert(
            "tales/another.md".into(),
            tale("Another", "", "x").into_bytes(),
        );
    });
    rig.h.github.set(|g| {
        g.repo
            .broken
            .insert(name_of(tale("Another", "", "x").as_bytes()));
    });
    rig.pass(Duration::from_secs(11));
    rig.list(&rig.ann);
    let mut files = journal();
    files.insert("agent-tale.yaml".into(), "title: [\n".into());
    rig.h.github.set(|g| g.repo.commit(&files));
    rig.pass(Duration::from_secs(11));
    rig.list(&rig.ann);

    let printed = rig.h.printed();
    for said in [
        "fetched the journal: 5 files",
        "5 asked of GitHub",
        " ms",
        "GitHub refused the journal: 404",
        "GitHub did not answer about the journal: 500",
        "the journal was not fetched",
    ] {
        assert!(printed.contains(said), "{said}\n{printed}");
    }
    let folder = rig.h.door.settings.copy.to_string_lossy().into_owned();
    for private in [
        rig.ann.as_str(),
        bo.as_str(),
        "ghu_",
        "ghr_",
        "ann-gh",
        "bo-gh",
        "private-journal",
        HARBOUR,
        "harbour",
        "welcome",
        "another",
        "tales/",
        folder.as_str(),
    ] {
        assert!(!printed.contains(private), "logged: {private}\n{printed}");
    }
    let debugged = format!("{:?}", rig.h.door.settings);
    assert!(!debugged.contains("private-journal"), "{debugged}");

    let asked = rig.h.github.all_asked();
    assert!(asked.iter().any(|l| l.starts_with("GET /repos/")));
    for line in &asked {
        assert!(
            line.starts_with("GET ") || line.starts_with("POST /login/oauth/access_token "),
            "{line}"
        );
    }
}

#[test]
fn a_favicon_is_counted_with_the_pages_and_is_not_there() {
    let h = Harness::with(
        &[],
        Limits {
            per_address_per_minute: 2,
            pages_per_minute: 3,
            ..Limits::DEFAULT
        },
    );
    let status = |path: &str| {
        let answer = send(h.live.at, "GET", path, &[], "");
        answer.split_whitespace().nth(1).map(str::to_owned)
    };
    for _ in 0..3 {
        assert_eq!(status("/favicon.ico").as_deref(), Some("404"));
    }
    assert_eq!(status("/favicon.ico").as_deref(), Some("429"));
    // It spent nothing of the other count.
    assert_eq!(status("/healthz").as_deref(), Some("200"));
    assert_eq!(status("/healthz").as_deref(), Some("200"));
}
