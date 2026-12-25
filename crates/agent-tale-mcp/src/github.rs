//! The only calls out the remote door makes: to GitHub, at fixed addresses, following no redirect,
//! reading no more of an answer than each call allows, and never printing what was sent or what
//! came back. The secret, the codes and the tokens travel in a request's body or its
//! `Authorization` header, never in an address.
//!
//! **The door cannot publish** (rust-07d2, D58). Each thing it does to a repo has a function of its
//! own, and there is none that sends a method to a path. Those that write take a [`TaleBranch`]
//! (a branch the door itself names), a [`TalePath`] (one tale's markdown file) or a [`Waiting`]
//! (an open pull request from such a branch in the same repo): nothing here can name the
//! journal's branch as a thing to write to, merge a pull request, force a branch or delete
//! anything else. Beside those, one call is made as the app and not as the person:
//! [`GitHub::give_back`] stops one access token the door has let go of.
//!
//! `ureq` blocks, and the door has one thread, so the running door calls these on tokio's blocking
//! threads, a few at once ([`GitHub::turn`]).

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::remote::giveback::{Access, Queue};
use crate::seal::Secret;

/// The most of one answer that is read, a repo's tree and files apart. An account's is under 2 KiB.
const MOST_ANSWER: u64 = 64 * 1024;
/// The most of a tree. GitHub says its own is at most 7 MB.
const MOST_TREE: u64 = 8 * 1024 * 1024;
/// The most of one page of open pull requests: 100 of them, each with up to 65,536 characters of
/// description.
const MOST_PULLS: u64 = 16 * 1024 * 1024;
/// The most of an answer that holds one commit, one ref or one pull request.
const MOST_ONE: u64 = 1024 * 1024;
/// How many pull requests a page holds.
pub const PULLS_A_PAGE: usize = 100;
/// The longest a tale's slug may be, in bytes, to be part of a branch's name.
pub const MOST_SLUG: usize = 180;
/// The longest a token from GitHub is taken to last, whatever it says.
const LONGEST: u64 = 366 * 24 * 60 * 60;
/// The errors GitHub's documents name. Only these are written down, so that nothing GitHub (or
/// something in its place) sends is ever printed.
const ERRORS: [&str; 7] = [
    "bad_verification_code",
    "bad_refresh_token",
    "incorrect_client_credentials",
    "redirect_uri_mismatch",
    "unverified_user_email",
    "unsupported_grant_type",
    "application_suspended",
];

/// Every request's rules: no redirect is followed, so an answer only comes from where it was
/// asked.
pub fn config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
}

/// An agent for the real GitHub: HTTPS only, with graviola and Mozilla's roots (D52).
pub fn secure_agent(at_most: Duration) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(Arc::new(rustls_graviola::default_provider()))
        .build();
    config()
        .https_only(true)
        .timeout_global(Some(at_most))
        .tls_config(tls)
        .build()
        .into()
}

/// The status and, at most [`MOST_ANSWER`], the answer.
pub fn read(mut response: ureq::http::Response<ureq::Body>) -> Result<(u16, Vec<u8>), ureq::Error> {
    let status = response.status().as_u16();
    let answer = response
        .body_mut()
        .with_config()
        .limit(MOST_ANSWER)
        .read_to_vec()?;
    Ok((status, answer))
}

/// GitHub's tokens for one person.
#[derive(Debug)]
pub struct Tokens {
    pub access: Access,
    /// How long the access token lasts.
    pub lasts: Duration,
    pub refresh: Secret,
}

/// What GitHub's token address said.
#[derive(Debug)]
pub enum Answer {
    Tokens(Tokens),
    /// No, with one of the errors GitHub names, or `an error`.
    Refused(&'static str),
    /// A token that does not run out: D50 promises one that does. It is held only to be given
    /// back.
    NoExpiry(#[expect(dead_code, reason = "never read: dropping it is what gives it back")] Access),
    /// No answer that can be read: GitHub is down, slow, or saying something else.
    Silent,
}

/// What GitHub said instead of an answer to a question about a repo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// 401: the person took the app away, or the token ran out.
    SignedOut,
    /// 403 or 404: this account may not read the repo, or the app is not installed on it.
    NotAllowed(u16),
    /// 403 or 429 for a rate limit, and how long GitHub asks to be left alone.
    Wait(u16, Duration),
    /// 301, 302 or 307: the repo goes by another name now.
    Moved(u16),
    /// 409 or 422: to a read, there is no such branch or the repo is empty; to a write, GitHub
    /// would not take it.
    Rejected(u16),
    /// No answer that can be used: none in time, a 5xx, or one too long to read.
    Silent(Option<u16>),
}

impl Said {
    /// The status, for the log, which holds nothing else of what GitHub said.
    pub fn status(self) -> Option<u16> {
        match self {
            Self::SignedOut => Some(401),
            Self::NotAllowed(s) | Self::Wait(s, _) | Self::Moved(s) | Self::Rejected(s) => Some(s),
            Self::Silent(s) => s,
        }
    }
}

/// GitHub's rule for `owner/name`: the owner is a login, and the name is at most 100 letters,
/// digits, `-`, `_` and `.`, and not `.` or `..`.
pub fn is_repo_name(text: &str) -> bool {
    let Some((owner, name)) = text.split_once('/') else {
        return false;
    };
    crate::accounts::is_login(owner)
        && !name.is_empty()
        && name.len() <= 100
        && name != "."
        && name != ".."
        && !name.to_ascii_lowercase().ends_with(".git")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Git's rule for a branch's name (`git check-ref-format`), and at most 255 bytes.
pub fn is_branch_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 255
        && text != "@"
        && !text.starts_with('-')
        && !text.ends_with('.')
        && !text.contains("..")
        && !text.contains("@{")
        && !text
            .chars()
            .any(|c| c.is_control() || " ~^:?*[\\".contains(c))
        && text
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

/// The name of a commit, a tree or a blob: 40 hexadecimal digits, or 64.
pub fn is_object_name(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A branch's name as a part of an address: every byte that is not plainly safe there is
/// written as `%XX`.
fn in_a_path(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

/// A branch the door makes: `tale/<slug>/<6 hex digits>`. Only such a name is ever made, moved or
/// deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaleBranch {
    name: String,
}

impl TaleBranch {
    /// `None` when the slug cannot be part of a branch's name, or is over [`MOST_SLUG`] bytes.
    pub fn new(slug: &str, mark: [u8; 3]) -> Option<Self> {
        let [a, b, c] = mark;
        Self::read(&format!("tale/{slug}/{a:02x}{b:02x}{c:02x}"))
    }

    /// The branch of this name, if it is one the door could have made.
    pub fn read(name: &str) -> Option<Self> {
        let (slug, mark) = name.strip_prefix("tale/")?.split_once('/')?;
        let fine = !slug.is_empty()
            && slug.len() <= MOST_SLUG
            && mark.len() == 6
            && mark.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && is_branch_name(name);
        fine.then(|| Self {
            name: name.to_owned(),
        })
    }

    pub fn slug(&self) -> &str {
        let after = &self.name["tale/".len()..];
        &after[..after.len() - "/000000".len()]
    }
}

/// One tale's file: a `.md` file under the journal's tales folder, by plain names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalePath {
    path: String,
}

impl TalePath {
    pub fn new(tales: &str, path: &str) -> Option<Self> {
        let under = path
            .strip_prefix(tales.trim_end_matches('/'))?
            .strip_prefix('/')?;
        let plain = |part: &str| !part.is_empty() && !part.starts_with('.');
        let fine = under.ends_with(".md")
            && !path.contains('\\')
            && !path.chars().any(char::is_control)
            && path.split('/').all(plain);
        fine.then(|| Self {
            path: path.to_owned(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.path
    }
}

/// A tale that waits: an open pull request into the journal's branch, from a [`TaleBranch`] of the
/// same repo. Made only from GitHub's own list, so a stranger's fork with such a branch is never
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub number: u64,
    pub title: String,
    /// Its page on GitHub.
    pub link: String,
    branch: TaleBranch,
}

impl Waiting {
    pub fn branch(&self) -> &TaleBranch {
        &self.branch
    }
}

/// One page of the open pull requests, as much of each as the door reads.
#[derive(Deserialize)]
struct Pull {
    number: u64,
    title: String,
    html_url: String,
    head: End,
    base: End,
}

#[derive(Deserialize)]
struct End {
    #[serde(rename = "ref")]
    name: String,
    /// Gone, when the repo it was in has been deleted.
    repo: Option<Repo>,
}

#[derive(Deserialize)]
struct Repo {
    id: u64,
}

/// The waiting tales on a page of pull requests into `branch`.
fn waiting_among(pulls: Vec<Pull>, branch: &str) -> Vec<Waiting> {
    pulls
        .into_iter()
        .filter_map(|p| {
            let same_repo = p.head.repo.as_ref()?.id == p.base.repo.as_ref()?.id;
            if !same_repo || p.base.name != branch {
                return None;
            }
            Some(Waiting {
                number: p.number,
                title: p.title,
                link: link(p.html_url),
                branch: TaleBranch::read(&p.head.name)?,
            })
        })
        .collect()
}

/// An address on GitHub, to give a person; nothing else is passed on.
fn link(url: String) -> String {
    let fine = url.starts_with("https://github.com/")
        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    if fine { url } else { String::new() }
}

/// A sha in an answer, at `pointer`.
fn sha_in(answer: &[u8], pointer: &str) -> Option<String> {
    serde_json::from_slice::<Value>(answer)
        .ok()?
        .pointer(pointer)?
        .as_str()
        .filter(|sha| is_object_name(sha))
        .map(str::to_owned)
}

pub struct GitHub {
    /// The page a person's browser is sent to.
    pub authorize: String,
    token: String,
    user: String,
    /// Where repos are asked about: `https://api.github.com`.
    api: String,
    agent: ureq::Agent,
    turns: Arc<Semaphore>,
    /// Where an access token goes when the door lets go of it; the running door always names it.
    back: Option<Queue>,
}

impl GitHub {
    /// GitHub. Its addresses are written here: no setting changes them.
    pub fn real(at_once: usize, at_most: Duration) -> Self {
        Self {
            authorize: "https://github.com/login/oauth/authorize".to_owned(),
            token: "https://github.com/login/oauth/access_token".to_owned(),
            user: "https://api.github.com/user".to_owned(),
            api: "https://api.github.com".to_owned(),
            agent: secure_agent(at_most),
            turns: Arc::new(Semaphore::new(at_once)),
            back: None,
        }
    }

    /// A stand-in on this machine, for the tests: nothing in the program makes one.
    #[cfg(test)]
    pub fn stand_in(base: &str, at_once: usize) -> Self {
        Self {
            authorize: format!("{base}/login/oauth/authorize"),
            token: format!("{base}/login/oauth/access_token"),
            user: format!("{base}/user"),
            api: base.to_owned(),
            agent: config().proxy(None).build().into(),
            turns: Arc::new(Semaphore::new(at_once)),
            back: None,
        }
    }

    /// The same GitHub, whose access tokens go to `back` when the door lets go of them.
    pub fn giving_back_to(mut self, back: Queue) -> Self {
        self.back = Some(back);
        self
    }

    /// The scheme, host and port of the page a person is sent to.
    pub fn origin(&self) -> &str {
        let after_scheme = self.authorize.find("://").map_or(0, |i| i + 3);
        let end = self.authorize[after_scheme..]
            .find('/')
            .map_or(self.authorize.len(), |i| after_scheme + i);
        &self.authorize[..end]
    }

    /// Wait for one of the few turns to call out; `None` when none comes free in time. The turn is
    /// given back when the permit is dropped, so it goes with the thread that does the calling.
    pub async fn turn(&self, wait: Duration) -> Option<OwnedSemaphorePermit> {
        tokio::time::timeout(wait, Arc::clone(&self.turns).acquire_owned())
            .await
            .ok()?
            .ok()
    }

    /// Swap GitHub's code for its tokens.
    pub fn exchange(
        &self,
        (client_id, client_secret): (&str, &Secret),
        code: &str,
        redirect_uri: &str,
        verifier: &str,
        by: Instant,
    ) -> Answer {
        self.tokens(
            &[
                ("client_id", client_id),
                ("client_secret", client_secret.expose()),
                ("code", code),
                ("redirect_uri", redirect_uri),
                ("code_verifier", verifier),
            ],
            by,
        )
    }

    /// Swap a refresh token, which GitHub takes once, for new tokens.
    pub fn refresh(
        &self,
        (client_id, client_secret): (&str, &Secret),
        refresh: &Secret,
        by: Instant,
    ) -> Answer {
        self.tokens(
            &[
                ("client_id", client_id),
                ("client_secret", client_secret.expose()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh.expose()),
            ],
            by,
        )
    }

    fn tokens(&self, form: &[(&str, &str)], by: Instant) -> Answer {
        let Some(left) = left(by) else {
            return Answer::Silent;
        };
        let asked = Instant::now();
        let sent = self
            .agent
            .post(&self.token)
            .config()
            .timeout_global(Some(left))
            .build()
            .header("Accept", "application/json")
            .send_form(form.iter().copied());
        let Some((status, answer)) = sent.ok().and_then(|response| read(response).ok()) else {
            return Answer::Silent;
        };
        let Ok(answer) = serde_json::from_slice::<serde_json::Value>(&answer) else {
            return Answer::Silent;
        };
        // GitHub can answer 200 with an error in it.
        if let Some(error) = answer.get("error") {
            let named = ERRORS.iter().find(|&&e| error.as_str() == Some(e));
            return Answer::Refused(named.copied().unwrap_or("an error"));
        }
        let text = |name: &str| {
            answer
                .get(name)?
                .as_str()
                .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic()))
                .map(|t| Secret::new(t.to_owned()))
        };
        let (200, Some(access)) = (status, text("access_token")) else {
            return Answer::Silent;
        };
        let lasts = answer.get("expires_in").and_then(serde_json::Value::as_u64);
        let lasts = lasts
            .filter(|&s| s > 0)
            .map(|s| Duration::from_secs(s.min(LONGEST)));
        // Held from here on: whatever becomes of this answer, the token goes back.
        let access = Access::new(access, lasts.map(|l| asked + l), self.back.clone());
        match (lasts, text("refresh_token")) {
            (Some(lasts), Some(refresh)) => Answer::Tokens(Tokens {
                access,
                lasts,
                refresh,
            }),
            _ => Answer::NoExpiry(access),
        }
    }

    /// Tell GitHub to stop one access token, as the app itself. Only that token: never `…/grant`,
    /// which would end the person's permission for the app, and with it every sign-in they have.
    /// `Err` holds the status, or nothing when no answer came.
    pub fn give_back(
        &self,
        (client_id, client_secret): (&str, &Secret),
        access: &Secret,
        by: Instant,
    ) -> Result<(), Option<u16>> {
        let url = format!("{}/applications/{client_id}/token", self.api);
        let app = STANDARD.encode(format!("{client_id}:{}", client_secret.expose()));
        let response = self
            .agent
            .delete(&url)
            .config()
            .timeout_global(Some(left(by).ok_or(None)?))
            .build()
            .force_send_body()
            .header("Accept", "application/vnd.github+json")
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Basic {app}"))
            .send(json!({ "access_token": access.expose() }).to_string())
            .map_err(|_| None)?;
        match response.status().as_u16() {
            // Taken back, or gone already.
            204 | 404 | 422 => Ok(()),
            status => Err(Some(status)),
        }
    }

    /// The number of the account a token is for. Nothing else decides who a person is.
    pub fn account(&self, access: &Secret, by: Instant) -> Option<u64> {
        let response = self
            .agent
            .get(&self.user)
            .config()
            .timeout_global(Some(left(by)?))
            .build()
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", format!("Bearer {}", access.expose()))
            .call()
            .ok()?;
        let (200, answer) = read(response).ok()? else {
            return None;
        };
        serde_json::from_slice::<serde_json::Value>(&answer)
            .ok()?
            .get("id")?
            .as_u64()
            .filter(|&id| id > 0)
    }

    // ─── Reading a repo, with a signed-in person's own token ───

    /// The commit at the head of `branch`: GitHub's answer to whether this person may read the
    /// repo today. `branch` has passed [`is_branch_name`], and `repo` [`is_repo_name`].
    pub fn head(
        &self,
        access: &Secret,
        repo: &str,
        branch: &str,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!("{}/repos/{repo}/commits/{}", self.api, in_a_path(branch));
        let answer = self.ask(access, &url, "application/vnd.github.sha", MOST_ANSWER, by)?;
        std::str::from_utf8(&answer)
            .ok()
            .map(str::trim)
            .filter(|sha| is_object_name(sha))
            .map(str::to_owned)
            .ok_or(Said::Silent(Some(200)))
    }

    /// Everything in the commit's tree, as GitHub answers it.
    pub fn tree(
        &self,
        access: &Secret,
        repo: &str,
        commit: &str,
        by: Instant,
    ) -> Result<Vec<u8>, Said> {
        let url = format!("{}/repos/{repo}/git/trees/{commit}?recursive=1", self.api);
        self.ask(access, &url, "application/vnd.github+json", MOST_TREE, by)
    }

    /// One file's bytes, at most `most` of them.
    pub fn blob(
        &self,
        access: &Secret,
        repo: &str,
        sha: &str,
        most: u64,
        by: Instant,
    ) -> Result<Vec<u8>, Said> {
        let url = format!("{}/repos/{repo}/git/blobs/{sha}", self.api);
        self.ask(access, &url, "application/vnd.github.raw+json", most, by)
    }

    // ─── What waits ───

    /// One page (from 1) of the open pull requests into `base`: those of them that are waiting
    /// tales, and whether GitHub may have another page.
    pub fn waiting(
        &self,
        access: &Secret,
        repo: &str,
        base: &str,
        page: u32,
        by: Instant,
    ) -> Result<(Vec<Waiting>, bool), Said> {
        let url = format!(
            "{}/repos/{repo}/pulls?state=open&base={}&per_page={PULLS_A_PAGE}&page={page}",
            self.api,
            in_a_path(base)
        );
        let answer = self.ask(access, &url, "application/vnd.github+json", MOST_PULLS, by)?;
        let pulls: Vec<Pull> =
            serde_json::from_slice(&answer).map_err(|_| Said::Silent(Some(200)))?;
        let more = pulls.len() >= PULLS_A_PAGE;
        Ok((waiting_among(pulls, base), more))
    }

    /// The pull request that was opened from `branch`, open or not, if GitHub has one.
    pub fn pull_from(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        by: Instant,
    ) -> Result<Option<(u64, String)>, Said> {
        let owner = repo.split('/').next().unwrap_or_default();
        let url = format!(
            "{}/repos/{repo}/pulls?state=all&head={owner}:{}&per_page=1",
            self.api,
            in_a_path(&branch.name)
        );
        let answer = self.ask(access, &url, "application/vnd.github+json", MOST_ONE, by)?;
        let pulls: Vec<Pull> =
            serde_json::from_slice(&answer).map_err(|_| Said::Silent(Some(200)))?;
        Ok(pulls
            .into_iter()
            .find(|p| p.head.name == branch.name)
            .map(|p| (p.number, link(p.html_url))))
    }

    /// The commit a waiting tale's branch holds now.
    pub fn branch_head(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!(
            "{}/repos/{repo}/git/ref/heads/{}",
            self.api,
            in_a_path(&branch.name)
        );
        let answer = self.ask(access, &url, "application/vnd.github+json", MOST_ONE, by)?;
        sha_in(&answer, "/object/sha").ok_or(Said::Silent(Some(200)))
    }

    /// The commit a waiting tale's branch started from: the parent of its first commit.
    pub fn started_from(
        &self,
        access: &Secret,
        repo: &str,
        waiting: &Waiting,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!(
            "{}/repos/{repo}/pulls/{}/commits?per_page=1",
            self.api, waiting.number
        );
        let answer = self.ask(access, &url, "application/vnd.github+json", MOST_ONE, by)?;
        sha_in(&answer, "/0/parents/0/sha").ok_or(Said::Silent(Some(200)))
    }

    /// The bytes of the file at `path` in the commit `at`, or `None` when it has no such file.
    pub fn file_at(
        &self,
        access: &Secret,
        repo: &str,
        path: &TalePath,
        at: &str,
        by: Instant,
    ) -> Result<Option<Vec<u8>>, Said> {
        let url = format!(
            "{}/repos/{repo}/contents/{}?ref={at}",
            self.api,
            in_a_path(path.as_str())
        );
        match self.ask(
            access,
            &url,
            "application/vnd.github.raw+json",
            MOST_ONE,
            by,
        ) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(Said::NotAllowed(404)) => Ok(None),
            Err(no) => Err(no),
        }
    }

    /// The tree of a commit.
    pub fn tree_of(
        &self,
        access: &Secret,
        repo: &str,
        commit: &str,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!("{}/repos/{repo}/git/commits/{commit}", self.api);
        let answer = self.ask(access, &url, "application/vnd.github+json", MOST_ONE, by)?;
        sha_in(&answer, "/tree/sha").ok_or(Said::Silent(Some(200)))
    }

    // ─── Writing: these, and no other ───

    /// A tree like `base_tree` with `content` at `path`.
    pub fn create_tree(
        &self,
        access: &Secret,
        repo: &str,
        base_tree: &str,
        path: &TalePath,
        content: &str,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!("{}/repos/{repo}/git/trees", self.api);
        let body = json!({
            "base_tree": base_tree,
            "tree": [{
                "path": path.as_str(), "mode": "100644", "type": "blob", "content": content,
            }],
        });
        let request = self.agent.post(&url);
        let answer = self.send(access, request, &body, 201, by)?;
        sha_in(&answer, "/sha").ok_or(Said::Silent(Some(201)))
    }

    /// A commit of `tree` on `parent`, on no branch. No author and no committer are named, so
    /// GitHub names the person whose token it is.
    pub fn create_commit(
        &self,
        access: &Secret,
        repo: &str,
        message: &str,
        tree: &str,
        parent: &str,
        by: Instant,
    ) -> Result<String, Said> {
        let url = format!("{}/repos/{repo}/git/commits", self.api);
        let body = json!({ "message": message, "tree": tree, "parents": [parent] });
        let request = self.agent.post(&url);
        let answer = self.send(access, request, &body, 201, by)?;
        sha_in(&answer, "/sha").ok_or(Said::Silent(Some(201)))
    }

    /// A new branch at `commit`. GitHub refuses a name that is taken.
    pub fn create_branch(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        commit: &str,
        by: Instant,
    ) -> Result<(), Said> {
        let url = format!("{}/repos/{repo}/git/refs", self.api);
        let body = json!({ "ref": format!("refs/heads/{}", branch.name), "sha": commit });
        let request = self.agent.post(&url);
        self.send(access, request, &body, 201, by).map(|_| ())
    }

    /// Move a waiting tale's branch forward to `commit`. Never forced: GitHub refuses unless the
    /// branch's head is behind `commit`.
    pub fn move_branch(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        commit: &str,
        by: Instant,
    ) -> Result<(), Said> {
        let url = format!(
            "{}/repos/{repo}/git/refs/heads/{}",
            self.api,
            in_a_path(&branch.name)
        );
        let body = json!({ "sha": commit, "force": false });
        let request = self.agent.patch(&url);
        self.send(access, request, &body, 200, by).map(|_| ())
    }

    /// Delete a branch the door has just made, when no pull request came of it.
    pub fn delete_branch(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        by: Instant,
    ) -> Result<(), Said> {
        let url = format!(
            "{}/repos/{repo}/git/refs/heads/{}",
            self.api,
            in_a_path(&branch.name)
        );
        let response = self
            .agent
            .delete(&url)
            .config()
            .timeout_global(Some(left(by).ok_or(Said::Silent(None))?))
            .build()
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", format!("Bearer {}", access.expose()))
            .call()
            .map_err(|_| Said::Silent(None))?;
        answered(response, 204, MOST_ANSWER).map(|_| ())
    }

    /// Ask for `branch` to be taken into `base`: its number and its page.
    pub fn open_pull(
        &self,
        access: &Secret,
        repo: &str,
        branch: &TaleBranch,
        base: &str,
        (title, description): (&str, &str),
        by: Instant,
    ) -> Result<(u64, String), Said> {
        let url = format!("{}/repos/{repo}/pulls", self.api);
        let body = json!({
            "title": title, "head": branch.name, "base": base, "body": description,
        });
        let request = self.agent.post(&url);
        let answer = self.send(access, request, &body, 201, by)?;
        let pull: Value = serde_json::from_slice(&answer).map_err(|_| Said::Silent(Some(201)))?;
        let number = pull["number"].as_u64().ok_or(Said::Silent(Some(201)))?;
        let page = pull["html_url"].as_str().unwrap_or_default().to_owned();
        Ok((number, link(page)))
    }

    /// Bring a waiting tale's title and description up to date. Nothing else of the pull request
    /// is sent.
    pub fn describe_pull(
        &self,
        access: &Secret,
        repo: &str,
        waiting: &Waiting,
        (title, description): (&str, &str),
        by: Instant,
    ) -> Result<(), Said> {
        let url = format!("{}/repos/{repo}/pulls/{}", self.api, waiting.number);
        let body = json!({ "title": title, "body": description });
        let request = self.agent.patch(&url);
        self.send(access, request, &body, 200, by).map(|_| ())
    }

    /// One request with a JSON body, made by one of the functions above: the answer when GitHub
    /// says `ok`.
    fn send(
        &self,
        access: &Secret,
        request: ureq::RequestBuilder<ureq::typestate::WithBody>,
        body: &Value,
        ok: u16,
        by: Instant,
    ) -> Result<Vec<u8>, Said> {
        let response = request
            .config()
            .timeout_global(Some(left(by).ok_or(Said::Silent(None))?))
            .build()
            .header("Accept", "application/vnd.github+json")
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", access.expose()))
            .send(body.to_string())
            .map_err(|_| Said::Silent(None))?;
        answered(response, ok, MOST_ONE)
    }

    /// One `GET` with the person's token: the answer to a 200, or what else GitHub said.
    fn ask(
        &self,
        access: &Secret,
        url: &str,
        accept: &str,
        most: u64,
        by: Instant,
    ) -> Result<Vec<u8>, Said> {
        let response = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(left(by).ok_or(Said::Silent(None))?))
            .build()
            .header("Accept", accept)
            .header("Authorization", format!("Bearer {}", access.expose()))
            .call()
            .map_err(|_| Said::Silent(None))?;
        answered(response, 200, most)
    }
}

/// An answer to a question about a repo: at most `most` bytes of it when GitHub says `ok`, and
/// else what GitHub said.
fn answered(
    mut response: ureq::http::Response<ureq::Body>,
    ok: u16,
    most: u64,
) -> Result<Vec<u8>, Said> {
    let status = response.status().as_u16();
    let header = |name: &str| {
        let value = response.headers().get(name)?.to_str().ok()?;
        value.trim().parse::<u64>().ok()
    };
    let retry_after = header("retry-after");
    let remaining = header("x-ratelimit-remaining");
    let reset = header("x-ratelimit-reset");
    let most = if status == ok { most } else { MOST_ANSWER };
    // Read one byte past the limit: an answer that long is refused, not cut short.
    let mut answer = Vec::new();
    let read = response
        .body_mut()
        .with_config()
        .limit(most.saturating_add(1))
        .reader()
        .take(most.saturating_add(1))
        .read_to_end(&mut answer);
    if status == ok {
        return match read {
            Ok(_) if answer.len() as u64 <= most => Ok(answer),
            // A 204 has no body to read.
            _ if ok == 204 => Ok(Vec::new()),
            _ => Err(Said::Silent(Some(status))),
        };
    }
    let said_rate_limit = || {
        String::from_utf8_lossy(&answer)
            .to_ascii_lowercase()
            .contains("rate limit")
    };
    Err(match status {
        401 => Said::SignedOut,
        429 => Said::Wait(status, how_long(retry_after, remaining, reset)),
        403 if retry_after.is_some() || remaining == Some(0) || said_rate_limit() => {
            Said::Wait(status, how_long(retry_after, remaining, reset))
        }
        403 | 404 => Said::NotAllowed(status),
        301 | 302 | 307 => Said::Moved(status),
        409 | 422 => Said::Rejected(status),
        _ => Said::Silent(Some(status)),
    })
}

/// How long GitHub asks to be left alone, by its own documents: `retry-after`; else, with nothing
/// remaining, until the reset; else a minute. Never more than an hour.
fn how_long(retry_after: Option<u64>, remaining: Option<u64>, reset: Option<u64>) -> Duration {
    let until_reset = || {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        reset.filter(|_| remaining == Some(0))?.checked_sub(now)
    };
    let seconds = retry_after.or_else(until_reset).unwrap_or(60);
    Duration::from_secs(seconds.clamp(1, 60 * 60))
}

/// The time left until `by`, if any.
fn left(by: Instant) -> Option<Duration> {
    let left = by.saturating_duration_since(Instant::now());
    (!left.is_zero()).then_some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repo_and_a_branch_go_by_github_s_rules() {
        for good in ["ann-gh/tales", "A-b/a.b_c-d", "a/.github", "a/x..y"] {
            assert!(is_repo_name(good), "{good}");
        }
        for bad in [
            "",
            "tales",
            "/tales",
            "ann/",
            "ann/.",
            "ann/..",
            "ann/a/b",
            "ann/a b",
            "ann/a?b",
            "-ann/a",
            "ann_gh/a",
            "ann/a.git",
            "ann/a%2e",
            "ann/é",
        ] {
            assert!(!is_repo_name(bad), "{bad}");
        }
        for good in ["main", "feat/x", "release-1.0", "a#b", "ñ", "v1%"] {
            assert!(is_branch_name(good), "{good}");
        }
        for bad in [
            "", "@", "-x", "x.", "a..b", "a@{b", "a b", "a~b", "a^b", "a:b", "a?b", "a*b", "a[b",
            "a\\b", "a\nb", "/a", "a/", "a//b", ".a", "a/.b", "a.lock", "a.lock/b",
        ] {
            assert!(!is_branch_name(bad), "{bad:?}");
        }
        assert_eq!(in_a_path("feat/a#b%c ñ"), "feat/a%23b%25c%20%C3%B1");
    }

    #[test]
    fn only_a_tale_s_branch_and_a_tale_s_file_can_be_named_to_a_write() {
        let made = TaleBranch::new("เรือ-9_a", [0x00, 0xab, 0xff]);
        assert_eq!(
            made.as_ref().map(|b| (b.name.as_str(), b.slug())),
            Some(("tale/เรือ-9_a/00abff", "เรือ-9_a"))
        );
        for bad in [
            "main",
            "tale",
            "tale/x",
            "tale//0a1b2c",
            "tale/x/0a1b2",
            "tale/x/0a1b2c3",
            "tale/x/0A1B2C",
            "tale/x/y/0a1b2c",
            "tale/x y/0a1b2c",
            "tale/../0a1b2c",
            "tale/x.lock/0a1b2c",
            "tales/x/0a1b2c",
            "refs/heads/tale/x/0a1b2c",
        ] {
            assert_eq!(TaleBranch::read(bad), None, "{bad}");
        }
        assert!(TaleBranch::new(&"a".repeat(MOST_SLUG), [0; 3]).is_some());
        assert!(TaleBranch::new(&"a".repeat(MOST_SLUG + 1), [0; 3]).is_none());
        assert!(TaleBranch::new("a/b", [0; 3]).is_none());

        for good in ["tales/x.md", "tales/2026/ก ข.md"] {
            assert!(TalePath::new("tales", good).is_some(), "{good}");
        }
        assert!(TalePath::new("content/posts/", "content/posts/x.md").is_some());
        for bad in [
            "tales",
            "tales/x.mdx",
            "tales/x",
            "tales/.md",
            "tales/.hidden.md",
            "tales/../agent-tale.yaml.md",
            "tales//x.md",
            "talesx/x.md",
            "authors/ann.md",
            ".github/workflows/x.md",
            "tales/a\\b.md",
            "tales/a\nb.md",
        ] {
            assert_eq!(TalePath::new("tales", bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_waiting_tale_is_a_tale_s_branch_of_the_same_repo_and_nothing_else() {
        let pull = |number: u64, head: &str, from: Option<u64>, base: &str| {
            json!({
                "number": number, "title": "t",
                "html_url": "https://github.com/a/b/pull/1",
                "head": { "ref": head, "repo": from.map(|id| json!({ "id": id })) },
                "base": { "ref": base, "repo": { "id": 1 } },
            })
        };
        let ours = "tale/x/0a1b2c";
        let pulls = json!([
            pull(1, ours, Some(1), "main"),
            // A fork's, one whose fork is gone, another base, and a branch of another shape.
            pull(2, ours, Some(2), "main"),
            pull(3, ours, None, "main"),
            pull(4, ours, Some(1), "other"),
            pull(5, "feature", Some(1), "main"),
        ]);
        let pulls: Vec<Pull> = serde_json::from_value(pulls).unwrap_or_else(|e| panic!("{e}"));
        let numbers: Vec<u64> = waiting_among(pulls, "main")
            .iter()
            .map(|w| w.number)
            .collect();
        assert_eq!(numbers, [1]);
        assert_eq!(link("https://elsewhere.example/1".into()), "");
    }

    #[test]
    fn how_long_to_wait_follows_github_s_headers() {
        assert_eq!(how_long(Some(7), None, None), Duration::from_secs(7));
        assert_eq!(how_long(Some(0), None, None), Duration::from_secs(1));
        assert_eq!(
            how_long(Some(999_999), None, None),
            Duration::from_secs(3600)
        );
        assert_eq!(how_long(None, None, None), Duration::from_secs(60));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let wait = how_long(None, Some(0), Some(now + 100)).as_secs();
        assert!((98..=100).contains(&wait), "{wait}");
        // With requests remaining, the reset is not when to come back.
        assert_eq!(
            how_long(None, Some(5), Some(now + 100)),
            Duration::from_secs(60)
        );
        assert_eq!(
            how_long(None, Some(0), Some(now - 100)),
            Duration::from_secs(60)
        );
    }

    #[test]
    fn the_real_addresses_are_github_s_over_https() {
        let github = GitHub::real(4, Duration::from_secs(8));
        for address in [&github.authorize, &github.token, &github.user, &github.api] {
            assert!(
                address.starts_with("https://github.com/")
                    || address.starts_with("https://api.github.com/")
                    || address == "https://api.github.com",
                "{address}"
            );
        }
        assert_eq!(github.origin(), "https://github.com");
    }
}
