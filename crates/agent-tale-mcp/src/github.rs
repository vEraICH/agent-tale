//! The only calls out the remote door makes: to GitHub, at fixed addresses, following no redirect,
//! reading no more of an answer than each call allows, and never printing what was sent or what
//! came back. The secret, the codes and the tokens travel in a request's body or its
//! `Authorization` header, never in an address. Every call about a repo is a `GET`.
//!
//! `ureq` blocks, and the door has one thread, so the running door calls these on tokio's blocking
//! threads, a few at once ([`GitHub::turn`]).

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::seal::Secret;

/// The most of one answer that is read, a repo's tree and files apart. An account's is under 2 KiB.
const MOST_ANSWER: u64 = 64 * 1024;
/// The most of a tree. GitHub says its own is at most 7 MB.
const MOST_TREE: u64 = 8 * 1024 * 1024;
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
    pub access: Secret,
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
    /// A token that does not run out: D50 promises one that does.
    NoExpiry,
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
    /// 409 or 422: there is no such branch, or the repo is empty.
    NoSuchBranch(u16),
    /// No answer that can be used: none in time, a 5xx, or one too long to read.
    Silent(Option<u16>),
}

impl Said {
    /// The status, for the log, which holds nothing else of what GitHub said.
    pub fn status(self) -> Option<u16> {
        match self {
            Self::SignedOut => Some(401),
            Self::NotAllowed(s) | Self::Wait(s, _) | Self::Moved(s) | Self::NoSuchBranch(s) => {
                Some(s)
            }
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

pub struct GitHub {
    /// The page a person's browser is sent to.
    pub authorize: String,
    token: String,
    user: String,
    /// Where repos are asked about: `https://api.github.com`.
    api: String,
    agent: ureq::Agent,
    turns: Arc<Semaphore>,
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
        }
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
        match (lasts.filter(|&s| s > 0), text("refresh_token")) {
            (Some(seconds), Some(refresh)) => Answer::Tokens(Tokens {
                access,
                lasts: Duration::from_secs(seconds.min(LONGEST)),
                refresh,
            }),
            _ => Answer::NoExpiry,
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

    /// One `GET` with the person's token: the answer to a 200, or what else GitHub said.
    fn ask(
        &self,
        access: &Secret,
        url: &str,
        accept: &str,
        most: u64,
        by: Instant,
    ) -> Result<Vec<u8>, Said> {
        let mut response = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(left(by).ok_or(Said::Silent(None))?))
            .build()
            .header("Accept", accept)
            .header("Authorization", format!("Bearer {}", access.expose()))
            .call()
            .map_err(|_| Said::Silent(None))?;
        let status = response.status().as_u16();
        let header = |name: &str| {
            let value = response.headers().get(name)?.to_str().ok()?;
            value.trim().parse::<u64>().ok()
        };
        let retry_after = header("retry-after");
        let remaining = header("x-ratelimit-remaining");
        let reset = header("x-ratelimit-reset");
        let most = if status == 200 { most } else { MOST_ANSWER };
        // Read one byte past the limit: an answer that long is refused, not cut short.
        let mut answer = Vec::new();
        let read = response
            .body_mut()
            .with_config()
            .limit(most.saturating_add(1))
            .reader()
            .take(most.saturating_add(1))
            .read_to_end(&mut answer);
        if status == 200 {
            return match read {
                Ok(_) if answer.len() as u64 <= most => Ok(answer),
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
            409 | 422 => Said::NoSuchBranch(status),
            _ => Said::Silent(Some(status)),
        })
    }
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
