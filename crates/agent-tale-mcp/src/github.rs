//! The only calls out the remote door makes: to GitHub, at fixed addresses, following no redirect,
//! reading at most 64 KiB of an answer, and never printing what was sent or what came back. The
//! secret, the codes and the tokens travel in a request's body or its `Authorization` header,
//! never in an address.
//!
//! `ureq` blocks, and the door has one thread, so the running door calls these on tokio's blocking
//! threads, a few at once ([`GitHub::turn`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::seal::Secret;

/// The most of one answer that is read. An account's is under 2 KiB.
const MOST_ANSWER: u64 = 64 * 1024;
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

pub struct GitHub {
    /// The page a person's browser is sent to.
    pub authorize: String,
    token: String,
    user: String,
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
    fn the_real_addresses_are_github_s_over_https() {
        let github = GitHub::real(4, Duration::from_secs(8));
        for address in [&github.authorize, &github.token, &github.user] {
            assert!(
                address.starts_with("https://github.com/")
                    || address.starts_with("https://api.github.com/"),
                "{address}"
            );
        }
        assert_eq!(github.origin(), "https://github.com");
    }
}
