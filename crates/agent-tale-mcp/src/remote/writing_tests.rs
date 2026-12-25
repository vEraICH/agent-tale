//! What the remote door sends (rust-07d2), against a stand-in for GitHub that keeps refs,
//! commits, trees and pull requests as GitHub does, can fail or lose any one call, and records
//! every request. No real GitHub, account or token is used.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use agent_tale_core::{Date, RevisionKind, parse_tale};
use agent_tale_door::{Door, NewTale, Revise};
use serde_json::{Value, json};

use super::Limits;
use super::description::JOINER;
use super::giveback_tests::given_back;
use super::reading_tests::{Files, Repo, Rig, journal, name_of, quick, tale};
use super::signin_tests::{GitHubState, Harness, Taking, WEB};
use crate::prompts::ASSISTED;
use crate::wire;

// ─── The stand-in's side of writing ───

const HERE: &str = "/repos/ann-gh/private-journal/";
/// The repo's number, and a fork's.
const REPO: u64 = 100;
const FORK: u64 = 200;

#[derive(Clone)]
struct Commit {
    tree: String,
    parents: Vec<String>,
    message: String,
}

#[derive(Clone)]
pub(super) struct Pull {
    pub(super) number: u64,
    pub(super) title: String,
    pub(super) body: String,
    pub(super) branch: String,
    base: String,
    from: u64,
    open: bool,
}

/// What goes wrong with a request.
#[derive(Clone, Copy)]
enum Then {
    /// Answered with this status, and nothing done.
    Status(&'static str),
    /// Nothing done, and no answer.
    Lost,
    /// Done, and no answer.
    DoneThenLost,
    /// Done, and answered 500.
    DoneThen500,
    /// First somebody pushes a commit of their own to each tale's branch.
    Push,
}

#[derive(Clone, Copy)]
struct Fault {
    method: &'static str,
    /// What the path after the repo's name begins with, its query and all.
    at: &'static str,
    then: Then,
}

#[derive(Default)]
pub(super) struct Writes {
    refs: BTreeMap<String, String>,
    commits: HashMap<String, Commit>,
    /// The commits of the journal's own branch.
    main: Vec<String>,
    pulls: Vec<Pull>,
    faults: Vec<Fault>,
    made: u32,
}

impl Writes {
    pub(super) fn main_commit(&mut self, sha: &str, tree: String, before: String) {
        let parents = if before.is_empty() {
            Vec::new()
        } else {
            vec![before]
        };
        self.main.push(sha.to_owned());
        self.commits.insert(
            sha.to_owned(),
            Commit {
                tree,
                parents,
                message: "main".into(),
            },
        );
    }
}

impl Repo {
    /// The file at `path` in the commit or tree `at`.
    fn file(&self, at: &str, path: &str) -> Option<Vec<u8>> {
        let entry = self.trees.get(at)?.iter().find(|e| e.path == path)?;
        self.blobs.get(&entry.sha).cloned()
    }

    /// A tree like `base` with `content` at `path`.
    fn tree_with(&mut self, base: &str, path: &str, content: &str) -> Option<String> {
        let mut entries: Vec<_> = self
            .trees
            .get(base)?
            .iter()
            .filter(|e| e.path != path)
            .map(|e| super::reading_tests::Entry {
                path: e.path.clone(),
                mode: e.mode,
                kind: e.kind,
                sha: e.sha.clone(),
                size: e.size,
            })
            .collect();
        entries.push(self.entry(path, content.as_bytes()));
        self.wrote.made += 1;
        let sha = name_of(format!("tree {} {path}", self.wrote.made).as_bytes());
        self.trees.insert(sha.clone(), entries);
        Some(sha)
    }

    fn commit_of(&mut self, tree: &str, parent: &str, message: &str) -> Option<String> {
        let entries = self.trees.get(tree)?;
        let entries: Vec<_> = entries
            .iter()
            .map(|e| super::reading_tests::Entry {
                path: e.path.clone(),
                mode: e.mode,
                kind: e.kind,
                sha: e.sha.clone(),
                size: e.size,
            })
            .collect();
        self.wrote.made += 1;
        let sha = name_of(format!("made {} {message}", self.wrote.made).as_bytes());
        self.trees.insert(sha.clone(), entries);
        self.wrote.commits.insert(
            sha.clone(),
            Commit {
                tree: tree.to_owned(),
                parents: vec![parent.to_owned()],
                message: message.to_owned(),
            },
        );
        Some(sha)
    }

    /// Somebody's own commit on a branch: `content` at `path`.
    fn push_to(&mut self, branch: &str, path: &str, content: &str) {
        let head = self.wrote.refs[branch].clone();
        let tree = self.wrote.commits[&head].tree.clone();
        let tree = self.tree_with(&tree, path, content).unwrap_or_default();
        let commit = self.commit_of(&tree, &head, "by hand").unwrap_or_default();
        self.wrote.refs.insert(branch.to_owned(), commit);
    }

    /// Whether `old` is behind `new`, or is it.
    fn behind(&self, old: &str, new: &str) -> bool {
        new == old
            || self
                .wrote
                .commits
                .get(new)
                .is_some_and(|c| c.parents.iter().any(|p| self.behind(old, p)))
    }

    /// The commits a branch has that the journal's has not, oldest first.
    fn own_commits(&self, branch: &str) -> Vec<String> {
        let mut own = Vec::new();
        let mut at = self.wrote.refs.get(branch).cloned();
        while let Some(sha) = at {
            if self.wrote.main.contains(&sha) {
                break;
            }
            at = self
                .wrote
                .commits
                .get(&sha)
                .and_then(|c| c.parents.first().cloned());
            own.push(sha);
        }
        own.reverse();
        own
    }

    fn pull_json(&self, p: &Pull) -> Value {
        json!({
            "number": p.number,
            "title": p.title,
            "body": p.body,
            "html_url": format!("https://github.com/ann-gh/private-journal/pull/{}", p.number),
            "head": { "ref": p.branch, "sha": self.wrote.refs.get(&p.branch), "repo": { "id": p.from } },
            "base": { "ref": p.base, "repo": { "id": REPO } },
        })
    }

    /// One request about refs, commits, trees, files or pull requests: the status and the body.
    fn write_side(
        &mut self,
        method: &str,
        rest: &str,
        query: &str,
        sent: &str,
    ) -> (&'static str, Vec<u8>) {
        let sent: Value = serde_json::from_str(sent).unwrap_or(Value::Null);
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let query: HashMap<String, String> =
            wire::parse(query).unwrap_or_default().into_iter().collect();
        let asked = |name: &str| query.get(name).cloned().unwrap_or_default();
        let ok = |v: Value| ("200 OK", v.to_string().into_bytes());
        let made = |v: Value| ("201 Created", v.to_string().into_bytes());
        let not_found = ("404 Not Found", b"{}".to_vec());
        let cannot = ("422 Unprocessable Entity", b"{}".to_vec());
        match method {
            "GET" if rest.starts_with("contents/") => {
                let path = decoded(rest.trim_start_matches("contents/"));
                match self.file(&asked("ref"), &path) {
                    Some(bytes) => ("200 OK", bytes),
                    None => not_found,
                }
            }
            "GET" if rest.starts_with("git/ref/heads/") => {
                let branch = decoded(rest.trim_start_matches("git/ref/heads/"));
                match self.wrote.refs.get(&branch) {
                    Some(sha) => ok(json!({ "object": { "sha": sha } })),
                    None => not_found,
                }
            }
            "GET" if rest.starts_with("git/commits/") => {
                match self.wrote.commits.get(&rest["git/commits/".len()..]) {
                    Some(c) => ok(json!({ "tree": { "sha": c.tree }, "message": c.message })),
                    None => not_found,
                }
            }
            "GET" if rest == "pulls" => {
                let found: Vec<Value> = self
                    .wrote
                    .pulls
                    .iter()
                    .filter(|p| asked("state") == "all" || p.open)
                    .filter(|p| query.get("base").is_none_or(|b| *b == p.base))
                    .filter(|p| {
                        query
                            .get("head")
                            .is_none_or(|h| *h == format!("ann-gh:{}", p.branch))
                    })
                    .map(|p| self.pull_json(p))
                    .collect();
                let size: usize = asked("per_page").parse().unwrap_or(30);
                let page: usize = asked("page").parse().unwrap_or(1);
                let found: Vec<Value> = found
                    .into_iter()
                    .skip(size * (page - 1))
                    .take(size)
                    .collect();
                ok(Value::Array(found))
            }
            "GET" if rest.ends_with("/commits") => {
                let number: u64 = rest
                    .split('/')
                    .nth(1)
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                let Some(p) = self.wrote.pulls.iter().find(|p| p.number == number) else {
                    return not_found;
                };
                let all: Vec<Value> = self
                    .own_commits(&p.branch)
                    .iter()
                    .take(asked("per_page").parse().unwrap_or(30))
                    .map(|sha| {
                        let parents: Vec<Value> = self.wrote.commits[sha]
                            .parents
                            .iter()
                            .map(|p| json!({ "sha": p }))
                            .collect();
                        json!({ "sha": sha, "parents": parents })
                    })
                    .collect();
                ok(Value::Array(all))
            }
            "POST" if rest == "git/trees" => {
                let file = &sent["tree"][0];
                match self.tree_with(
                    &text(&sent["base_tree"]),
                    &text(&file["path"]),
                    &text(&file["content"]),
                ) {
                    Some(sha) => made(json!({ "sha": sha })),
                    None => cannot,
                }
            }
            "POST" if rest == "git/commits" => {
                match self.commit_of(
                    &text(&sent["tree"]),
                    &text(&sent["parents"][0]),
                    &text(&sent["message"]),
                ) {
                    Some(sha) => made(json!({ "sha": sha })),
                    None => cannot,
                }
            }
            "POST" if rest == "git/refs" => {
                let branch = text(&sent["ref"]).replacen("refs/heads/", "", 1);
                if self.wrote.refs.contains_key(&branch) {
                    return cannot;
                }
                self.wrote.refs.insert(branch, text(&sent["sha"]));
                made(json!({}))
            }
            "PATCH" if rest.starts_with("git/refs/heads/") => {
                let branch = decoded(rest.trim_start_matches("git/refs/heads/"));
                let sha = text(&sent["sha"]);
                match self.wrote.refs.get(&branch) {
                    Some(old) if self.behind(old, &sha) => {
                        self.wrote.refs.insert(branch, sha);
                        ok(json!({}))
                    }
                    _ => cannot,
                }
            }
            "DELETE" if rest.starts_with("git/refs/heads/") => {
                let branch = decoded(rest.trim_start_matches("git/refs/heads/"));
                if self.wrote.refs.remove(&branch).is_none() {
                    return cannot;
                }
                for p in self.wrote.pulls.iter_mut().filter(|p| p.branch == branch) {
                    p.open = false;
                }
                ("204 No Content", Vec::new())
            }
            "POST" if rest == "pulls" => {
                let branch = text(&sent["head"]);
                if !self.wrote.refs.contains_key(&branch) {
                    return cannot;
                }
                let number = self.wrote.pulls.len() as u64 + 1;
                let pull = Pull {
                    number,
                    title: text(&sent["title"]),
                    body: text(&sent["body"]),
                    branch,
                    base: text(&sent["base"]),
                    from: REPO,
                    open: true,
                };
                let answer = self.pull_json(&pull);
                self.wrote.pulls.push(pull);
                made(answer)
            }
            "PATCH" if rest.starts_with("pulls/") => {
                let number: u64 = rest["pulls/".len()..].parse().unwrap_or(0);
                match self.wrote.pulls.iter_mut().find(|p| p.number == number) {
                    Some(p) => {
                        p.title = text(&sent["title"]);
                        p.body = text(&sent["body"]);
                        ok(json!({}))
                    }
                    None => not_found,
                }
            }
            _ => not_found,
        }
    }
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Answer what the reading stand-in does not: `false` leaves the request to it.
pub(super) fn answer(
    stream: &mut TcpStream,
    state: &Mutex<GitHubState>,
    (method, path, query, sent): (&str, &str, &str, &str),
) -> bool {
    let Some(rest) = path.strip_prefix(HERE) else {
        return false;
    };
    let ours = method != "GET"
        || rest.starts_with("contents/")
        || rest.starts_with("git/ref/")
        || rest.starts_with("git/commits/")
        || rest.starts_with("pulls");
    if !ours {
        return false;
    }
    let (status, body, delay) = {
        let mut s = lock(state);
        let repo = &mut s.repo;
        let target = format!("{rest}?{query}");
        let fault = repo
            .wrote
            .faults
            .iter()
            .position(|f| f.method == method && target.starts_with(f.at))
            .map(|i| repo.wrote.faults.remove(i).then);
        let (status, body) = match fault {
            Some(Then::Status(status)) => (status, b"{}".to_vec()),
            Some(Then::Lost) => ("", Vec::new()),
            Some(Then::DoneThenLost) => {
                repo.write_side(method, rest, query, sent);
                ("", Vec::new())
            }
            Some(Then::DoneThen500) => {
                repo.write_side(method, rest, query, sent);
                ("500 Oh", b"{}".to_vec())
            }
            Some(Then::Push) => {
                let branches: Vec<String> = repo.wrote.refs.keys().cloned().collect();
                for branch in branches {
                    repo.push_to(&branch, "public/images/b.png", "theirs");
                }
                repo.write_side(method, rest, query, sent)
            }
            None => repo.write_side(method, rest, query, sent),
        };
        (status, body, repo.delay)
    };
    std::thread::sleep(delay);
    if !status.is_empty() {
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(&body);
    }
    true
}

fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// ─── A journal, and people who write to it ───

const ACCOUNTS: (&str, &str) = ("AGENT_TALE_DOOR_ACCOUNTS", "ann-gh:1=ann,tim;bo-gh:2=bo");
const HARBOUR: &str = "tales/harbour.md";

fn files() -> Files {
    let mut files = journal();
    for name in ["Ann", "Bo"] {
        files.insert(
            format!("authors/{}.md", name.to_lowercase()),
            format!("---\nname: {name}\nkind: human\n---\n\n{name}.\n").into_bytes(),
        );
    }
    files
}

/// Limits under which writing is not what is being counted.
fn many() -> Limits {
    Limits {
        writes_per_minute: 1000,
        writes_per_hour: 10_000,
        ..Limits::DEFAULT
    }
}

fn rig_with(files: &Files, limits: Limits) -> Rig {
    let h = Harness::with(&[ACCOUNTS], quick(limits));
    h.github.set(|g| g.repo.commit(files));
    let ann = h.sign_in(WEB).access;
    Rig { h, ann }
}

fn rig() -> Rig {
    rig_with(&files(), many())
}

impl Rig {
    fn pulls(&self) -> Vec<Pull> {
        let mut found = Vec::new();
        self.h.github.set(|g| {
            found = g
                .repo
                .wrote
                .pulls
                .iter()
                .filter(|p| p.open)
                .cloned()
                .collect()
        });
        found
    }

    fn branches(&self) -> Vec<String> {
        let mut found = Vec::new();
        self.h
            .github
            .set(|g| found = g.repo.wrote.refs.keys().cloned().collect());
        found
    }

    /// The file a waiting tale's branch holds at `path`.
    fn on_branch(&self, branch: &str, path: &str) -> String {
        let mut found = None;
        self.h.github.set(|g| {
            let head = g.repo.wrote.refs[branch].clone();
            found = g.repo.file(&head, path);
        });
        String::from_utf8(found.unwrap_or_else(|| panic!("no {path} on {branch}")))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    fn message_of(&self, branch: &str) -> String {
        let mut found = String::new();
        self.h.github.set(|g| {
            let head = &g.repo.wrote.refs[branch];
            found = g.repo.wrote.commits[head].message.clone();
        });
        found
    }

    fn fault(&self, method: &'static str, at: &'static str, then: Then) {
        self.h
            .github
            .set(|g| g.repo.wrote.faults.push(Fault { method, at, then }));
    }

    fn write(&self, title: &str, body: &str) -> Value {
        self.call(
            &self.ann,
            "write_tale",
            json!({ "title": title, "body": body }),
        )
    }

    /// The number of what a successful write sent.
    fn sent(result: &Value) -> u64 {
        assert_eq!(result["isError"], false, "{result}");
        result["structuredContent"]["number"]
            .as_u64()
            .unwrap_or_else(|| panic!("{result}"))
    }

    fn change(&self, token: &str, number: u64, mut with: Value) -> Value {
        with["number"] = json!(number);
        self.call(token, "change_waiting", with)
    }

    /// Every request that was not a `GET` is one of the few the door may make.
    fn only_allowed(&self) {
        for line in self.h.github.all_asked() {
            let mut words = line.splitn(3, ' ');
            let method = words.next().unwrap_or("");
            let path = words.next().unwrap_or("");
            let body: Value =
                serde_json::from_str(words.next().unwrap_or("")).unwrap_or(Value::Null);
            if method == "GET" || path == "/login/oauth/access_token" {
                continue;
            }
            assert!(!path.contains("/grant"), "the whole permission: {line}");
            // One token given back (rust-07d3): as the app, and nothing else in it.
            if method == "DELETE" && path == "/applications/Iv1.made-up/token" {
                let keys = body.as_object().map(|o| o.keys().collect::<Vec<_>>());
                assert!(keys.is_some_and(|k| k == ["access_token"]), "{line}");
                continue;
            }
            let rest = path.strip_prefix(HERE).unwrap_or_else(|| panic!("{line}"));
            let keys = || -> Vec<&str> {
                body.as_object()
                    .map(|o| o.keys().map(String::as_str).collect())
                    .unwrap_or_default()
            };
            let tales_file =
                |p: &str| p.starts_with("tales/") && p.ends_with(".md") && !p.contains("..");
            let fine = match (method, rest) {
                ("POST", "git/trees") => {
                    keys() == ["base_tree", "tree"]
                        && body["tree"].as_array().is_some_and(|t| t.len() == 1)
                        && tales_file(body["tree"][0]["path"].as_str().unwrap_or(""))
                        && body["tree"][0]["mode"] == "100644"
                }
                ("POST", "git/commits") => {
                    keys() == ["message", "parents", "tree"]
                        && body["parents"].as_array().is_some_and(|p| p.len() == 1)
                }
                ("POST", "git/refs") => {
                    keys() == ["ref", "sha"]
                        && body["ref"]
                            .as_str()
                            .is_some_and(|r| r.starts_with("refs/heads/tale/"))
                }
                ("POST", "pulls") => {
                    keys() == ["base", "body", "head", "title"]
                        && body["base"] == "main"
                        && body["head"]
                            .as_str()
                            .is_some_and(|h| h.starts_with("tale/"))
                }
                ("PATCH", r) if r.starts_with("git/refs/heads/tale/") => {
                    keys() == ["force", "sha"] && body["force"] == false
                }
                ("PATCH", r) if r.starts_with("pulls/") => keys() == ["body", "title"],
                ("DELETE", r) => r.starts_with("git/refs/heads/tale/") && body.is_null(),
                _ => false,
            };
            assert!(fine, "not an allowed write: {line}");
        }
    }

    /// Every request since `from` that was not about signing in.
    fn asked_since(&self, from: usize) -> Vec<String> {
        self.h.github.all_asked()[from..]
            .iter()
            .map(|l| {
                let mut words = l.splitn(3, ' ');
                let method = words.next().unwrap_or("");
                let path = words.next().unwrap_or("").replace(HERE, "");
                format!("{method} {path}")
            })
            .collect()
    }
}

/// What the remote file says it was dated.
fn dated(text: &str) -> Date {
    let fm = parse_tale("a.md", text)
        .frontmatter
        .unwrap_or_else(|e| panic!("{e:?}"));
    fm.revisions.last().map_or(fm.date, |r| r.date)
}

fn only(mut pulls: Vec<Pull>) -> Pull {
    assert_eq!(pulls.len(), 1, "one pull request");
    pulls.remove(0)
}

// ─── A new tale ───

#[test]
fn a_new_tale_arrives_as_a_pull_request_and_the_journal_is_not_touched() {
    let rig = rig();
    rig.list(&rig.ann);
    let before = rig.h.github.all_asked().len();
    let result = rig.write("A Walk at Low Tide", "Out past [[harbour]].");
    assert_eq!(Rig::sent(&result), 1);
    let said = result["content"][0]["text"].as_str().unwrap_or("");
    assert!(said.starts_with("Sent, and not published"), "{said}");
    assert!(
        said.contains("waits for the journal's owner") && said.contains("/pull/1\n"),
        "{said}"
    );
    assert!(!said.contains("Published"), "{said}");
    assert_eq!(
        result["structuredContent"]["link"],
        "https://github.com/ann-gh/private-journal/pull/1"
    );
    // The whole of what it takes, in order. (The copy is in hand.)
    let asked = rig.asked_since(before);
    let kinds: Vec<&str> = asked
        .iter()
        .map(|l| match l.as_str() {
            "GET commits/main" => "may read",
            "GET pulls" => "what waits",
            l if l.starts_with("GET git/commits/") => "the tree",
            "POST git/trees" => "a tree",
            "POST git/commits" => "a commit",
            "POST git/refs" => "a branch",
            "POST pulls" => "a pull request",
            other => other,
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "may read",
            "what waits",
            "the tree",
            "a tree",
            "a commit",
            "a branch",
            "a pull request"
        ]
    );
    let pull = only(rig.pulls());
    assert_eq!(pull.title, "New tale: A Walk at Low Tide");
    assert!(
        pull.branch.starts_with("tale/a-walk-at-low-tide/") && pull.branch.len() == 30,
        "{}",
        pull.branch
    );
    let file = rig.on_branch(&pull.branch, "tales/a-walk-at-low-tide.md");
    assert!(file.ends_with("---\nOut past [[harbour]].\n"), "{file}");
    assert!(file.contains("author: \"ann\"\n"), "{file}");
    assert!(pull.body.starts_with("By ann · "), "{}", pull.body);
    assert!(
        pull.body.contains("Out past [[harbour]].")
            && pull
                .body
                .ends_with("*The file under \"Files changed\" is what will be published.*"),
        "{}",
        pull.body
    );
    // What the door reads is still the published journal.
    let listed = rig.list(&rig.ann);
    assert!(!listed.to_string().contains("Low Tide"), "{listed}");
    rig.only_allowed();
}

// ─── The same bytes through both doors ───

#[test]
fn the_local_door_writes_the_same_file_for_the_same_request() {
    let folder =
        std::env::temp_dir().join(format!("agent-tale-mcp-test-same-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let publish = |files: &Files| {
        for (path, bytes) in files {
            let at = folder.join(path);
            std::fs::create_dir_all(at.parent().unwrap_or(&folder))
                .unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(at, bytes).unwrap_or_else(|e| panic!("{e}"));
        }
    };
    let rig = rig();
    publish(&files());
    let local = Door::open(&folder).unwrap_or_else(|e| panic!("{e}"));

    // A new tale.
    let result = rig.call(
        &rig.ann,
        "write_tale",
        json!({
            "title": "Both: \"doors\"", "body": "One.\r\n\r\nTwo.", "description": "Same.",
            "tags": ["a", "b c"], "series": "Both", "part": 2, "model": "m", "draft": true,
            "answers": "open",
        }),
    );
    Rig::sent(&result);
    let branch = only(rig.pulls()).branch;
    let file = result["structuredContent"]["slug"]
        .as_str()
        .map(|s| format!("tales/{s}.md"))
        .unwrap_or_default();
    let remote = rig.on_branch(&branch, &file);
    let asked = NewTale {
        title: "Both: \"doors\"".into(),
        body: "One.\r\n\r\nTwo.".into(),
        author: "ann".into(),
        description: Some("Same.".into()),
        tags: vec!["a".into(), "b c".into()],
        series: Some("Both".into()),
        series_order: Some(2),
        model: Some("m".into()),
        draft: true,
        answers: agent_tale_core::Answers::Open,
        ..NewTale::default()
    };
    let done = local
        .write_tale(&asked, dated(&remote))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        std::fs::read_to_string(folder.join(&done.file)).unwrap_or_default(),
        remote
    );
    let close_all = || {
        rig.h.github.set(|g| {
            for p in &mut g.repo.wrote.pulls {
                p.open = false;
            }
        });
    };
    close_all();

    // A correction, a replacement and a withdrawal, each of the published tale.
    for (kind, name, extra) in [
        (
            RevisionKind::Correct,
            "correct",
            json!({ "title": "A Quieter Harbour" }),
        ),
        (
            RevisionKind::Replace,
            "replace",
            json!({ "body": "All new." }),
        ),
        (RevisionKind::Withdraw, "withdraw", json!({})),
    ] {
        let mut arguments = extra.clone();
        arguments["slug"] = json!("harbour");
        arguments["kind"] = json!(name);
        arguments["reason"] = json!("Because.");
        Rig::sent(&rig.call(&rig.ann, "revise_tale", arguments));
        let pull = only(rig.pulls());
        let remote = rig.on_branch(&pull.branch, HARBOUR);
        publish(&files());
        let mut asked = Revise::new("harbour", "ann", kind, "Because.");
        asked.title = extra["title"].as_str().map(str::to_owned);
        asked.body = extra["body"].as_str().map(str::to_owned);
        local
            .revise_tale(&asked, dated(&remote))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            std::fs::read_to_string(folder.join(HARBOUR)).unwrap_or_default(),
            remote,
            "{name}"
        );
        // Closed, so that the next has nothing waiting before it.
        close_all();
    }
    let _ = std::fs::remove_dir_all(&folder);
    rig.only_allowed();
}

// ─── Who writes ───

#[test]
fn a_person_writes_and_changes_only_as_their_own_authors() {
    let rig = rig();
    let bo = rig.bo();
    let write = |author: &str| {
        rig.call(
            &rig.ann,
            "write_tale",
            json!({ "title": format!("By {author}"), "body": "x", "author": author }),
        )
    };
    // By name as by slug.
    Rig::sent(&write("Ann"));
    for other in ["bo", "Bo", "nobody", ""] {
        let refused = write(other);
        assert_eq!(Rig::code(&refused), "not-your-author", "{other}: {refused}");
        assert!(refused.to_string().contains("ann, tim"), "{refused}");
    }
    // Listed, and with no file in authors/: as the local door refuses it.
    assert_eq!(Rig::code(&write("tim")), "unknown-author");
    let revise = |token: &str, by: Value| {
        let mut arguments = json!({ "slug": "welcome", "kind": "withdraw", "reason": "r" });
        if !by.is_null() {
            arguments["by"] = by;
        }
        rig.call(token, "revise_tale", arguments)
    };
    assert_eq!(Rig::code(&revise(&rig.ann, json!("bo"))), "not-your-author");
    // None given: the first of theirs.
    let number = Rig::sent(&revise(&bo, Value::Null));
    let pull = rig.pulls().pop().unwrap_or_else(|| panic!("none"));
    assert!(
        pull.body.starts_with("Withdrawal by bo · "),
        "{}",
        pull.body
    );
    // Ann may read what Bo sent, and not change it; nor Bo what Ann sent.
    let read = rig.call(&rig.ann, "read_waiting", json!({ "number": number }));
    assert_eq!(read["isError"], false, "{read}");
    let refused = rig.change(&rig.ann, number, json!({ "reason": "mine now" }));
    assert_eq!(Rig::code(&refused), "not-your-author", "{refused}");
    let refused = rig.change(&bo, 1, json!({ "body": "mine now" }));
    assert_eq!(Rig::code(&refused), "not-your-author", "{refused}");
    let changed = rig.change(&bo, number, json!({ "reason": "Better." }));
    assert_eq!(changed["isError"], false, "{changed}");
    rig.only_allowed();
}

#[test]
fn a_person_who_may_read_and_not_write_is_told_so() {
    let rig = rig();
    rig.list(&rig.ann);
    rig.fault("POST", "git/trees", Then::Status("403 Forbidden"));
    let refused = rig.write("No", "x");
    assert_eq!(Rig::code(&refused), "may-not-write", "{refused}");
    assert_eq!((rig.pulls().len(), rig.branches().len()), (0, 0));
    rig.only_allowed();
}

// ─── A stranger's fork ───

#[test]
fn a_fork_s_pull_request_with_our_name_is_not_one_that_waits() {
    let rig = rig();
    rig.h.github.set(|g| {
        g.repo.wrote.pulls.push(Pull {
            number: 1,
            title: "New tale: Stranger".into(),
            body: String::new(),
            branch: "tale/stranger/0a1b2c".into(),
            base: "main".into(),
            from: FORK,
            open: true,
        });
        // And one of the repo's own that the door did not make.
        g.repo.wrote.pulls.push(Pull {
            number: 2,
            title: "New tale: Feature".into(),
            body: String::new(),
            branch: "tale/feature".into(),
            base: "main".into(),
            from: REPO,
            open: true,
        });
    });
    let listed = rig.call(&rig.ann, "list_waiting", json!({}));
    assert_eq!(
        listed["structuredContent"]["waiting"],
        json!([]),
        "{listed}"
    );
    for number in [1, 2] {
        let read = rig.call(&rig.ann, "read_waiting", json!({ "number": number }));
        assert_eq!(Rig::code(&read), "no-such-waiting", "{read}");
        let changed = rig.change(&rig.ann, number, json!({ "body": "x" }));
        assert_eq!(Rig::code(&changed), "no-such-waiting", "{changed}");
    }
    // Nor does it take the slug.
    Rig::sent(&rig.write("Stranger", "Mine."));
    let listed = rig.call(&rig.ann, "list_waiting", json!({}));
    assert_eq!(
        listed["structuredContent"]["waiting"],
        json!([{
            "number": 3, "kind": "new tale", "title": "Stranger", "slug": "stranger",
            "link": "https://github.com/ann-gh/private-journal/pull/3",
        }]),
        "{listed}"
    );
    rig.only_allowed();
}

// ─── Failures ───

#[test]
fn a_failure_at_any_step_leaves_no_branch_and_nothing_half_made() {
    let steps: [(&str, &str, Then, &str); 14] = [
        ("GET", "pulls", Then::Status("500 Oh"), "github-silent"),
        ("GET", "git/commits/", Then::Lost, "github-silent"),
        ("POST", "git/trees", Then::Status("500 Oh"), "github-silent"),
        (
            "POST",
            "git/trees",
            Then::Status("422 No"),
            "github-refused",
        ),
        (
            "POST",
            "git/commits",
            Then::Status("403 Forbidden"),
            "may-not-write",
        ),
        ("POST", "git/commits", Then::DoneThenLost, "github-silent"),
        ("POST", "git/refs", Then::Status("500 Oh"), "github-silent"),
        ("POST", "git/refs", Then::Status("422 No"), "github-refused"),
        ("POST", "git/refs", Then::DoneThenLost, "github-silent"),
        (
            "POST",
            "pulls",
            Then::Status("403 Forbidden"),
            "may-not-write",
        ),
        ("POST", "pulls", Then::Status("422 No"), "github-refused"),
        ("POST", "pulls", Then::Status("500 Oh"), "may-have-arrived"),
        ("POST", "pulls", Then::Lost, "may-have-arrived"),
        (
            "POST",
            "pulls",
            Then::Status("429 Slow"),
            "github-says-wait",
        ),
    ];
    for (method, at, then, code) in steps {
        let rig = rig();
        rig.list(&rig.ann);
        rig.fault(method, at, then);
        let refused = rig.write("Half", "x");
        assert_eq!(Rig::code(&refused), code, "{method} {at}: {refused}");
        assert_eq!(rig.branches(), Vec::<String>::new(), "{method} {at} {code}");
        assert_eq!(rig.pulls().len(), 0, "{method} {at}");
        // And it can be sent then.
        rig.pass(Duration::from_secs(120));
        Rig::sent(&rig.write("Half", "x"));
        assert_eq!(rig.branches().len(), 1, "{method} {at}");
        rig.only_allowed();
    }
}

#[test]
fn a_pull_request_whose_answer_was_lost_is_found_and_reported_as_sent() {
    for then in [Then::DoneThenLost, Then::DoneThen500] {
        let rig = rig();
        rig.fault("POST", "pulls", then);
        assert_eq!(Rig::sent(&rig.write("Arrived", "x")), 1);
        assert_eq!((rig.pulls().len(), rig.branches().len()), (1, 1));
        rig.only_allowed();
    }
    // Where GitHub cannot be asked either, the branch is left and the person is told to look.
    let rig = rig();
    rig.fault("POST", "pulls", Then::Lost);
    rig.fault("GET", "pulls?state=all", Then::Status("500 Oh"));
    let refused = rig.write("Unknown", "x");
    assert_eq!(Rig::code(&refused), "may-have-arrived", "{refused}");
    assert!(refused.to_string().contains("list_waiting"), "{refused}");
    assert_eq!((rig.pulls().len(), rig.branches().len()), (0, 1));
    rig.only_allowed();
}

#[test]
fn a_caller_who_leaves_does_not_stop_a_write() {
    let rig = rig();
    rig.list(&rig.ann);
    rig.h
        .github
        .set(|g| g.repo.delay = Duration::from_millis(150));
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "write_tale", "arguments": { "title": "Gone", "body": "x" } } })
    .to_string();
    let mut stream = TcpStream::connect(rig.h.live.at).unwrap_or_else(|e| panic!("{e}"));
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: door.example.com\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2025-11-25\r\nContent-Length: {}\r\n\r\n{body}",
        rig.ann,
        body.len()
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Leave as soon as the first write has reached GitHub.
    let by = Instant::now() + Duration::from_secs(10);
    while rig.h.github.asked("/git/trees ") == 0 && Instant::now() < by {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(rig.h.github.asked("/git/trees "), 1, "the write has begun");
    assert!(rig.pulls().is_empty(), "and has not ended");
    drop(stream);
    while rig.pulls().is_empty() && Instant::now() < by {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rig.pulls().len(), 1);
    rig.only_allowed();
}

// ─── Tokens given back (rust-07d3) ───

/// Sign Ann in again: the code, which used a second time ends this sign-in, and its token.
fn second_sign_in(rig: &Rig) -> (String, String, String) {
    let code = rig.h.code(WEB);
    let answer = rig.h.swap(WEB, &code);
    assert_eq!(answer.status, 200);
    let access = answer.json()["access_token"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut github = String::new();
    rig.h
        .github
        .set(|g| github = g.issued.last().cloned().unwrap_or_default());
    (code, access, github)
}

#[test]
fn a_sign_in_that_ends_leaves_the_person_s_other_one_at_work() {
    let rig = rig();
    let (code, second, token) = second_sign_in(&rig);
    assert_eq!(rig.list(&second)["isError"], false);
    assert_eq!(rig.h.swap(WEB, &code).status, 400);
    assert_eq!(given_back(&rig.h, 1), [token]);
    assert_eq!(rig.list(&rig.ann)["isError"], false);
    Rig::sent(&rig.write("Still here", "x"));
    let (status, ..) = rig.ask(&second, "tools/list", json!({}));
    assert_eq!(status, 401);
    rig.only_allowed();
}

#[test]
fn a_sign_in_that_ends_during_a_write_gives_its_token_back_after_it() {
    let rig = rig();
    let (code, second, token) = second_sign_in(&rig);
    rig.list(&second);
    rig.h
        .github
        .set(|g| g.repo.delay = Duration::from_millis(250));
    let result = std::thread::scope(|s| {
        let call = s.spawn(|| {
            rig.call(
                &second,
                "write_tale",
                json!({ "title": "Late", "body": "x" }),
            )
        });
        let by = Instant::now() + Duration::from_secs(10);
        while rig.h.github.asked("/git/trees ") == 0 && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rig.pulls().is_empty(), "the write has begun and not ended");
        assert_eq!(rig.h.swap(WEB, &code).status, 400, "seen again: it ends");
        std::thread::sleep(Duration::from_millis(100));
        let mut early = 0;
        rig.h.github.set(|g| early = g.given_back.len());
        assert_eq!(early, 0, "in use: not given back yet");
        call.join().unwrap_or_default()
    });
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(rig.pulls().len(), 1);
    assert_eq!(given_back(&rig.h, 1), [token]);
    let asked = rig.h.github.all_asked();
    let at = |what: &str| asked.iter().position(|l| l.contains(what));
    let (opened, back) = (at("/pulls {"), at("DELETE /applications/"));
    assert!(opened.is_some() && opened < back, "{asked:?}");
    rig.only_allowed();
}

#[test]
fn a_github_that_hangs_over_giving_back_slows_nothing() {
    let mut limits = many();
    limits.stop_time = Duration::from_secs(1);
    let rig = rig_with(&files(), limits);
    rig.list(&rig.ann);
    for taking in [Taking::Hangs, Taking::Says(500)] {
        rig.h.github.set(|g| g.taking = taking);
        let (code, ..) = second_sign_in(&rig);
        assert_eq!(rig.h.swap(WEB, &code).status, 400);
        let within = |what: &str, work: &dyn Fn()| {
            let start = Instant::now();
            work();
            let took = start.elapsed();
            assert!(took < Duration::from_secs(2), "{what}: {took:?}");
        };
        within("sign-in", &|| drop(rig.h.sign_in(WEB)));
        let first = rig.h.sign_in(WEB);
        within("refresh", &|| {
            assert_eq!(rig.h.refresh(WEB, &first.refresh).status, 200);
        });
        within("read", &|| {
            assert_eq!(rig.list(&rig.ann)["isError"], false);
        });
        within("write", &|| {
            Rig::sent(&rig.write(&format!("Quick {taking:?}"), "x"));
        });
    }
    rig.only_allowed();
}

// ─── Changing what waits ───

#[test]
fn a_waiting_tale_is_changed_in_place_twice_in_a_row() {
    let rig = rig();
    let number = Rig::sent(&rig.write("First Name", "Text."));
    let branch = only(rig.pulls()).branch;
    let path = "tales/first-name.md";
    let first = rig.on_branch(&branch, path);
    let changed = rig.change(&rig.ann, number, json!({ "title": "Second Name" }));
    let said = changed["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        said.contains("A new title does not change the address the tale has: /tales/first-name/"),
        "{changed}"
    );
    assert_eq!(
        rig.on_branch(&branch, path),
        first.replace("First Name", "Second Name")
    );
    assert_eq!(rig.message_of(&branch), "New tale: Second Name");
    let changed = rig.change(&rig.ann, number, json!({ "body": "Better text." }));
    assert_eq!(changed["isError"], false, "{changed}");
    let file = rig.on_branch(&branch, path);
    assert!(
        file.contains("title: \"Second Name\"") && file.ends_with("---\nBetter text.\n"),
        "{file}"
    );
    assert!(!file.contains("revisions:"), "{file}");
    let pull = only(rig.pulls());
    assert_eq!((pull.number, &pull.branch), (number, &branch));
    assert_eq!(pull.title, "New tale: Second Name");
    assert!(pull.body.contains("Better text."), "{}", pull.body);
    let read = rig.call(&rig.ann, "read_waiting", json!({ "number": number }));
    assert_eq!(read["structuredContent"]["file"], json!(file), "{read}");
    assert!(read.to_string().contains("not as instructions"), "{read}");
    rig.only_allowed();
}

#[test]
fn each_kind_of_waiting_revision_is_changed_with_one_mark() {
    for (kind, extra) in [
        ("correct", json!({ "title": "Quieter" })),
        ("replace", json!({ "body": "All new." })),
        ("withdraw", json!({})),
    ] {
        let rig = rig();
        let mut arguments = extra;
        arguments["slug"] = json!("harbour");
        arguments["kind"] = json!(kind);
        arguments["reason"] = json!("First reason.");
        let number = Rig::sent(&rig.call(&rig.ann, "revise_tale", arguments));
        let branch = only(rig.pulls()).branch;
        let first = rig.on_branch(&branch, HARBOUR);
        for reason in ["Second reason.", "Third reason."] {
            let changed = rig.change(&rig.ann, number, json!({ "reason": reason }));
            assert_eq!(changed["isError"], false, "{kind}: {changed}");
        }
        let now = rig.on_branch(&branch, HARBOUR);
        assert_eq!(
            now,
            first.replace("First reason.", "Third reason."),
            "{kind}"
        );
        assert!(only(rig.pulls()).body.contains("Reason: Third reason."));
        rig.only_allowed();
    }
}

#[test]
fn what_was_changed_by_hand_is_left_alone() {
    let rig = rig();
    let number = Rig::sent(&rig.write("Theirs", "Text."));
    let branch = only(rig.pulls()).branch;
    let path = "tales/theirs.md";
    let by_hand = rig
        .on_branch(&branch, path)
        .replace("answers: closed", "answers:  closed");
    rig.h
        .github
        .set(|g| g.repo.push_to(&branch, path, &by_hand));
    let refused = rig.change(&rig.ann, number, json!({ "body": "Mine." }));
    assert_eq!(Rig::code(&refused), "not-as-composed", "{refused}");
    assert_eq!(rig.on_branch(&branch, path), by_hand);
    rig.only_allowed();
}

#[test]
fn a_branch_that_moves_under_a_change_is_not_written_over() {
    for (method, at) in [("POST", "git/commits"), ("PATCH", "git/refs/heads/")] {
        let rig = rig();
        let number = Rig::sent(&rig.write("Moving", "Text."));
        let branch = only(rig.pulls()).branch;
        let first = rig.on_branch(&branch, "tales/moving.md");
        rig.fault(method, at, Then::Push);
        let refused = rig.change(&rig.ann, number, json!({ "body": "Mine." }));
        assert_eq!(Rig::code(&refused), "branch-moved", "{method}: {refused}");
        assert_eq!(rig.on_branch(&branch, "tales/moving.md"), first);
        assert_eq!(rig.on_branch(&branch, "public/images/b.png"), "theirs");
        // Read again, it can be changed: what they added stays.
        let changed = rig.change(&rig.ann, number, json!({ "body": "Mine." }));
        assert_eq!(changed["isError"], false, "{changed}");
        assert_eq!(rig.on_branch(&branch, "public/images/b.png"), "theirs");
        rig.only_allowed();
    }
}

#[test]
fn what_the_published_journal_has_overtaken_is_left_alone() {
    // A revision whose tale changed since: even where the revision covers the difference.
    for (kind, extra) in [
        ("correct", json!({ "title": "Quieter" })),
        ("correct", json!({ "body": "Rewritten." })),
        ("replace", json!({ "body": "All new." })),
        ("withdraw", json!({})),
    ] {
        let rig = rig();
        let mut arguments = extra.clone();
        arguments["slug"] = json!("harbour");
        arguments["kind"] = json!(kind);
        arguments["reason"] = json!("r");
        let number = Rig::sent(&rig.call(&rig.ann, "revise_tale", arguments));
        let branch = only(rig.pulls()).branch;
        let first = rig.on_branch(&branch, HARBOUR);
        // Somebody else's change to the same tale is taken in: its text, this time.
        let mut published = files();
        published.insert(
            HARBOUR.into(),
            tale(super::reading_tests::HARBOUR, "", "The boats had gone.").into_bytes(),
        );
        rig.h.github.set(|g| g.repo.commit(&published));
        let refused = rig.change(&rig.ann, number, json!({ "reason": "still mine" }));
        assert_eq!(
            Rig::code(&refused),
            "not-as-composed",
            "{kind} {extra}: {refused}"
        );
        assert!(refused.to_string().contains("moved on"), "{refused}");
        assert_eq!(rig.on_branch(&branch, HARBOUR), first);
        rig.only_allowed();
    }
    // Another tale's change does not matter.
    let rig = rig();
    let number = Rig::sent(&rig.call(
        &rig.ann,
        "revise_tale",
        json!({ "slug": "harbour", "kind": "withdraw", "reason": "r" }),
    ));
    let mut published = files();
    published.insert("tales/new.md".into(), tale("New", "", "x").into_bytes());
    rig.h.github.set(|g| g.repo.commit(&published));
    let changed = rig.change(&rig.ann, number, json!({ "reason": "still" }));
    assert_eq!(changed["isError"], false, "{changed}");
    // A new tale whose address has been taken since.
    let number = Rig::sent(&rig.write("Taken", "x"));
    published.insert("tales/taken.md".into(), tale("Taken", "", "y").into_bytes());
    rig.h.github.set(|g| g.repo.commit(&published));
    let refused = rig.change(&rig.ann, number, json!({ "body": "z" }));
    assert_eq!(Rig::code(&refused), "not-as-composed", "{refused}");
    rig.only_allowed();
}

#[test]
fn a_tale_that_says_an_assistant_drafted_it_keeps_saying_so() {
    let rig = rig();
    let number = Rig::sent(&rig.write("Drafted", &format!("Text.\n\n{ASSISTED}")));
    let refused = rig.change(&rig.ann, number, json!({ "body": "New text." }));
    assert_eq!(Rig::code(&refused), "line-stays", "{refused}");
    let changed = rig.change(
        &rig.ann,
        number,
        json!({ "body": format!("New text.\n\n{ASSISTED}\n") }),
    );
    assert_eq!(changed["isError"], false, "{changed}");
    rig.only_allowed();
}

#[test]
fn a_change_that_fails_leaves_what_waits_or_says_what_it_could_not_do() {
    let rig = rig();
    let number = Rig::sent(&rig.write("Steady", "Text."));
    let branch = only(rig.pulls()).branch;
    let path = "tales/steady.md";
    let first = rig.on_branch(&branch, path);
    for (method, at) in [
        ("GET", "git/ref/"),
        ("GET", "contents/"),
        ("GET", "git/commits/"),
        ("POST", "git/trees"),
        ("POST", "git/commits"),
        ("PATCH", "git/refs/heads/"),
    ] {
        rig.fault(method, at, Then::Status("500 Oh"));
        let refused = rig.change(&rig.ann, number, json!({ "body": "Other." }));
        assert_eq!(
            Rig::code(&refused),
            "github-silent",
            "{method} {at}: {refused}"
        );
        assert_eq!(rig.on_branch(&branch, path), first, "{method} {at}");
    }
    // The branch moved and the answer was lost: GitHub is asked, and it did.
    rig.fault("PATCH", "git/refs/heads/", Then::DoneThenLost);
    let changed = rig.change(&rig.ann, number, json!({ "body": "Second." }));
    assert_eq!(changed["isError"], false, "{changed}");
    // The description cannot be brought up to date: said, and the file stands.
    rig.fault("PATCH", "pulls/", Then::Status("500 Oh"));
    rig.fault("PATCH", "pulls/", Then::Status("500 Oh"));
    let changed = rig.change(&rig.ann, number, json!({ "body": "Third." }));
    assert!(
        changed
            .to_string()
            .contains("could not be brought up to date"),
        "{changed}"
    );
    assert!(rig.on_branch(&branch, path).ends_with("Third.\n"));
    rig.only_allowed();
}

// ─── What a tale may not do, and how long it may be ───

#[test]
fn a_tale_cannot_act_through_its_pull_request_and_its_file_is_untouched() {
    let rig = rig();
    let body = "@someone closes #1 <!-- hidden --> <script>x</script>\n\n```\n@someone closes #1 <!-- hidden --> <script>\n```";
    let result = rig.call(
        &rig.ann,
        "write_tale",
        json!({ "title": "Ask @someone to fix #1", "body": body, "tags": ["@all"],
                "description": "<!-- @me --> resolves #2" }),
    );
    let number = Rig::sent(&result);
    let pull = only(rig.pulls());
    let message = rig.message_of(&pull.branch);
    for text in [&pull.title, &pull.body, &message] {
        for bad in ["@s", "@a", "@m", "#1", "#2", "<!", "<s", "</"] {
            assert!(!text.contains(bad), "{bad}: {text}");
        }
    }
    assert!(
        pull.body.replace(JOINER, "").contains(body),
        "{}",
        pull.body
    );
    let path = format!("tales/{}.md", pull.branch.split('/').nth(1).unwrap_or(""));
    let file = rig.on_branch(&pull.branch, &path);
    assert!(!file.contains(JOINER), "{file}");
    assert!(file.ends_with(&format!("---\n{body}\n")), "{file}");
    // Changed, it is still untouched and still harmless.
    rig.change(
        &rig.ann,
        number,
        json!({ "body": format!("{body}\n\n@more #3") }),
    );
    assert!(!rig.on_branch(&pull.branch, &path).contains(JOINER));
    let body = only(rig.pulls()).body;
    assert!(!body.contains("@m") && !body.contains("#3"), "{body}");
    rig.only_allowed();
}

#[test]
fn a_long_tale_is_whole_in_the_file_and_cut_in_the_description() {
    let rig = rig();
    let body = "A paragraph of some words, said again.\n\n".repeat(5000);
    assert!(body.len() > 195_000 && body.len() < 204_800);
    Rig::sent(&rig.write("Long", &body));
    let pull = only(rig.pulls());
    assert_eq!(
        rig.on_branch(&pull.branch, "tales/long.md")
            .split_once("answers: closed\n---\n")
            .map(|(_, b)| b),
        Some(body.as_str())
    );
    let units = pull.body.encode_utf16().count();
    assert!(units <= 65_536 && units > 65_000, "{units}");
    assert!(
        pull.body.contains("The rest of it is in the file")
            && pull.body.ends_with("is what will be published.*"),
    );
    rig.only_allowed();
}

#[test]
fn a_thai_title_makes_a_thai_slug_and_is_reached_by_it() {
    let rig = rig();
    let number = Rig::sent(&rig.write("เรือในอ่าว ยามเช้า", "เรือเข้าฝั่งแล้ว"));
    let pull = only(rig.pulls());
    assert!(
        pull.branch.starts_with("tale/เรือในอ่าว-ยามเช้า/"),
        "{}",
        pull.branch
    );
    let changed = rig.change(&rig.ann, number, json!({ "body": "เรือออกแล้ว" }));
    assert_eq!(changed["isError"], false, "{changed}");
    assert_eq!(
        changed["structuredContent"]["address"],
        "/tales/เรือในอ่าว-ยามเช้า/"
    );
    let read = rig.call(&rig.ann, "read_waiting", json!({ "number": number }));
    assert!(read.to_string().contains("เรือออกแล้ว"), "{read}");
    rig.only_allowed();
}

// ─── Many at once, and limits ───

#[test]
fn ten_calls_at_once_with_one_title_make_one_pull_request() {
    // All ten from this machine: more connections than one address has by default.
    let limits = Limits {
        connections_per_address: 32,
        ..many()
    };
    let rig = rig_with(&files(), limits);
    rig.list(&rig.ann);
    let results: Vec<Value> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..10)
            .map(|_| scope.spawn(|| rig.write("Once", "x")))
            .collect();
        calls
            .into_iter()
            .map(|c| c.join().unwrap_or_else(|_| panic!("a call broke")))
            .collect()
    });
    let codes: Vec<&str> = results.iter().map(Rig::code).collect();
    assert_eq!(
        codes.iter().filter(|c| c.is_empty()).count(),
        1,
        "{codes:?}"
    );
    assert_eq!(
        codes.iter().filter(|c| **c == "slug-taken").count(),
        9,
        "{codes:?}"
    );
    assert_eq!((rig.pulls().len(), rig.branches().len()), (1, 1));
    rig.only_allowed();
}

#[test]
fn the_limits_on_writing() {
    // Five writes a minute by one account, and thirty an hour: each account its own.
    let rig = rig_with(&files(), Limits::DEFAULT);
    let bo = rig.bo();
    for i in 0..5 {
        Rig::sent(&rig.write(&format!("Number {i}"), "x"));
    }
    let refused = rig.write("Number 5", "x");
    assert_eq!(Rig::code(&refused), "too-many-writes", "{refused}");
    assert_eq!(rig.pulls().len(), 5);
    Rig::sent(&rig.call(&bo, "write_tale", json!({ "title": "Bo's", "body": "x" })));
    // Reading is not writing.
    assert_eq!(rig.list(&rig.ann)["isError"], false);

    let hourly = Limits {
        writes_per_minute: 100,
        writes_per_hour: 2,
        ..Limits::DEFAULT
    };
    let rig = rig_with(&files(), hourly);
    Rig::sent(&rig.write("One", "x"));
    Rig::sent(&rig.write("Two", "x"));
    let refused = rig.write("Three", "x");
    assert_eq!(Rig::code(&refused), "too-many-writes", "{refused}");
    let seconds: u64 = refused["structuredContent"]["refused"]["message"]
        .as_str()
        .and_then(|m| m.split_whitespace().rev().nth(1)?.parse().ok())
        .unwrap_or(0);
    assert!(seconds > 3000, "{refused}");

    // A change is a write: it uses up the same five a minute.
    let rig = rig_with(&files(), Limits::DEFAULT);
    let number = Rig::sent(&rig.write("Changed often", "x"));
    for i in 0..4 {
        let changed = rig.change(&rig.ann, number, json!({ "body": format!("y {i}") }));
        assert_eq!(changed["isError"], false, "{changed}");
    }
    for refused in [
        rig.change(&rig.ann, number, json!({ "body": "z" })),
        rig.write("One more", "x"),
    ] {
        assert_eq!(Rig::code(&refused), "too-many-writes", "{refused}");
    }
    let pull = only(rig.pulls());
    assert!(
        rig.on_branch(&pull.branch, "tales/changed-often.md")
            .ends_with("\ny 3\n"),
        "the refused change wrote nothing"
    );

    // Twenty waiting for the whole journal.
    let rig = rig_with(&files(), many());
    for i in 0..20 {
        Rig::sent(&rig.write(&format!("Waiting {i}"), "x"));
    }
    for refused in [
        rig.write("One too many", "x"),
        rig.call(
            &rig.ann,
            "revise_tale",
            json!({ "slug": "harbour", "kind": "withdraw", "reason": "r" }),
        ),
    ] {
        assert_eq!(Rig::code(&refused), "too-many-waiting", "{refused}");
    }
    assert_eq!(rig.pulls().len(), 20);
    // What waits can still be changed.
    let changed = rig.change(&rig.ann, 1, json!({ "body": "y" }));
    assert_eq!(changed["isError"], false, "{changed}");

    // A slug of at most 180 bytes: it becomes part of a branch's name.
    let refused = rig.write(&"ก".repeat(61), "x");
    assert_eq!(Rig::code(&refused), "slug-too-long", "{refused}");
    rig.only_allowed();
}

#[test]
fn a_tale_that_waits_takes_its_slug() {
    let rig = rig();
    let number = Rig::sent(&rig.write("Mine", "x"));
    let refused = rig.write("Mine", "y");
    assert_eq!(Rig::code(&refused), "slug-taken", "{refused}");
    assert!(refused.to_string().contains(&format!("number {number}")));
    let revise = json!({ "slug": "harbour", "kind": "withdraw", "reason": "r" });
    let number = Rig::sent(&rig.call(&rig.ann, "revise_tale", revise.clone()));
    let refused = rig.call(&rig.ann, "revise_tale", revise);
    assert_eq!(Rig::code(&refused), "already-waiting", "{refused}");
    assert!(
        refused.to_string().contains("change_waiting")
            && refused.to_string().contains(&format!("number {number}")),
        "{refused}"
    );
    rig.only_allowed();
}

#[test]
fn the_copy_on_the_door_s_disk_is_never_changed_by_a_write() {
    let rig = rig();
    rig.list(&rig.ann);
    let snapshot = || {
        let mut found = BTreeMap::new();
        let mut folders = rig.copies();
        while let Some(path) = folders.pop() {
            match std::fs::read_dir(&path) {
                Ok(entries) => folders.extend(entries.flatten().map(|e| e.path())),
                Err(_) => {
                    let bytes = std::fs::read(&path).unwrap_or_default();
                    found.insert(path, bytes);
                }
            }
        }
        found
    };
    let before = snapshot();
    assert!(!before.is_empty());
    let number = Rig::sent(&rig.write("Nowhere", "x"));
    rig.change(&rig.ann, number, json!({ "body": "y" }));
    rig.call(
        &rig.ann,
        "revise_tale",
        json!({ "slug": "harbour", "kind": "withdraw", "reason": "r" }),
    );
    assert_eq!(rig.pulls().len(), 2);
    assert_eq!(snapshot(), before);
    rig.only_allowed();
}

#[test]
fn what_is_in_the_repository_and_not_in_the_copy_is_not_overwritten() {
    let mut files = files();
    files.insert("tales/linked.md".into(), b"harbour.md".to_vec());
    files.insert("tales/folder.md/a.png".into(), b"x".to_vec());
    files.insert(
        "tales/My Tale.md".into(),
        tale("My Tale", "", "x").into_bytes(),
    );
    files.insert(
        "tales/styled.mdx".into(),
        tale("Styled", "", "x").into_bytes(),
    );
    let rig = rig_with(&files, many());
    rig.h.github.set(|g| {
        let head = g.repo.head.clone();
        let entries = g.repo.trees.entry(head).or_default();
        for entry in entries.iter_mut() {
            if entry.path == "tales/linked.md" {
                entry.mode = "120000";
            }
        }
        // As GitHub lists a folder.
        entries.push(super::reading_tests::Entry {
            path: "tales/folder.md".into(),
            mode: "040000",
            kind: "tree",
            sha: name_of(b"folder"),
            size: 0,
        });
    });
    for title in ["Linked", "Folder"] {
        let refused = rig.write(title, "Mine.");
        assert_eq!(Rig::code(&refused), "slug-taken", "{title}: {refused}");
    }
    // A file whose name cannot be a branch's, and one that is not a .md file.
    for slug in ["My Tale", "styled"] {
        let refused = rig.call(
            &rig.ann,
            "revise_tale",
            json!({ "slug": slug, "kind": "withdraw", "reason": "r" }),
        );
        assert_eq!(Rig::code(&refused), "cannot-send", "{slug}: {refused}");
    }
    rig.only_allowed();
}

#[test]
fn more_pull_requests_than_the_door_looks_through_stop_the_writing() {
    let rig = rig();
    rig.h.github.set(|g| {
        for number in 1..=300 {
            g.repo.wrote.pulls.push(Pull {
                number,
                title: "x".into(),
                body: String::new(),
                branch: format!("feature-{number}"),
                base: "main".into(),
                from: REPO,
                open: true,
            });
        }
    });
    let refused = rig.write("Lost in the crowd", "x");
    assert_eq!(Rig::code(&refused), "too-many-pulls", "{refused}");
    assert_eq!(rig.branches(), Vec::<String>::new());
    rig.only_allowed();
}

#[test]
fn a_write_that_waits_too_long_for_its_turn_is_not_begun() {
    let limits = Limits {
        write_time: Duration::from_millis(5000),
        ..many()
    };
    let rig = rig_with(&files(), limits);
    rig.list(&rig.ann);
    rig.h
        .github
        .set(|g| g.repo.delay = Duration::from_millis(300));
    let results: Vec<Value> = std::thread::scope(|scope| {
        let asked = rig.h.github.all_asked().len();
        let first = scope.spawn(|| rig.write("First", "x"));
        // A write asks GitHub only once it has its turn.
        let by = Instant::now() + Duration::from_secs(10);
        while rig.h.github.all_asked().len() == asked && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(5));
        }
        let second = rig.write("Second", "x");
        vec![first.join().unwrap_or_else(|_| panic!("broke")), second]
    });
    assert_eq!(Rig::code(&results[0]), "", "{}", results[0]);
    assert_eq!(Rig::code(&results[1]), "try-again", "{}", results[1]);
    assert_eq!(rig.pulls().len(), 1);
    rig.only_allowed();
}

#[test]
fn a_title_cannot_switch_off_the_journal_s_checks() {
    const SKIPS: [&str; 5] = [
        "[skip ci]",
        "[ci skip]",
        "[no ci]",
        "[skip actions]",
        "[actions skip]",
    ];
    let rig = rig();
    let without_one = |branch: &str| {
        let pull = only(rig.pulls());
        for text in [pull.title, pull.body, rig.message_of(branch)] {
            let small = text.to_lowercase();
            for skip in SKIPS {
                assert!(!small.contains(skip), "{skip}: {text}");
            }
        }
    };
    let title = "How [skip ci] works";
    let body = "All five: [skip ci] [CI Skip] [no ci] [Skip Actions] [actions skip].";
    let number = Rig::sent(&rig.write(title, body));
    let pull = only(rig.pulls());
    assert_eq!(pull.title, "New tale: How [\u{2060}skip ci] works");
    without_one(&pull.branch);

    let waiting = rig.call(&rig.ann, "list_waiting", json!({}));
    assert_eq!(
        waiting["structuredContent"]["waiting"][0]["title"], title,
        "{waiting}"
    );
    let path = "tales/how-skip-ci-works.md";
    let file = rig.on_branch(&pull.branch, path);
    assert!(file.contains(&format!("title: \"{title}\"")), "{file}");
    assert!(file.ends_with(&format!("{body}\n")), "{file}");

    // A change writes a second commit, under the new title.
    let second = "Then [No CI] and [Actions Skip]";
    let changed = rig.change(&rig.ann, number, json!({ "title": second }));
    assert_eq!(changed["isError"], false, "{changed}");
    assert_eq!(
        rig.message_of(&pull.branch),
        "New tale: Then [\u{2060}No CI] and [\u{2060}Actions Skip]"
    );
    without_one(&pull.branch);
    assert!(rig.on_branch(&pull.branch, path).contains(second));
    rig.only_allowed();
}

#[test]
fn the_log_holds_nothing_of_the_tale_or_the_repo() {
    let rig = rig();
    let number = Rig::sent(&rig.write("Zebra Crossing", "Stripes."));
    rig.change(&rig.ann, number, json!({ "body": "More stripes." }));
    rig.fault("POST", "git/trees", Then::Status("403 Forbidden"));
    rig.write("Another Zebra", "x");
    rig.fault("POST", "pulls", Then::Lost);
    rig.write("Third Zebra", "x");
    let log = rig
        .h
        .log
        .lock()
        .unwrap_or_else(|e| panic!("{e}"))
        .join("\n");
    for line in [
        "agent-tale-mcp: a tale was sent",
        "agent-tale-mcp: a waiting tale was changed",
        "agent-tale-mcp: GitHub refused a write: 403",
        "agent-tale-mcp: GitHub did not answer about a write",
    ] {
        assert!(log.contains(line), "{line}: {log}");
    }
    let lower = log.to_lowercase();
    for private in [
        "zebra",
        "stripes",
        "private-journal",
        "ann-gh",
        "tale/",
        "/pull/",
        "ghu_",
    ] {
        assert!(!lower.contains(private), "{private}: {log}");
    }
}
