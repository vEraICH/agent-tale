//! Signing in (rust-07c2, D55): the door as an authorization server for Claude's two apps, with
//! GitHub saying who a person is.
//!
//! | Path | Who calls it | What it does |
//! |---|---|---|
//! | `GET /authorize` | the person's browser | checks the app, shows the consent page; keeps nothing |
//! | `POST /authorize` | the consent page | on Allow, sends the browser to GitHub |
//! | `GET /callback` | GitHub, through the browser | asks GitHub who this is; a listed account gets a code |
//! | `POST /token` | the app | swaps the code, or a refresh token, for tokens |
//!
//! The door's tokens and GitHub's are never the same thing: the app never sees GitHub's, and
//! GitHub never sees the door's. No code, token, `state`, cookie, secret, query or login is ever
//! written to the log or to a page.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::pages::{self, Message};
use super::{
    Body, Counted, Door, Log, MCP_PATH, METADATA_PATH, look, not_allowed, text as plain_answer,
    too_many,
};
use crate::apps;
use crate::github::{Answer, Tokens};
use crate::seal::{self, Kind, Secret};
use crate::signin::{GitHubTokens, Grant, Issued, PAGE_TIME, Refresh, SignIns};
use crate::wire;

pub const AUTHORIZE_PATH: &str = "/authorize";
pub const CALLBACK_PATH: &str = "/callback";
pub const TOKEN_PATH: &str = "/token";
/// Nothing is there: a browser asks for it by itself.
const FAVICON_PATH: &str = "/favicon.ico";
pub const SERVER_METADATA_PATH: &str = "/.well-known/oauth-authorization-server";

/// The cookie that ties the consent page's form to the browser it was shown in.
pub const FORM_COOKIE: &str = "__Host-agent-tale-form";
/// The cookies that carry sign-ins to GitHub and back: each has this name and a short hash of its
/// own `state` for GitHub, so that two sign-ins in one browser do not undo each other.
pub const SIGN_IN_COOKIE: &str = "__Host-agent-tale-sign-in";
/// The most sign-ins one browser has on the way at once: one more drops the oldest.
const AT_ONCE: usize = 2;
/// The longest `state` an app may give.
const STATE_BYTES: usize = 1024;

/// What the form carries, sealed: everything `GET /authorize` proved.
#[derive(Serialize, Deserialize)]
struct Form {
    app: usize,
    redirect: String,
    state: Option<String>,
    challenge: String,
    /// The hash of the form cookie's value.
    tie: String,
    /// Seconds since the door started.
    at: u64,
}

/// What the sign-in cookie carries, sealed, to GitHub and back.
#[derive(Serialize, Deserialize)]
struct Going {
    app: usize,
    redirect: String,
    state: Option<String>,
    challenge: String,
    /// The `state` and the PKCE verifier the door gave GitHub.
    github_state: String,
    verifier: String,
    at: u64,
    /// It signs in once.
    id: [u8; 16],
    /// Which came first of one browser's: seconds are too coarse to say.
    number: u64,
}

/// The name of the cookie that goes with this `state` for GitHub.
fn sign_in_cookie(github_state: &str) -> String {
    format!(
        "{SIGN_IN_COOKIE}-{}",
        seal::text(&seal::hash(github_state)[..8])
    )
}

/// Is this a name [`sign_in_cookie`] could have given? Only such a name is ever set.
fn is_sign_in_cookie(name: &str) -> bool {
    name.strip_prefix(SIGN_IN_COOKIE)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|hash| {
            hash.len() == 11
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

/// What a refresh token holds, sealed.
#[derive(Serialize, Deserialize)]
struct Renewal {
    id: u64,
    turn: u64,
}

/// Is this one of the sign-in paths? They have counts of their own.
pub fn serves(path: &str) -> bool {
    [
        AUTHORIZE_PATH,
        CALLBACK_PATH,
        TOKEN_PATH,
        SERVER_METADATA_PATH,
        METADATA_PATH,
    ]
    .contains(&path)
        || path.strip_prefix(METADATA_PATH) == Some(MCP_PATH)
        // The pages' stylesheet and font.
        || path.starts_with(look::PREFIX)
        // A browser asks for it beside the pages: it must not spend `/mcp`'s count.
        || path == FAVICON_PATH
}

/// An answer from `/token`: JSON that is never kept.
fn json(status: StatusCode, body: &serde_json::Value) -> Response<Body> {
    let mut response = Response::new(Full::new(Bytes::from(body.to_string())).boxed());
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    if !status.is_success() {
        headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    response
}

/// An error of RFC 6749 and its status.
fn error(status: StatusCode, name: &str) -> Response<Body> {
    json(status, &serde_json::json!({ "error": name }))
}

fn after(mut response: Response<Body>, seconds: u64) -> Response<Body> {
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    response
}

/// Try again: the door has used up nothing of its own.
fn unavailable() -> Response<Body> {
    after(
        error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable"),
        5,
    )
}

/// Too many requests to `/token`.
pub fn too_many_for_token(seconds: u64) -> Response<Body> {
    after(
        error(StatusCode::TOO_MANY_REQUESTS, "invalid_request"),
        seconds,
    )
}

/// `/token` from outside the allowed ranges.
pub fn refused_outside() -> Response<Body> {
    error(StatusCode::FORBIDDEN, "invalid_request")
}

fn cookie_headers(headers: &HeaderMap) -> impl Iterator<Item = &str> {
    let all = headers.get_all(header::COOKIE).iter();
    all.filter_map(|v| v.to_str().ok())
}

fn cookie<'a>(request: &'a Request<Incoming>, name: &str) -> Option<&'a str> {
    wire::cookie(cookie_headers(request.headers()), name)
}

/// A `__Host-` cookie: only for this host, only over HTTPS, out of reach of scripts.
fn set_cookie(response: &mut Response<Body>, name: &str, value: &str, seconds: u64) {
    let cookie =
        format!("{name}={value}; Max-Age={seconds}; Path=/; Secure; HttpOnly; SameSite=Lax");
    if let Ok(cookie) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
}

/// The text of a form's body: the right type, short, and sent without dawdling.
async fn form(
    request: Request<Incoming>,
    most: usize,
    within: std::time::Duration,
) -> Result<Vec<(String, String)>, StatusCode> {
    let right_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            let essence = v.split_once(';').map_or(v, |(essence, _)| essence);
            essence
                .trim()
                .eq_ignore_ascii_case("application/x-www-form-urlencoded")
        });
    if !right_type {
        return Err(StatusCode::BAD_REQUEST);
    }
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|n| n > most as u64) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let body = tokio::time::timeout(within, Limited::new(request.into_body(), most).collect())
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?
        .to_bytes();
    std::str::from_utf8(&body)
        .ok()
        .and_then(wire::parse)
        .ok_or(StatusCode::BAD_REQUEST)
}

/// What GitHub said of a code: the person's number with their tokens, and when the door asked for
/// them, or why not.
enum Found {
    Person(u64, Tokens, Instant),
    Refused(&'static str),
    NoExpiry,
    Silent,
}

/// What became of a refresh that had to ask GitHub.
enum Renewed {
    Given(Issued),
    /// The sign-in is over.
    Ended,
    /// GitHub did not answer: the door's refresh token still works. GitHub's may not, if GitHub
    /// took it and its answer was lost or late.
    Silent,
}

fn store(sign_ins: &Mutex<SignIns>) -> std::sync::MutexGuard<'_, SignIns> {
    sign_ins.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Door {
    /// One request to a sign-in path, from `ip`.
    pub(super) async fn sign_in_paths(
        &self,
        ip: Counted,
        request: Request<Incoming>,
    ) -> Response<Body> {
        let path = request.uri().path().to_owned();
        let method = request.method().clone();
        if path == TOKEN_PATH {
            return if method == Method::POST {
                self.token(request).await
            } else {
                let mut response = error(StatusCode::METHOD_NOT_ALLOWED, "invalid_request");
                response
                    .headers_mut()
                    .insert(header::ALLOW, HeaderValue::from_static("POST"));
                response
            };
        }
        self.page_paths(ip, &path, method, request).await
    }

    /// The pages and the metadata.
    async fn page_paths(
        &self,
        ip: Counted,
        path: &str,
        method: Method,
        request: Request<Incoming>,
    ) -> Response<Body> {
        // These cost nothing to answer, so a crowd is held back by address only.
        if let Err(seconds) = self.pages.take(ip) {
            let status = StatusCode::TOO_MANY_REQUESTS;
            return after(self.frame.stopped(status, Message::TooMany), seconds);
        }
        if path.starts_with(look::PREFIX) {
            // A big file has a count in all as well. A page does without it (the system's font, a
            // picture missing), so a crowd that spends the count stops nobody.
            if self.frame.is_big(path)
                && method == Method::GET
                && let Err(seconds) = self.big_files.take(())
            {
                return too_many(seconds);
            }
            return match self.frame.file(path) {
                Some(file) if method == Method::GET => file,
                Some(_) => not_allowed("GET"),
                None => plain_answer(StatusCode::NOT_FOUND, ""),
            };
        }
        match (path, method) {
            (FAVICON_PATH, _) => plain_answer(StatusCode::NOT_FOUND, ""),
            (AUTHORIZE_PATH, Method::GET) => self.consent(&request),
            (AUTHORIZE_PATH, Method::POST) => self.decide(request).await,
            (AUTHORIZE_PATH, _) => not_allowed("GET, POST"),
            (CALLBACK_PATH, Method::GET) => self.callback(ip, &request).await,
            (SERVER_METADATA_PATH, Method::GET) => self.server_metadata(),
            (CALLBACK_PATH | SERVER_METADATA_PATH, _) => not_allowed("GET"),
            (_, Method::GET) => self.resource_metadata(),
            _ => not_allowed("GET"),
        }
    }

    fn resource_metadata(&self) -> Response<Body> {
        public_json(&serde_json::json!({
            "resource": self.settings.url,
            "authorization_servers": [self.settings.origin],
            "bearer_methods_supported": ["header"],
        }))
    }

    /// RFC 8414. Claude uses its metadata-document identity when it sees both `none` and
    /// `client_id_metadata_document_supported`. There is no registration: the apps are built in.
    fn server_metadata(&self) -> Response<Body> {
        let origin = &self.settings.origin;
        public_json(&serde_json::json!({
            "issuer": origin,
            "authorization_endpoint": format!("{origin}{AUTHORIZE_PATH}"),
            "token_endpoint": format!("{origin}{TOKEN_PATH}"),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none"],
            "client_id_metadata_document_supported": true,
            "authorization_response_iss_parameter_supported": true,
            "scopes_supported": ["offline_access"],
        }))
    }

    /// Seconds since the door started: what a sealed value's age is told by.
    pub(super) fn seconds(&self) -> u64 {
        #[cfg(test)]
        let skew = self.skew.load(std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(test))]
        let skew = 0;
        self.started.elapsed().as_secs() + skew
    }

    /// Let this much time seem to have passed for what is sealed.
    #[cfg(test)]
    pub(super) fn clock(&self, by: std::time::Duration) {
        self.skew
            .fetch_add(by.as_secs(), std::sync::atomic::Ordering::Relaxed);
    }

    pub(super) fn too_old(&self, at: u64) -> bool {
        self.seconds().saturating_sub(at) >= PAGE_TIME.as_secs()
    }

    /// Answer the app at its own address, proven before: with what it asked for, or an error.
    fn back(&self, redirect: &str, state: Option<&str>, what: (&str, &str)) -> Response<Body> {
        let mut params = vec![what];
        if let Some(state) = state {
            params.push(("state", state));
        }
        params.push(("iss", &self.settings.origin));
        self.frame.redirect(&wire::with_query(redirect, &params))
    }

    /// `GET /authorize`: anyone can send it, so it keeps nothing.
    fn consent(&self, request: &Request<Incoming>) -> Response<Body> {
        let unproven = || {
            self.frame
                .stopped(StatusCode::BAD_REQUEST, Message::UnknownLink)
        };
        let Some(params) = wire::parse(request.uri().query().unwrap_or_default()) else {
            return unproven();
        };
        // Until both the app and its address are proven, the browser is sent nowhere.
        let value = |name: &str| wire::one(&params, name).ok().flatten();
        let Some(app) = value("client_id").and_then(apps::find) else {
            return unproven();
        };
        let Some(redirect) = value("redirect_uri") else {
            return unproven();
        };
        let Some(answer) = apps::answer_at(app, redirect) else {
            return unproven();
        };
        let no = |state: Option<&str>, name: &str| self.back(redirect, state, ("error", name));
        let state = match wire::one(&params, "state") {
            Ok(None) => None,
            Ok(Some(state))
                if state.len() <= STATE_BYTES
                    && state.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) =>
            {
                Some(state)
            }
            _ => return no(None, "invalid_request"),
        };
        if wire::any_twice(&params) {
            return no(state, "invalid_request");
        }
        match value("response_type") {
            Some("code") => {}
            Some(_) => return no(state, "unsupported_response_type"),
            None => return no(state, "invalid_request"),
        }
        let challenge = value("code_challenge").filter(|c| {
            c.len() == 43
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
        let (Some(challenge), Some("S256")) = (challenge, value("code_challenge_method")) else {
            return no(state, "invalid_request");
        };
        if value("resource").is_some_and(|r| !self.settings.is_address(r)) {
            return no(state, "invalid_target");
        }
        // Kept if the browser has one, so that a second page does not undo the first.
        let tie = cookie(request, FORM_COOKIE)
            .filter(|c| c.len() == 43)
            .map(str::to_owned)
            .or_else(seal::token);
        let sealed = tie.as_ref().and_then(|tie| {
            self.sealer.seal(
                Kind::Form,
                &Form {
                    app,
                    redirect: redirect.to_owned(),
                    state: state.map(str::to_owned),
                    challenge: challenge.to_owned(),
                    tie: seal::challenge(tie),
                    at: self.seconds(),
                },
            )
        });
        let (Some(tie), Some(sealed)) = (tie, sealed) else {
            let status = StatusCode::SERVICE_UNAVAILABLE;
            return self.frame.stopped(status, Message::DoorProblem);
        };
        // The form's redirects: the door itself, GitHub's page, and this app's address.
        let form_action = format!("'self' {} {}", self.github.origin(), answer.origin);
        let mut response = self.frame.consent(&pages::Consent {
            name: apps::APPS[app].name,
            from: apps::APPS[app].host,
            answer: &answer.host,
            loopback: answer.loopback,
            door: &self.settings.url,
            form: &sealed,
            form_action: &form_action,
        });
        set_cookie(&mut response, FORM_COOKIE, &tie, PAGE_TIME.as_secs());
        response
    }

    /// `POST /authorize`: the person pressed Allow or Cancel on the page this door showed them.
    async fn decide(&self, request: Request<Incoming>) -> Response<Body> {
        let elsewhere = || self.frame.stopped(StatusCode::FORBIDDEN, Message::Expired);
        // Another origin is refused before this; here, saying none is refused too.
        if !request.headers().contains_key(header::ORIGIN) {
            return elsewhere();
        }
        let tie = cookie(&request, FORM_COOKIE).map(str::to_owned);
        // Kept, as reading the form takes the request with it.
        let headers = request.headers().clone();
        let params = match form(request, self.limits.form_bytes, self.limits.form_time).await {
            Ok(params) => params,
            Err(status) => return self.frame.stopped(status, Message::Expired),
        };
        let value = |name: &str| wire::one(&params, name).ok().flatten();
        let Some(data) = value("form").and_then(|f| self.sealer.open::<Form>(Kind::Form, f)) else {
            return elsewhere();
        };
        let same_browser = tie.is_some_and(|tie| seal::same(&seal::challenge(&tie), &data.tie));
        if !same_browser || self.too_old(data.at) {
            return elsewhere();
        }
        match value("action") {
            Some("allow") => {}
            Some("cancel") => {
                let no = ("error", "access_denied");
                return self.back(&data.redirect, data.state.as_deref(), no);
            }
            _ => return elsewhere(),
        }
        let (Some(github_state), Some(verifier), Some(id)) =
            (seal::token(), seal::token(), seal::random::<16>())
        else {
            let status = StatusCode::SERVICE_UNAVAILABLE;
            return self.frame.stopped(status, Message::DoorProblem);
        };
        let to_github = wire::with_query(
            &self.github.authorize,
            &[
                ("client_id", &self.settings.client_id),
                ("redirect_uri", &self.callback_address()),
                ("state", &github_state),
                ("code_challenge", &seal::challenge(&verifier)),
                ("code_challenge_method", "S256"),
                ("scope", "offline_access"),
                ("prompt", "select_account"),
            ],
        );
        let name = sign_in_cookie(&github_state);
        let Some(going) = self.sealer.seal(
            Kind::SignIn,
            &Going {
                app: data.app,
                redirect: data.redirect,
                state: data.state,
                challenge: data.challenge,
                github_state,
                verifier,
                at: self.seconds(),
                id,
                number: self.begun.fetch_add(1, Ordering::Relaxed),
            },
        ) else {
            let status = StatusCode::SERVICE_UNAVAILABLE;
            return self.frame.stopped(status, Message::DoorProblem);
        };
        let mut response = self.frame.redirect(&to_github);
        for old in self.to_drop(&headers) {
            set_cookie(&mut response, &old, "", 0);
        }
        set_cookie(&mut response, &name, &going, PAGE_TIME.as_secs());
        response
    }

    /// The sign-in cookies of this browser that make way for one more: those that can no longer
    /// finish, and then the oldest, so that no more than [`AT_ONCE`] are on the way.
    fn to_drop(&self, headers: &HeaderMap) -> Vec<String> {
        let values = || cookie_headers(headers);
        let mut live = Vec::new();
        let mut dropped = Vec::new();
        for name in wire::cookie_names(values(), SIGN_IN_COOKIE) {
            if !is_sign_in_cookie(name) {
                continue;
            }
            let going = wire::cookie(values(), name)
                .and_then(|c| self.sealer.open::<Going>(Kind::SignIn, c))
                .filter(|going| !self.too_old(going.at));
            match going {
                Some(going) => live.push((going.number, name.to_owned())),
                None => dropped.push(name.to_owned()),
            }
        }
        live.sort_unstable();
        let too_many = (live.len() + 1).saturating_sub(AT_ONCE);
        dropped.extend(live.into_iter().take(too_many).map(|(_, name)| name));
        dropped
    }

    fn callback_address(&self) -> String {
        format!("{}{CALLBACK_PATH}", self.settings.origin)
    }

    /// `GET /callback`: GitHub sends the browser back.
    ///
    /// A cookie is touched only when its `state` is the one that came back, so another site that
    /// sends a browser here cancels nothing. Once matched it has had its use, whatever happens.
    async fn callback(&self, ip: Counted, request: &Request<Incoming>) -> Response<Body> {
        let elsewhere = || {
            self.frame
                .stopped(StatusCode::BAD_REQUEST, Message::Expired)
        };
        let Some(params) = wire::parse(request.uri().query().unwrap_or_default()) else {
            return elsewhere();
        };
        let Some(state) = wire::one(&params, "state").ok().flatten() else {
            return elsewhere();
        };
        let name = sign_in_cookie(state);
        let Some(going) = cookie(request, &name)
            .and_then(|c| self.sealer.open::<Going>(Kind::SignIn, c))
            .filter(|going| seal::same(state, &going.github_state))
        else {
            return elsewhere();
        };
        let mut response = self.returned(ip, &params, going).await;
        set_cookie(&mut response, &name, "", 0);
        response
    }

    /// A return from GitHub to the browser whose sign-in it is.
    async fn returned(
        &self,
        ip: Counted,
        params: &[(String, String)],
        going: Going,
    ) -> Response<Body> {
        let elsewhere = || {
            self.frame
                .stopped(StatusCode::BAD_REQUEST, Message::Expired)
        };
        if self.too_old(going.at) || store(&self.sign_ins).used(&going.id) {
            return elsewhere();
        }
        let value = |name: &str| wire::one(params, name).ok().flatten();
        let state = going.state.as_deref();
        if let Some(why) = value("error") {
            let name = if why == "access_denied" {
                "access_denied"
            } else {
                "server_error"
            };
            return self.back(&going.redirect, state, ("error", name));
        }
        let Some(code) = value("code").filter(|c| !c.is_empty() && c.len() <= 512) else {
            return elsewhere();
        };
        // From here it costs a call to GitHub.
        if let Err(seconds) = self.callbacks.take(ip) {
            let status = StatusCode::TOO_MANY_REQUESTS;
            return after(self.frame.stopped(status, Message::TooMany), seconds);
        }
        let busy = || {
            let status = StatusCode::SERVICE_UNAVAILABLE;
            self.frame.stopped(status, Message::GitHubSilent)
        };
        let found = self.ask_who(code.to_owned(), going.verifier.clone()).await;
        let (number, tokens, asked) = match found {
            Found::Person(number, tokens, asked) => (number, tokens, asked),
            Found::Silent => {
                self.log
                    .say("agent-tale-mcp: sign-in: GitHub did not answer");
                return busy();
            }
            Found::Refused(why) => {
                self.log.say(&format!(
                    "agent-tale-mcp: sign-in: GitHub did not accept the code ({why})"
                ));
                let status = StatusCode::BAD_REQUEST;
                return self.frame.stopped(status, Message::GitHubRefused);
            }
            Found::NoExpiry => {
                self.log.say(NO_EXPIRY);
                return self.frame.stopped(StatusCode::FORBIDDEN, Message::NoExpiry);
            }
        };
        let Some(account) = self.settings.accounts.iter().find(|a| a.number == number) else {
            // GitHub's tokens are dropped here.
            self.log
                .say("agent-tale-mcp: sign-in: an account that is not on the list was refused");
            let status = StatusCode::FORBIDDEN;
            return self.frame.stopped(status, Message::NotListed);
        };
        let now = Instant::now();
        let grant = Grant {
            account,
            app: going.app,
            redirect: going.redirect.clone(),
            challenge: going.challenge,
            github: GitHubTokens {
                access: tokens.access,
                access_ends: asked + tokens.lasts,
                refresh: tokens.refresh,
            },
            cookie: going.id,
        };
        let code = store(&self.sign_ins).code_for(grant, now);
        let Some(code) = code else {
            // Another return with this cookie got there first, or there is no randomness.
            return if store(&self.sign_ins).used(&going.id) {
                elsewhere()
            } else {
                let status = StatusCode::SERVICE_UNAVAILABLE;
                self.frame.stopped(status, Message::DoorProblem)
            };
        };
        self.log
            .say("agent-tale-mcp: sign-in: a listed account signed in");
        self.back(&going.redirect, state, ("code", &code))
    }

    /// Ask GitHub, on a thread that may wait, who the code is for.
    async fn ask_who(&self, code: String, verifier: String) -> Found {
        // What GitHub gives is counted from here, before the call: never later than it was made.
        let asked = Instant::now();
        let by = asked + self.limits.github_time;
        let Some(turn) = self.github.turn(self.limits.github_wait).await else {
            return Found::Silent;
        };
        let github = Arc::clone(&self.github);
        let id = self.settings.client_id.clone();
        let secret = self.settings.client_secret.clone();
        let redirect = self.callback_address();
        tokio::task::spawn_blocking(move || {
            let _turn = turn;
            match github.exchange((&id, &secret), &code, &redirect, &verifier, by) {
                Answer::Tokens(tokens) => match github.account(tokens.access.secret(), by) {
                    Some(number) => Found::Person(number, tokens, asked),
                    None => Found::Silent,
                },
                Answer::Refused(why) => Found::Refused(why),
                Answer::NoExpiry(_) => Found::NoExpiry,
                Answer::Silent => Found::Silent,
            }
        })
        .await
        .unwrap_or(Found::Silent)
    }

    /// `POST /token`.
    async fn token(&self, request: Request<Incoming>) -> Response<Body> {
        let bad = StatusCode::BAD_REQUEST;
        let params = match form(request, self.limits.form_bytes, self.limits.form_time).await {
            Ok(params) => params,
            Err(status) => return error(status, "invalid_request"),
        };
        if wire::any_twice(&params) {
            return error(bad, "invalid_request");
        }
        let value = |name: &str| wire::one(&params, name).ok().flatten();
        let app = value("client_id").and_then(apps::find);
        let other_resource = value("resource").is_some_and(|r| !self.settings.is_address(r));
        match value("grant_type") {
            Some("authorization_code") => {
                let Some(code) = value("code") else {
                    return error(bad, "invalid_request");
                };
                let redirect = value("redirect_uri");
                let verifier = value("code_verifier");
                // A real code is used up by any try, so this comes before the other checks.
                let issued = store(&self.sign_ins).exchange(
                    code,
                    app.filter(|_| !other_resource),
                    redirect.unwrap_or_default(),
                    verifier.unwrap_or_default(),
                    Instant::now(),
                );
                if app.is_none() {
                    return error(bad, "invalid_client");
                }
                if redirect.is_none() || verifier.is_none() {
                    return error(bad, "invalid_request");
                }
                if other_resource {
                    return error(bad, "invalid_target");
                }
                match issued {
                    Some(issued) => self.give(&issued),
                    None => error(bad, "invalid_grant"),
                }
            }
            Some("refresh_token") => {
                let Some(app) = app else {
                    return error(bad, "invalid_client");
                };
                let Some(token) = value("refresh_token") else {
                    return error(bad, "invalid_request");
                };
                if other_resource {
                    return error(bad, "invalid_target");
                }
                let Some(renewal) = self.sealer.open::<Renewal>(Kind::Refresh, token) else {
                    return error(bad, "invalid_grant");
                };
                let now = Instant::now();
                let most = self.limits.refreshes_per_minute;
                let asked = {
                    let mut sign_ins = store(&self.sign_ins);
                    match sign_ins.begin_refresh(renewal.id, renewal.turn, app, most, now) {
                        Refresh::Ready => {
                            let issued = sign_ins.rotate(renewal.id, now);
                            drop(sign_ins);
                            return issued.map_or_else(unavailable, |i| self.give(&i));
                        }
                        other => other,
                    }
                };
                match asked {
                    Refresh::Again(issued) => self.give(&issued),
                    Refresh::AskGitHub(refresh) => match self.renew(renewal.id, refresh).await {
                        Renewed::Given(issued) => self.give(&issued),
                        Renewed::Ended => error(bad, "invalid_grant"),
                        Renewed::Silent => unavailable(),
                    },
                    Refresh::Busy => unavailable(),
                    Refresh::TooMany(seconds) => after(
                        error(StatusCode::TOO_MANY_REQUESTS, "invalid_request"),
                        seconds,
                    ),
                    Refresh::Ready | Refresh::Invalid => error(bad, "invalid_grant"),
                }
            }
            Some(_) => error(bad, "unsupported_grant_type"),
            None => error(bad, "invalid_request"),
        }
    }

    /// The new pair, to the app.
    fn give(&self, issued: &Issued) -> Response<Body> {
        let renewal = Renewal {
            id: issued.id,
            turn: issued.turn,
        };
        let Some(refresh) = self.sealer.seal(Kind::Refresh, &renewal) else {
            return unavailable();
        };
        json(
            StatusCode::OK,
            &serde_json::json!({
                "access_token": issued.access,
                "token_type": "Bearer",
                "expires_in": issued.expires_in,
                "refresh_token": refresh,
            }),
        )
    }

    /// Refresh GitHub's token first, then give a new pair. GitHub takes its refresh token once, so
    /// this runs as a task of its own: what GitHub gives is kept even if the app stops waiting.
    /// Then the door's tokens are left as they are, and the app's next try still works.
    async fn renew(&self, id: u64, refresh: Secret) -> Renewed {
        let (tell, heard) = oneshot::channel();
        let (github, sign_ins, log) = (
            Arc::clone(&self.github),
            Arc::clone(&self.sign_ins),
            self.log.clone(),
        );
        let client = (
            self.settings.client_id.clone(),
            self.settings.client_secret.clone(),
        );
        let (wait, time) = (self.limits.github_wait, self.limits.github_time);
        // Held while GitHub is asked: new tokens mean GitHub has stopped this one, and it is
        // not to go back to it, even when the sign-in ends meanwhile.
        let old = store(&self.sign_ins).github_access(id).map(|(old, _)| old);
        tokio::spawn(async move {
            let started = Instant::now();
            let answer = match github.turn(wait).await {
                Some(turn) => {
                    let github = Arc::clone(&github);
                    tokio::task::spawn_blocking(move || {
                        let _turn = turn;
                        github.refresh((&client.0, &client.1), &refresh, started + time)
                    })
                    .await
                    .unwrap_or(Answer::Silent)
                }
                None => Answer::Silent,
            };
            if let (Some(old), Answer::Tokens(_) | Answer::NoExpiry(_)) = (&old, &answer) {
                old.stopped_by_github();
            }
            drop(old);
            let renewed = renewed(&sign_ins, &log, id, answer, started, tell.is_closed());
            let _ = tell.send(renewed);
        });
        heard.await.unwrap_or(Renewed::Silent)
    }
}

const NO_EXPIRY: &str = "agent-tale-mcp: sign-in refused: GitHub gave a token that does not run \
                         out. Turn on \"Expire user authorization tokens\" in the GitHub App";

/// What GitHub's answer to a refresh does to the sign-in. `gone`: the app has stopped waiting.
fn renewed(
    sign_ins: &Mutex<SignIns>,
    log: &Log,
    id: u64,
    answer: Answer,
    asked: Instant,
    gone: bool,
) -> Renewed {
    let mut sign_ins = store(sign_ins);
    match answer {
        Answer::Tokens(tokens) => {
            sign_ins.github_gave(
                id,
                GitHubTokens {
                    access: tokens.access,
                    access_ends: asked + tokens.lasts,
                    refresh: tokens.refresh,
                },
            );
            if gone {
                return Renewed::Silent;
            }
            sign_ins
                .rotate(id, Instant::now())
                .map_or(Renewed::Ended, Renewed::Given)
        }
        // The person took the app away, or GitHub's token ran out.
        Answer::Refused("bad_refresh_token") => {
            sign_ins.end(id);
            log.say("agent-tale-mcp: GitHub refused a refresh (bad_refresh_token): signed out");
            Renewed::Ended
        }
        Answer::NoExpiry(_) => {
            sign_ins.end(id);
            log.say(NO_EXPIRY);
            Renewed::Ended
        }
        // Anything else is not GitHub saying no to this person: a wrong secret, or an outage.
        Answer::Refused(why) => {
            sign_ins.github_was_silent(id);
            log.say(&format!("agent-tale-mcp: GitHub refused a refresh ({why})"));
            Renewed::Silent
        }
        Answer::Silent => {
            sign_ins.github_was_silent(id);
            log.say("agent-tale-mcp: GitHub did not answer a refresh");
            Renewed::Silent
        }
    }
}

/// Metadata, which anyone may read.
fn public_json(body: &serde_json::Value) -> Response<Body> {
    let mut response = plain_answer(StatusCode::OK, "");
    *response.body_mut() = Full::new(Bytes::from(body.to_string())).boxed();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}
