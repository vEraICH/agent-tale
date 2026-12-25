//! The whole way through sign-in, against a stand-in for GitHub on this machine, and every way of
//! doing it wrong that rust-07c2 names. No real GitHub App, account or secret is used.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::look::Look;
use super::look::for_tests::Folder;
use super::oauth::{FORM_COOKIE, SIGN_IN_COOKIE};
use super::reading_tests::{Repo, answer_about_the_repo};
use super::tests::{INITIALIZE, Live, post, send, send_bytes, settings};
use super::{Door, Limits, Log};
use crate::github::GitHub;
use crate::seal;
use crate::signin::for_tests::{age, github_ends, sizes};
use crate::wire;

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

// ─── The stand-in for GitHub ───

/// How the stand-in answers when a token is given back.
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum Taking {
    /// `204`, and the token works no more.
    #[default]
    Well,
    Says(u16),
    /// No answer for longer than anyone waits.
    Hangs,
}

/// How the stand-in's token address behaves.
#[derive(Debug, Clone, Default)]
pub(super) enum Mood {
    #[default]
    Well,
    /// Answers well, after this long.
    Slow(Duration),
    /// Closes the connection with no answer.
    Down,
    /// `200` with this error in it.
    Says(&'static str),
    /// An answer far over what the door reads.
    TooMuch,
    /// Points elsewhere.
    Elsewhere,
    /// Tokens that never run out.
    NoExpiry,
}

#[derive(Default)]
pub(super) struct GitHubState {
    pub(super) mood: Mood,
    pub(super) taking: Taking,
    /// Each token given back: the path, the `Authorization` header as sent, and the body.
    pub(super) given_back: Vec<(String, String, String)>,
    /// The access tokens it has given, in order.
    pub(super) issued: Vec<String>,
    /// `/user` says nothing of who a token is for.
    pub(super) nameless: bool,
    /// Who `/user` says the next person is.
    pub(super) number: u64,
    pub(super) login: String,
    /// How long its access tokens say they last.
    lasts: u64,
    /// Its codes, each with the challenge and redirect address it was made for.
    codes: HashMap<String, (String, String)>,
    /// Refresh tokens it would still take.
    pub(super) refresh: Vec<String>,
    /// Every request line with its body, in order.
    pub(super) asked: Vec<String>,
    made: u64,
    /// The journal's repo (rust-07d1), and which account each access token is.
    pub(super) repo: Repo,
    pub(super) tokens: HashMap<String, u64>,
}

pub(super) struct StandIn {
    at: SocketAddr,
    state: Arc<Mutex<GitHubState>>,
}

impl StandIn {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let at = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
        let state = Arc::new(Mutex::new(GitHubState {
            number: 1,
            login: "ann-gh".into(),
            lasts: 8 * 60 * 60,
            ..GitHubState::default()
        }));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = Arc::clone(&shared);
                std::thread::spawn(move || answer_as_github(stream, &state));
            }
        });
        Self { at, state }
    }

    pub(super) fn set(&self, change: impl FnOnce(&mut GitHubState)) {
        change(&mut lock(&self.state));
    }

    /// Every request so far.
    pub(super) fn all_asked(&self) -> Vec<String> {
        lock(&self.state).asked.clone()
    }

    /// How many requests to a path have come.
    pub(super) fn asked(&self, path: &str) -> usize {
        lock(&self.state)
            .asked
            .iter()
            .filter(|line| line.contains(path))
            .count()
    }
}

fn answer_as_github(stream: TcpStream, state: &Mutex<GitHubState>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut headers = String::new();
    let mut authorization = String::new();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
            break;
        }
        let lower = header.to_ascii_lowercase();
        // Kept as sent: the app's name and secret are in letters of both kinds.
        if lower.starts_with("authorization:") {
            authorization = header["authorization:".len()..].trim().to_owned();
        }
        if let Some(n) = lower.strip_prefix("content-length:") {
            length = n.trim().parse().unwrap_or(0);
        }
        headers.push_str(&lower);
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let body = String::from_utf8_lossy(&body).into_owned();
    let mut words = line.split_whitespace();
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    lock(state).asked.push(format!("{method} {path} {body}"));
    let form: HashMap<String, String> = wire::parse(if method == "GET" { query } else { &body })
        .unwrap_or_default()
        .into_iter()
        .collect();
    let get = |name: &str| form.get(name).cloned().unwrap_or_default();
    let mut stream = reader.into_inner();
    let mut reply = |status: &str, more: &str, body: &str| {
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n{body}",
            body.len()
        );
    };
    match (method, path) {
        // The page a person signs in on: here, they already have.
        ("GET", "/login/oauth/authorize") => {
            let mut s = lock(state);
            s.made += 1;
            let code = format!("github-code-{}", s.made);
            s.codes
                .insert(code.clone(), (get("code_challenge"), get("redirect_uri")));
            let back = wire::with_query(
                &get("redirect_uri"),
                &[("code", &code), ("state", &get("state"))],
            );
            reply("302 Found", &format!("Location: {back}\r\n"), "");
        }
        ("POST", "/login/oauth/access_token") => {
            let mood = lock(state).mood.clone();
            match mood {
                Mood::Down => return,
                Mood::Says(error) => {
                    return reply("200 OK", "", &format!(r#"{{"error":"{error}"}}"#));
                }
                Mood::TooMuch => {
                    let much = "x".repeat(200_000);
                    return reply("200 OK", "", &format!(r#"{{"access_token":"{much}"}}"#));
                }
                Mood::Elsewhere => return reply("302 Found", "Location: /elsewhere\r\n", ""),
                Mood::Slow(by) => std::thread::sleep(by),
                Mood::Well | Mood::NoExpiry => {}
            }
            let mut s = lock(state);
            let client = get("client_id") == "Iv1.made-up"
                && get("client_secret") == "made-up-secret-77"
                && headers.contains("accept: application/json");
            let good = if get("grant_type") == "refresh_token" {
                let at = s.refresh.iter().position(|t| *t == get("refresh_token"));
                at.map(|at| s.refresh.remove(at)).is_some()
            } else {
                s.codes.remove(&get("code")).is_some_and(|(challenge, to)| {
                    challenge == seal::challenge(&get("code_verifier")) && to == get("redirect_uri")
                })
            };
            if !client || !good {
                let why = if get("grant_type") == "refresh_token" {
                    "bad_refresh_token"
                } else {
                    "bad_verification_code"
                };
                return reply("200 OK", "", &format!(r#"{{"error":"{why}"}}"#));
            }
            s.made += 1;
            let (access, refresh) = (format!("ghu_{}", s.made), format!("ghr_{}", s.made));
            s.refresh.push(refresh.clone());
            let number = s.number;
            s.tokens.insert(access.clone(), number);
            s.issued.push(access.clone());
            let answer = if matches!(s.mood, Mood::NoExpiry) {
                format!(r#"{{"access_token":"{access}","token_type":"bearer"}}"#)
            } else {
                format!(
                    r#"{{"access_token":"{access}","expires_in":{},"refresh_token":"{refresh}","token_type":"bearer"}}"#,
                    s.lasts
                )
            };
            reply("200 OK", "", &answer);
        }
        ("DELETE", path) if path.starts_with("/applications/") => {
            let taking = {
                let mut s = lock(state);
                let given = (path.to_owned(), authorization.clone(), body.clone());
                s.given_back.push(given);
                if matches!(s.taking, Taking::Well)
                    && let Ok(sent) = serde_json::from_str::<Value>(&body)
                {
                    s.tokens
                        .remove(sent["access_token"].as_str().unwrap_or_default());
                }
                s.taking
            };
            match taking {
                Taking::Well => reply("204 No Content", "", ""),
                Taking::Says(status) => reply(&format!("{status} No"), "", "{}"),
                Taking::Hangs => std::thread::sleep(Duration::from_secs(30)),
            }
        }
        ("GET", "/user") => {
            let s = lock(state);
            if headers.contains("authorization: bearer ghu_") && !s.nameless {
                let user = format!(r#"{{"login":"{}","id":{}}}"#, s.login, s.number);
                reply("200 OK", "", &user);
            } else {
                reply("401 Unauthorized", "", "{}");
            }
        }
        (method, path) if path.starts_with("/repos/") => {
            let account = {
                let s = lock(state);
                let token = between(&headers, "authorization: bearer ", "\n");
                s.tokens.get(token.trim()).copied()
            };
            let accept = between(&headers, "accept: ", "\n");
            let asked = (method, path, query, body.as_str());
            answer_about_the_repo(&mut stream, state, account, asked, accept.trim());
        }
        _ => reply("404 Not Found", "", ""),
    }
}

// ─── The door and a browser ───

pub(super) struct Page {
    pub(super) status: u16,
    head: String,
    body: String,
}

impl Page {
    fn read(answer: &str) -> Self {
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((answer, ""));
        Self {
            status: head
                .split_whitespace()
                .nth(1)
                .and_then(|c| c.parse().ok())
                .unwrap_or(0),
            head: head.to_owned(),
            body: body.to_owned(),
        }
    }

    fn headers<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.head.lines().filter_map(move |line| {
            let (n, v) = line.split_once(':')?;
            n.eq_ignore_ascii_case(name).then(|| v.trim())
        })
    }

    fn header<'a>(&'a self, name: &'a str) -> &'a str {
        self.headers(name).next().unwrap_or("")
    }

    /// The value the page sets for this cookie.
    fn cookie(&self, name: &str) -> Option<String> {
        self.headers("set-cookie").find_map(|c| {
            let value = c.strip_prefix(name)?.strip_prefix('=')?;
            Some(value.split(';').next().unwrap_or("").to_owned())
        })
    }

    /// The sign-in cookie the page sets, as `name=value`: of those it sets, the one with a value,
    /// or else one it clears.
    fn sign_in_cookie(&self) -> Option<String> {
        let set = || {
            self.headers("set-cookie")
                .filter(|c| c.starts_with(SIGN_IN_COOKIE))
                .filter_map(|c| c.split(';').next())
        };
        set()
            .find(|c| !c.ends_with('='))
            .or_else(|| set().next())
            .map(str::to_owned)
    }

    pub(super) fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }

    /// A parameter of the address it redirects to.
    fn sent(&self, name: &str) -> String {
        param(self.header("location"), name)
    }

    fn form_value(&self) -> String {
        between(&self.body, "name=\"form\" value=\"", "\"")
    }
}

fn between(text: &str, start: &str, end: &str) -> String {
    text.split_once(start)
        .and_then(|(_, rest)| rest.split_once(end))
        .map_or_else(String::new, |(value, _)| value.to_owned())
}

fn param(address: &str, name: &str) -> String {
    let query = address.split_once('?').map_or("", |(_, q)| q);
    wire::parse(query)
        .unwrap_or_default()
        .into_iter()
        .find(|(k, _)| k == name)
        .map_or_else(String::new, |(_, v)| v)
}

const DOOR: &str = "https://door.example.com";
pub(super) const WEB: (&str, &str) = (
    "https://claude.ai/oauth/mcp-oauth-client-metadata",
    "https://claude.ai/api/mcp/auth_callback",
);
const CODE: (&str, &str) = (
    "https://claude.ai/oauth/claude-code-client-metadata",
    "http://localhost:51234/callback",
);
const APP_STATE: &str = "the-app-s-own-state-4815162342";
const VERIFIER: &str = "the-app-s-own-verifier-of-at-least-43-characters";

/// An authorization request, with any parameter changed or (with `None`) left out.
fn authorize_path(app: (&str, &str), changes: &[(&str, Option<&str>)]) -> String {
    let challenge = seal::challenge(VERIFIER);
    let resource = format!("{DOOR}/mcp");
    let mut params: Vec<(&str, &str)> = vec![
        ("response_type", "code"),
        ("client_id", app.0),
        ("redirect_uri", app.1),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", APP_STATE),
        ("scope", "offline_access"),
        ("resource", &resource),
    ];
    for (name, value) in changes {
        params.retain(|(n, _)| n != name);
        if let Some(value) = value {
            params.push((name, value));
        }
    }
    wire::with_query("/authorize", &params)
}

pub(super) struct Harness {
    pub(super) door: Arc<Door>,
    pub(super) live: Live,
    pub(super) github: StandIn,
    pub(super) log: Arc<Mutex<Vec<String>>>,
}

/// Where a browser is after Allow: GitHub's address and the two cookies.
pub(super) struct Going {
    pub(super) to_github: String,
    pub(super) cookie: String,
}

pub(super) struct SignedIn {
    pub(super) access: String,
    pub(super) refresh: String,
}

impl Harness {
    pub(super) fn new() -> Self {
        Self::with(&[], Limits::DEFAULT)
    }

    pub(super) fn with(vars: &[(&str, &str)], limits: Limits) -> Self {
        let github = StandIn::start();
        let log = Arc::new(Mutex::new(Vec::new()));
        let lines = Arc::clone(&log);
        let client = GitHub::stand_in(&format!("http://{}", github.at), limits.github_at_once);
        let door = Door::new(
            settings(vars),
            limits,
            client,
            Log(Arc::new(move |line| lock(&lines).push(line.to_owned()))),
        )
        .unwrap_or_else(|why| panic!("no door: {why}"));
        let door = Arc::new(door);
        let live = Live::serving(Arc::clone(&door));
        Self {
            door,
            live,
            github,
            log,
        }
    }

    fn get(&self, path: &str, headers: &[&str]) -> Page {
        Page::read(&send(self.live.at, "GET", path, headers, ""))
    }

    fn submit(&self, path: &str, headers: &[&str], form: &[(&str, &str)]) -> Page {
        let body = wire::with_query("", form);
        let mut all = vec!["Content-Type: application/x-www-form-urlencoded"];
        all.extend_from_slice(headers);
        Page::read(&send(self.live.at, "POST", path, &all, &body[1..]))
    }

    /// Press a button on a consent page.
    fn press(&self, consent: &Page, action: &str, more: &[&str]) -> Page {
        let cookie = consent.cookie(FORM_COOKIE).unwrap_or_default();
        let cookie = format!("Cookie: {FORM_COOKIE}={cookie}");
        let origin = format!("Origin: {DOOR}");
        let mut headers = vec![cookie.as_str(), origin.as_str()];
        headers.extend_from_slice(more);
        self.submit(
            "/authorize",
            &headers,
            &[("form", &consent.form_value()), ("action", action)],
        )
    }

    /// The consent page, then Allow.
    pub(super) fn allow(&self, app: (&str, &str)) -> Going {
        let consent = self.get(&authorize_path(app, &[]), &[]);
        assert_eq!(consent.status, 200, "{}", consent.body);
        let allowed = self.press(&consent, "allow", &[]);
        assert_eq!(allowed.status, 303, "{}", allowed.body);
        Going {
            to_github: allowed.header("location").to_owned(),
            cookie: allowed.sign_in_cookie().unwrap_or_default(),
        }
    }

    /// Sign in on the stand-in's page: the path GitHub sends the browser back to.
    pub(super) fn at_github(&self, to_github: &str) -> String {
        let path = to_github
            .strip_prefix(&format!("http://{}", self.github.at))
            .unwrap_or_else(|| panic!("not sent to GitHub: {to_github}"));
        let page = Page::read(&send(self.github.at, "GET", path, &[], ""));
        page.header("location")
            .strip_prefix(DOOR)
            .unwrap_or_else(|| panic!("not sent back to the door: {}", page.head))
            .to_owned()
    }

    pub(super) fn callback(&self, path: &str, cookie: &str) -> Page {
        self.get(path, &[&format!("Cookie: {cookie}")])
    }

    /// As far as the answer to the app.
    pub(super) fn back_from_github(&self, app: (&str, &str)) -> Page {
        let going = self.allow(app);
        let path = self.at_github(&going.to_github);
        self.callback(&path, &going.cookie)
    }

    pub(super) fn code(&self, app: (&str, &str)) -> String {
        let back = self.back_from_github(app);
        assert_eq!(back.status, 303, "{}", back.body);
        back.sent("code")
    }

    pub(super) fn token(&self, form: &[(&str, &str)]) -> Page {
        self.submit("/token", &[], form)
    }

    pub(super) fn swap(&self, app: (&str, &str), code: &str) -> Page {
        self.token(&[
            ("grant_type", "authorization_code"),
            ("client_id", app.0),
            ("redirect_uri", app.1),
            ("code_verifier", VERIFIER),
            ("code", code),
        ])
    }

    pub(super) fn refresh(&self, app: (&str, &str), token: &str) -> Page {
        self.token(&[
            ("grant_type", "refresh_token"),
            ("client_id", app.0),
            ("refresh_token", token),
        ])
    }

    pub(super) fn sign_in(&self, app: (&str, &str)) -> SignedIn {
        signed_in(&self.swap(app, &self.code(app)))
    }

    /// What `/mcp` says to this token.
    pub(super) fn mcp(&self, token: &str) -> u16 {
        Page::read(&post(self.live.at, token, &[], INITIALIZE)).status
    }

    pub(super) fn printed(&self) -> String {
        lock(&self.log).join("\n")
    }
}

fn signed_in(page: &Page) -> SignedIn {
    assert_eq!(page.status, 200, "{}", page.body);
    let json = page.json();
    SignedIn {
        access: json["access_token"].as_str().unwrap_or_default().to_owned(),
        refresh: json["refresh_token"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    }
}

/// Status and `error` of an answer from `/token`.
fn refused(page: &Page) -> (u16, String) {
    assert_eq!(page.header("cache-control"), "no-store", "{}", page.head);
    let error = page.json()["error"].as_str().unwrap_or_default().to_owned();
    (page.status, error)
}

fn invalid_grant() -> (u16, String) {
    (400, "invalid_grant".into())
}

fn assert_page_headers(page: &Page) {
    let policy = page.header("content-security-policy");
    assert!(
        !policy.contains("unsafe") && !policy.contains("data:"),
        "{policy}"
    );
    assert!(!page.body.contains("style=") && !page.body.contains("<style"));
    for part in [
        "default-src 'none'",
        "style-src 'self'",
        "font-src 'self'",
        "img-src 'self'",
        "frame-ancestors 'none'",
        "base-uri 'none'",
        "form-action ",
    ] {
        assert!(policy.contains(part), "{part} missing: {policy}");
    }
    for (name, value) in [
        ("x-frame-options", "DENY"),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "same-origin"),
    ] {
        assert_eq!(page.header(name), value, "{name}: {}", page.head);
    }
}

// ─── The pages' files ───

/// The stylesheet's address, as the consent page gives it.
fn stylesheet(h: &Harness) -> String {
    let page = h.get(&authorize_path(WEB, &[]), &[]);
    between(&page.body, "<link rel=\"stylesheet\" href=\"", "\"")
}

#[test]
fn the_pages_files_come_from_the_door_and_may_be_kept() {
    // Like the pages, they are for a person's browser, which can be anywhere.
    let h = Harness::with(
        &[("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21")],
        Limits::DEFAULT,
    );
    let css = stylesheet(&h);
    assert!(
        css.starts_with("/look/") && css.ends_with("/sign-in.css"),
        "{css}"
    );
    for (name, kind, holds) in [
        ("sign-in.css", "text/css; charset=utf-8", "@font-face"),
        ("instrument-sans.woff2", "font/woff2", "wOF2"),
        (
            "OFL.txt",
            "text/plain; charset=utf-8",
            "SIL OPEN FONT LICENSE",
        ),
    ] {
        let path = css.replace("sign-in.css", name);
        let file = h.get(&path, &[]);
        assert_eq!(file.status, 200, "{path}");
        assert_eq!(file.header("content-type"), kind, "{path}");
        assert_eq!(
            file.header("cache-control"),
            "public, max-age=31536000, immutable"
        );
        assert_eq!(file.header("x-content-type-options"), "nosniff");
        assert_eq!(file.header("set-cookie"), "");
        assert!(file.body.contains(holds), "{path}");
        // A browser asks for a font as a page of this origin would.
        let own = h.get(&path, &[&format!("Origin: {DOOR}")]);
        assert_eq!(own.status, 200, "{path}");
        // The look is public and reads no cookie, so it is given whatever the origin: a door
        // reached as 127.0.0.1 shows its own fonts. No CORS header lets another site read it.
        for origin in [
            "Origin: http://127.0.0.1:8787",
            "Origin: https://evil.example",
        ] {
            let other = h.get(&path, &[origin]);
            assert_eq!(other.status, 200, "{path}: {origin}");
            assert_eq!(
                other.header("access-control-allow-origin"),
                "",
                "{}",
                other.head
            );
        }
        let elsewhere = ["Origin: https://evil.example"];
        assert_eq!(h.submit(&path, &elsewhere, &[]).status, 403, "{path}");
        assert_eq!(h.submit(&path, &[], &[]).status, 405, "{path}");
    }
    let folder = css.replace("sign-in.css", "");
    for path in [
        "/look/sign-in.css".to_owned(),
        folder.clone(),
        format!("{folder}pages.rs"),
        format!("{folder}../../healthz"),
    ] {
        let answer = h.get(&path, &[]);
        assert_eq!(answer.status, 404, "{path}: {}", answer.body);
        assert_eq!(answer.header("cache-control"), "", "{path}");
    }
}

#[test]
fn the_pages_files_are_counted_with_the_pages() {
    let limits = Limits {
        pages_per_minute: 3,
        ..Limits::DEFAULT
    };
    let h = Harness::with(&[], limits);
    let css = stylesheet(&h);
    assert_eq!(h.get(&css, &[]).status, 200);
    assert_eq!(h.get(&css, &[]).status, 200);
    let spent = h.get(&css, &[]);
    assert_eq!(spent.status, 429);
    assert_eq!(spent.header("cache-control"), "no-store");
    assert!(spent.body.contains("Too many tries just now."));
    // It takes nothing from the counts of `/mcp` or `/healthz`.
    assert_eq!(h.get("/healthz", &[]).status, 200);
}

#[test]
fn the_font_has_a_count_in_all_and_nothing_else_does() {
    let limits = Limits {
        big_files_per_minute: 3,
        ..Limits::DEFAULT
    };
    let h = Harness::with(&[("AGENT_TALE_DOOR_PROXIES", "1")], limits);
    let css = {
        let page = h.get(&authorize_path(WEB, &[]), &["X-Forwarded-For: 192.0.2.1"]);
        between(&page.body, "<link rel=\"stylesheet\" href=\"", "\"")
    };
    let font = css.replace("sign-in.css", "instrument-sans.woff2");
    let get = |path: &str, n: u8| h.get(path, &[&format!("X-Forwarded-For: 198.51.100.{n}")]);
    assert_eq!([1, 2, 3].map(|n| get(&font, n).status), [200; 3]);
    // A new address is refused the font and nothing else.
    let spent = get(&font, 4);
    assert_eq!(spent.status, 429);
    assert!(!spent.header("retry-after").is_empty());
    assert_eq!(spent.header("cache-control"), "");
    assert_eq!(get(&css, 4).status, 200);
    assert_eq!(get(&authorize_path(WEB, &[]), 4).status, 200);
}

// ─── A look of the owner's own ───

const LOOK_CSS: &[u8] = b"body { background: url(\"sky.svg\"); cursor: url(dot.png), auto; }\n\
    @font-face { font-family: F; src: url('face.woff2'); }\n";
const LOOK_SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>1</script></svg>";
/// Bytes that are not text, as a font's and a picture's are.
const LOOK_FONT: &[u8] = b"wOF2\x00\x01\xff\xfe";
const LOOK_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00";

fn own_look() -> Folder {
    Folder::with(&[
        ("sign-in.css", LOOK_CSS),
        ("face.woff2", LOOK_FONT),
        ("sky.svg", LOOK_SVG),
        ("dot.png", LOOK_PNG),
        ("OFL.txt", b"a licence"),
    ])
}

fn with_look(folder: &Folder, more: &[(&str, &str)], limits: Limits) -> Harness {
    let setting = folder.setting();
    let mut vars = vec![("AGENT_TALE_DOOR_LOOK", setting.as_str())];
    vars.extend_from_slice(more);
    Harness::with(&vars, limits)
}

/// A file as the door gives it: the head as text, the body as bytes.
fn fetch(h: &Harness, path: &str) -> (Page, Vec<u8>) {
    let answer = send_bytes(h.live.at, "GET", path, &[], "");
    let head = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or_else(|| panic!("no answer to {path}"));
    let page = Page::read(&String::from_utf8_lossy(&answer[..head]));
    (page, answer[head + 4..].to_vec())
}

#[test]
fn an_owner_s_look_is_linked_and_served_with_its_types_and_headers() {
    let folder = own_look();
    let h = with_look(&folder, &[], Limits::DEFAULT);
    let page = h.get(&authorize_path(WEB, &[]), &[]);
    assert_eq!(page.status, 200);
    assert_page_headers(&page);
    let css = stylesheet(&h);
    assert_ne!(css, Look::built_in().stylesheet());
    for (name, kind, content) in [
        ("sign-in.css", "text/css; charset=utf-8", LOOK_CSS),
        ("face.woff2", "font/woff2", LOOK_FONT),
        ("sky.svg", "image/svg+xml", LOOK_SVG),
        ("dot.png", "image/png", LOOK_PNG),
        ("OFL.txt", "text/plain; charset=utf-8", b"a licence"),
    ] {
        let (file, body) = fetch(&h, &css.replace("sign-in.css", name));
        assert_eq!((file.status, body.as_slice()), (200, content), "{name}");
        for (header, value) in [
            ("content-type", kind),
            ("cache-control", "public, max-age=31536000, immutable"),
            ("x-content-type-options", "nosniff"),
            ("content-security-policy", "default-src 'none'; sandbox"),
        ] {
            assert_eq!(file.header(header), value, "{name} {header}");
        }
    }
    // Nothing of the built-in look is there besides.
    let built_in = css.replace("sign-in.css", "instrument-sans.woff2");
    assert_eq!(h.get(&built_in, &[]).status, 404);
    // The built-in look's files have the same headers.
    let h = Harness::new();
    let (file, _) = fetch(&h, &stylesheet(&h));
    assert_eq!(
        file.header("content-security-policy"),
        "default-src 'none'; sandbox"
    );
}

#[test]
fn the_folder_is_read_once_and_never_again() {
    let folder = own_look();
    let h = with_look(&folder, &[], Limits::DEFAULT);
    let css = stylesheet(&h);
    folder.write("sign-in.css", b"body { display: none }");
    folder.write("sky.svg", b"<svg/>");
    std::fs::remove_file(folder.path().join("dot.png")).unwrap_or_else(|e| panic!("{e}"));
    folder.write("new.svg", b"<svg/>");
    assert_eq!(stylesheet(&h), css);
    for (name, content) in [
        ("sign-in.css", LOOK_CSS),
        ("sky.svg", LOOK_SVG),
        ("dot.png", LOOK_PNG),
    ] {
        let (file, body) = fetch(&h, &css.replace("sign-in.css", name));
        assert_eq!((file.status, body.as_slice()), (200, content), "{name}");
    }
    assert_eq!(
        h.get(&css.replace("sign-in.css", "new.svg"), &[]).status,
        404
    );
}

#[test]
fn a_folder_that_breaks_a_rule_gives_no_settings_and_names_the_file() {
    let folder = own_look();
    folder.write("site.js", b"x");
    let read = |setting: &str| {
        let vars = super::tests::with_needed(&[("AGENT_TALE_DOOR_LOOK", setting)]);
        super::Settings::read(&vars)
    };
    let wrong = read(&folder.setting()).err().unwrap_or_default();
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(
        wrong[0].starts_with("AGENT_TALE_DOOR_LOOK: site.js is not a kind of file"),
        "{wrong:?}"
    );
    assert!(!wrong[0].contains(&folder.setting()), "{wrong:?}");
    // Empty is not set.
    let none = read("").unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(none.look, Look::built_in());
}

#[test]
fn a_look_s_big_files_have_a_count_in_all_and_its_others_do_not() {
    let limits = Limits {
        big_files_per_minute: 3,
        ..Limits::DEFAULT
    };
    let folder = Folder::with(&[
        // Over 8 KB, and never counted: without it a page is bare.
        ("sign-in.css", &[b' '; 9 * 1024]),
        ("big.png", &[0; 8 * 1024 + 1]),
        ("face.woff2", &[0; 9 * 1024]),
        ("edge.png", &[0; 8 * 1024]),
        ("small.woff2", &[0; 100]),
    ]);
    let h = with_look(&folder, &[("AGENT_TALE_DOOR_PROXIES", "1")], limits);
    let css = {
        let page = h.get(&authorize_path(WEB, &[]), &["X-Forwarded-For: 192.0.2.1"]);
        between(&page.body, "<link rel=\"stylesheet\" href=\"", "\"")
    };
    let get = |name: &str, n: u8| {
        let path = css.replace("sign-in.css", name);
        h.get(&path, &[&format!("X-Forwarded-For: 198.51.100.{n}")])
            .status
    };
    // One count for all the big files, whoever asks.
    assert_eq!(
        [get("big.png", 1), get("face.woff2", 2), get("big.png", 3)],
        [200; 3]
    );
    assert_eq!([get("big.png", 4), get("face.woff2", 4)], [429; 2]);
    for name in ["sign-in.css", "edge.png", "small.woff2"] {
        assert_eq!(get(name, 4), 200, "{name}");
    }
}

/// With no setting a page is what it was before there was one.
#[test]
fn with_no_folder_the_pages_are_the_built_in_ones() {
    let h = Harness::new();
    let page = h.get("/authorize", &[]);
    assert_eq!(page.status, 400);
    let css = Look::built_in().stylesheet();
    assert_eq!(
        page.body,
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <title>Link cannot be used</title>\n<link rel=\"stylesheet\" href=\"{css}\">\n\
             </head>\n<body>\n<header class=\"bar\"><div class=\"in\">door.example.com</div></header>\n\
             <main class=\"page\">\n<div>\n<p class=\"label\">Nothing was allowed</p>\n\
             <h1>This link cannot be used.</h1>\n<p class=\"lead\">It does not name an app and \
             an address this door knows. Nothing was sent anywhere.</p>\n</div>\n\
             <ol class=\"steps side\">\n<li>Close this page.</li>\n<li>Connect from Claude \
             itself, not from a link someone sent you.</li>\n</ol>\n</main>\n\
             <footer class=\"foot\"><div class=\"in\">Made with Agent-Tale</div></footer>\n\
             </body>\n</html>\n"
        )
    );
    assert_eq!(
        page.header("content-security-policy"),
        "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; base-uri 'none'; \
         frame-ancestors 'none'; form-action 'none'"
    );
}

// ─── The whole way through ───

#[test]
fn both_apps_sign_in_and_reach_mcp_with_both_revisions() {
    for app in [WEB, CODE] {
        let h = Harness::new();
        let consent = h.get(&authorize_path(app, &[]), &[]);
        assert_eq!(consent.status, 200);
        assert_page_headers(&consent);
        let github = format!("http://{}", h.github.at);
        let back_to = if app == WEB {
            "https://claude.ai"
        } else {
            "http://localhost:51234"
        };
        assert!(
            consent
                .header("content-security-policy")
                .ends_with(&format!("form-action 'self' {github} {back_to}")),
            "{}",
            consent.head
        );
        for said in [
            "claude.ai",
            back_to.split_once("://").map_or("", |(_, host)| host),
            "https://door.example.com/mcp",
            "read and write tales in this journal, as the authors its owner listed for you",
            "GitHub's own page",
        ] {
            assert!(consent.body.contains(said), "{said}: {}", consent.body);
        }
        assert_eq!(
            consent.body.contains("Any program on this computer"),
            app == CODE
        );
        for unsaid in ["ann", "bo-gh", "<script", "http://127.0.0.1", "src="] {
            assert!(!consent.body.contains(unsaid), "{unsaid}");
        }
        // Nothing is kept and nothing is set for GitHub before Allow.
        assert_eq!(consent.sign_in_cookie(), None);
        assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0));
        assert_eq!(h.github.asked("/login"), 0);
        for cookie in consent.headers("set-cookie") {
            assert!(
                cookie.ends_with("; Max-Age=600; Path=/; Secure; HttpOnly; SameSite=Lax"),
                "{cookie}"
            );
        }

        let allowed = h.press(&consent, "allow", &[]);
        assert_eq!(allowed.status, 303);
        let to_github = allowed.header("location").to_owned();
        assert!(to_github.starts_with(&format!("{github}/login/oauth/authorize?")));
        assert_eq!(param(&to_github, "client_id"), "Iv1.made-up");
        assert_eq!(
            param(&to_github, "redirect_uri"),
            format!("{DOOR}/callback")
        );
        assert_eq!(param(&to_github, "code_challenge_method"), "S256");
        assert_eq!(param(&to_github, "code_challenge").len(), 43);
        assert_eq!(param(&to_github, "scope"), "offline_access");
        assert_eq!(param(&to_github, "prompt"), "select_account");
        assert_ne!(param(&to_github, "state"), APP_STATE);
        assert_ne!(
            param(&to_github, "code_challenge"),
            seal::challenge(VERIFIER)
        );
        assert!(!to_github.contains("made-up-secret"));
        let cookie = allowed.sign_in_cookie().unwrap_or_default();
        assert!(!cookie.contains(APP_STATE) && !cookie.is_empty());

        let path = h.at_github(&to_github);
        let back = h.callback(&path, &cookie);
        assert_eq!(back.status, 303, "{}", back.body);
        assert!(back.header("location").starts_with(&format!("{}?", app.1)));
        assert_eq!(back.sent("state"), APP_STATE);
        assert_eq!(back.sent("iss"), DOOR);
        assert!(back.sign_in_cookie().is_some_and(|c| c.ends_with('=')));
        let code = back.sent("code");
        assert_eq!(code.len(), 43);

        let answer = h.swap(app, &code);
        let json = answer.json();
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(json["token_type"], "Bearer");
        assert_eq!(json["expires_in"], 3600);
        assert_eq!(answer.header("cache-control"), "no-store");
        assert_eq!(answer.header("content-type"), "application/json");
        let first = signed_in(&answer);
        // The door's tokens are its own: nothing of GitHub's is in the answer.
        assert!(!answer.body.contains("ghu_") && !answer.body.contains("ghr_"));
        both_revisions(&h, &first.access);

        let second = signed_in(&h.refresh(app, &first.refresh));
        assert_ne!(second.access, first.access);
        assert_ne!(second.refresh, first.refresh);
        assert_eq!(h.mcp(&first.access), 401, "the old one stops");
        both_revisions(&h, &second.access);
        assert_eq!(h.github.asked("access_token"), 1, "no refresh was needed");
    }
}

fn both_revisions(h: &Harness, token: &str) {
    assert_eq!(h.mcp(token), 200);
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"t","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}}"#;
    let answer = post(
        h.live.at,
        token,
        &[
            "MCP-Protocol-Version: 2026-07-28",
            "Mcp-Method: server/discover",
        ],
        &format!(r#"{{"jsonrpc":"2.0","id":4,"method":"server/discover","params":{{{meta}}}}}"#),
    );
    assert!(answer.contains(r#""supportedVersions""#), "{answer}");
}

#[test]
fn the_metadata_says_what_claude_looks_for() {
    let h = Harness::new();
    let answer = h.get("/.well-known/oauth-authorization-server", &[]);
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), "application/json");
    assert_eq!(
        answer.json(),
        serde_json::json!({
            "issuer": DOOR,
            "authorization_endpoint": format!("{DOOR}/authorize"),
            "token_endpoint": format!("{DOOR}/token"),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none"],
            "client_id_metadata_document_supported": true,
            "authorization_response_iss_parameter_supported": true,
            "scopes_supported": ["offline_access"],
        })
    );
    let resource = h.get("/.well-known/oauth-protected-resource/mcp", &[]);
    assert_eq!(
        resource.json()["authorization_servers"],
        serde_json::json!([DOOR])
    );
    for path in ["/register", "/.well-known/openid-configuration"] {
        assert_eq!(h.get(path, &[]).status, 404, "{path}");
    }
    assert_eq!(h.submit("/register", &[], &[("a", "b")]).status, 404);
}

// ─── 1. A trick link ───

/// Parameters of an authorization request to change, or (with `None`) to leave out.
type Changes = &'static [(&'static str, Option<&'static str>)];

#[test]
fn a_link_to_another_address_or_another_app_is_a_page_and_never_a_redirect() {
    let h = Harness::new();
    let trick: &[(&str, Changes)] = &[
        (
            "another address",
            &[("redirect_uri", Some("https://evil.example/cb"))],
        ),
        ("the other app's address", &[("redirect_uri", Some(CODE.1))]),
        ("the other app", &[("client_id", Some(CODE.0))]),
        (
            "an app of one's own",
            &[("client_id", Some("https://evil.example/app"))],
        ),
        ("no app", &[("client_id", None)]),
        ("no address", &[("redirect_uri", None)]),
        (
            "a longer host",
            &[(
                "redirect_uri",
                Some("https://claude.ai.evil.example/api/mcp/auth_callback"),
            )],
        ),
        (
            "a query",
            &[(
                "redirect_uri",
                Some("https://claude.ai/api/mcp/auth_callback?to=x"),
            )],
        ),
    ];
    for (name, changes) in trick {
        let page = h.get(&authorize_path(WEB, changes), &[]);
        assert_eq!(page.status, 400, "{name}");
        assert_eq!(page.header("location"), "", "{name}");
        assert_page_headers(&page);
        assert!(!page.body.contains("evil.example"), "{name}: {}", page.body);
        assert_eq!(page.cookie(FORM_COOKIE), None, "{name}");
    }
    // Twice over is not proven either.
    for twice in ["client_id=x", "redirect_uri=https%3A%2F%2Fevil.example%2F"] {
        let page = h.get(&format!("{}&{twice}", authorize_path(WEB, &[])), &[]);
        assert_eq!((page.status, page.header("location")), (400, ""), "{twice}");
    }
}

#[test]
fn other_mistakes_go_back_to_the_proven_app_with_its_state_and_the_issuer() {
    let h = Harness::new();
    let cases: &[(Changes, &str)] = &[
        (
            &[("response_type", Some("token"))],
            "unsupported_response_type",
        ),
        (&[("response_type", None)], "invalid_request"),
        (&[("code_challenge", None)], "invalid_request"),
        (&[("code_challenge", Some("short"))], "invalid_request"),
        (
            &[("code_challenge_method", Some("plain"))],
            "invalid_request",
        ),
        (&[("code_challenge_method", None)], "invalid_request"),
        (
            &[("resource", Some("https://door.example.com/"))],
            "invalid_target",
        ),
        (
            &[("resource", Some("https://other.example/mcp"))],
            "invalid_target",
        ),
    ];
    for (changes, error) in cases {
        let page = h.get(&authorize_path(WEB, changes), &[]);
        assert_eq!(page.status, 303, "{changes:?}: {}", page.body);
        assert!(page.header("location").starts_with(&format!("{}?", WEB.1)));
        assert_eq!(page.sent("error"), *error, "{changes:?}");
        assert_eq!(page.sent("state"), APP_STATE);
        assert_eq!(page.sent("iss"), DOOR);
        assert_eq!(page.sent("code"), "");
    }
    let twice = h.get(&format!("{}&scope=x", authorize_path(WEB, &[])), &[]);
    assert_eq!(twice.sent("error"), "invalid_request");
    let long = "s".repeat(1025);
    let page = h.get(&authorize_path(WEB, &[("state", Some(&long))]), &[]);
    assert_eq!(page.sent("error"), "invalid_request");
    assert_eq!(page.sent("state"), "", "too long to hand back");
    // Without a resource or a state, all is well.
    let page = h.get(
        &authorize_path(WEB, &[("resource", None), ("state", None)]),
        &[],
    );
    assert_eq!(page.status, 200);
}

#[test]
fn the_longest_state_still_fits_in_a_cookie_and_comes_back_whole() {
    let h = Harness::new();
    let state = "\"".repeat(1024);
    let consent = h.get(&authorize_path(WEB, &[("state", Some(&state))]), &[]);
    let allowed = h.press(&consent, "allow", &[]);
    let cookie = allowed.sign_in_cookie().unwrap_or_default();
    // Browsers keep a cookie of up to 4096 bytes, name and value.
    assert!(cookie.len() < 4096, "{}", cookie.len());
    let path = h.at_github(allowed.header("location"));
    let back = h.callback(&path, &cookie);
    assert_eq!(back.sent("state"), state);
}

// ─── 2. A page on another site sends the Allow form ───

#[test]
fn the_allow_form_is_taken_only_from_this_door_s_page_in_this_browser() {
    let h = Harness::new();
    let consent = h.get(&authorize_path(WEB, &[]), &[]);
    let form = consent.form_value();
    let cookie = format!(
        "Cookie: {FORM_COOKIE}={}",
        consent.cookie(FORM_COOKIE).unwrap_or_default()
    );
    let other = h.get(&authorize_path(WEB, &[]), &[]);
    let others_cookie = format!(
        "Cookie: {FORM_COOKIE}={}",
        other.cookie(FORM_COOKIE).unwrap_or_default()
    );
    let origin = format!("Origin: {DOOR}");
    let allow: [(&str, &str); 2] = [("form", &form), ("action", "allow")];
    let mut changed = form.clone();
    changed.replace_range(40..41, if &form[40..41] == "A" { "B" } else { "A" });
    for (name, headers, form) in [
        (
            "another origin",
            vec![cookie.as_str(), "Origin: https://evil.example"],
            &allow,
        ),
        ("origin null", vec![cookie.as_str(), "Origin: null"], &allow),
        ("no origin", vec![cookie.as_str()], &allow),
        ("no cookie", vec![origin.as_str()], &allow),
        (
            "another's cookie",
            vec![others_cookie.as_str(), origin.as_str()],
            &allow,
        ),
        (
            "a changed form",
            vec![cookie.as_str(), origin.as_str()],
            &[("form", changed.as_str()), ("action", "allow")],
        ),
        (
            "no form",
            vec![cookie.as_str(), origin.as_str()],
            &[("x", "y"), ("action", "allow")],
        ),
        (
            "no button",
            vec![cookie.as_str(), origin.as_str()],
            &[("form", form.as_str()), ("action", "yes")],
        ),
    ] {
        let page = h.submit("/authorize", &headers, form);
        assert_eq!(page.status, 403, "{name}: {}", page.body);
        assert_eq!(page.header("location"), "", "{name}");
        assert_eq!(page.sign_in_cookie(), None, "{name}");
    }
    // Ten minutes on, the same page is too old.
    let consent = h.get(&authorize_path(WEB, &[]), &[]);
    h.door.clock(Duration::from_secs(600));
    let page = h.press(&consent, "allow", &[]);
    assert_eq!((page.status, page.header("location")), (403, ""));
}

#[test]
fn cancel_goes_back_with_access_denied_and_starts_nothing() {
    let h = Harness::new();
    let consent = h.get(&authorize_path(CODE, &[]), &[]);
    let page = h.press(&consent, "cancel", &[]);
    assert_eq!(page.status, 303);
    assert!(page.header("location").starts_with(&format!("{}?", CODE.1)));
    assert_eq!(page.sent("error"), "access_denied");
    assert_eq!(page.sent("state"), APP_STATE);
    assert_eq!(page.sent("iss"), DOOR);
    assert_eq!(page.sign_in_cookie(), None);
    assert_eq!(h.github.asked("/"), 0);
}

// ─── 3. A callback that is not this browser's ───

#[test]
fn a_callback_without_this_browser_s_cookie_and_state_is_refused_before_github_is_asked() {
    let h = Harness::new();
    let mine = h.allow(WEB);
    let theirs = h.allow(WEB);
    let my_path = h.at_github(&mine.to_github);
    let their_path = h.at_github(&theirs.to_github);
    let form = h.get(&authorize_path(WEB, &[]), &[]).form_value();
    let code_only = my_path.split("&state=").next().unwrap_or("").to_owned();
    let my_name = mine.cookie.split('=').next().unwrap_or("").to_owned();
    let their_value = theirs.cookie.split_once('=').map_or("", |(_, v)| v);
    let form_as_mine = format!("{my_name}={form}");
    let theirs_as_mine = format!("{my_name}={their_value}");
    for (name, path, cookie, matched) in [
        // Someone starts a sign-in and gets another person to finish it…
        (
            "their link, my cookie",
            &their_path,
            mine.cookie.as_str(),
            false,
        ),
        // …and the other way round.
        (
            "my link, their cookie",
            &my_path,
            theirs.cookie.as_str(),
            false,
        ),
        (
            "their cookie under my name",
            &my_path,
            &theirs_as_mine,
            false,
        ),
        ("no cookie", &my_path, "", false),
        (
            "another state",
            &format!("{code_only}&state=other"),
            mine.cookie.as_str(),
            false,
        ),
        ("no state", &code_only, mine.cookie.as_str(), false),
        (
            "the form's seal as a cookie",
            &my_path,
            &form_as_mine,
            false,
        ),
        (
            "no code",
            &my_path.replace("code=", "kode="),
            mine.cookie.as_str(),
            true,
        ),
    ] {
        let page = h.callback(path, cookie);
        assert_eq!(page.status, 400, "{name}: {}", page.body);
        assert_eq!(page.header("location"), "", "{name}");
        assert!(page.body.contains("Nothing new was allowed"), "{name}");
        let cleared = matched.then(|| format!("{my_name}="));
        assert_eq!(page.sign_in_cookie(), cleared, "{name}");
        assert_page_headers(&page);
    }
    assert_eq!(h.github.asked("access_token"), 0);
    // Ten minutes on, the right cookie is too old.
    h.door.clock(Duration::from_secs(600));
    assert_eq!(h.callback(&my_path, &mine.cookie).status, 400);
    assert_eq!(h.github.asked("access_token"), 0);
    assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0));
}

#[test]
fn a_cookie_signs_in_once() {
    let h = Harness::new();
    let going = h.allow(WEB);
    let path = h.at_github(&going.to_github);
    assert_eq!(h.callback(&path, &going.cookie).status, 303);
    // Even with a fresh code from GitHub.
    let again = h.at_github(&going.to_github);
    let page = h.callback(&again, &going.cookie);
    assert_eq!((page.status, page.header("location")), (400, ""));
    assert_eq!(h.github.asked("access_token"), 1);
}

#[test]
fn saying_no_on_github_s_page_goes_back_to_the_app() {
    let h = Harness::new();
    let going = h.allow(WEB);
    let state = param(&going.to_github, "state");
    let path = wire::with_query(
        "/callback",
        &[("error", "access_denied"), ("state", &state)],
    );
    let page = h.callback(&path, &going.cookie);
    assert_eq!(page.sent("error"), "access_denied");
    assert_eq!(page.sent("state"), APP_STATE);
    let path = wire::with_query("/callback", &[("error", "anything"), ("state", &state)]);
    assert_eq!(
        h.callback(&path, &going.cookie).sent("error"),
        "server_error"
    );
    assert_eq!(h.github.asked("access_token"), 0);
}

// ─── 4. The list ───

#[test]
fn only_the_number_on_the_list_gets_in() {
    let h = Harness::new();
    for (number, login) in [(999, "mallory"), (999, "ann-gh"), (12, "bo-gh")] {
        h.github.set(|g| {
            g.number = number;
            g.login = login.into();
        });
        let page = h.back_from_github(WEB);
        assert_eq!(page.status, 403, "{number} {login}");
        assert_eq!(page.header("location"), "");
        assert_page_headers(&page);
        assert!(page.body.contains("This account is not on the list."));
        assert!(page.body.contains("Send the owner your GitHub username."));
        for name in ["ann", "bo", "mallory"] {
            assert!(!page.body.contains(&format!("{name}-gh")), "{}", page.body);
            assert!(
                !page.body.contains(name) || name != "mallory",
                "{}",
                page.body
            );
        }
        // Nothing of theirs is kept, not even that the cookie was used.
        assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0));
    }
    // The list's number under another login: that one gets in.
    h.github.set(|g| {
        g.number = 1;
        g.login = "renamed-since".into();
    });
    let token = h.sign_in(WEB).access;
    assert_eq!(h.mcp(&token), 200);
    assert!(!h.printed().contains("renamed") && !h.printed().contains("mallory"));
}

// ─── 5. The door's code ───

#[test]
fn a_code_used_twice_ends_what_it_made() {
    let h = Harness::new();
    let code = h.code(WEB);
    let first = signed_in(&h.swap(WEB, &code));
    assert_eq!(h.mcp(&first.access), 200);
    assert_eq!(refused(&h.swap(WEB, &code)), invalid_grant());
    assert_eq!(h.mcp(&first.access), 401);
    assert_eq!(refused(&h.refresh(WEB, &first.refresh)), invalid_grant());
}

#[test]
fn a_code_is_for_its_own_app_address_and_verifier_and_one_try() {
    let h = Harness::new();
    let wrong: &[(&str, &str)] = &[
        ("client_id", CODE.0),
        ("redirect_uri", CODE.1),
        ("redirect_uri", "https://claude.ai/api/mcp/auth_callback/"),
        (
            "code_verifier",
            "not-the-verifier-but-long-enough-to-be-one-0",
        ),
        ("code_verifier", "short"),
    ];
    for (name, value) in wrong {
        let code = h.code(WEB);
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("client_id", WEB.0),
            ("redirect_uri", WEB.1),
            ("code_verifier", VERIFIER),
            ("code", code.as_str()),
        ];
        for pair in &mut form {
            if pair.0 == *name {
                pair.1 = value;
            }
        }
        assert_eq!(refused(&h.token(&form)), invalid_grant(), "{name}={value}");
        assert_eq!(refused(&h.swap(WEB, &code)), invalid_grant(), "used up");
    }
    // After sixty seconds.
    let code = h.code(WEB);
    age(&mut lock(&h.door.sign_ins), Duration::from_secs(60));
    assert_eq!(refused(&h.swap(WEB, &code)), invalid_grant());
    assert_eq!(sizes(&lock(&h.door.sign_ins)).1, 0, "no sign-in was made");
}

#[test]
fn a_request_to_token_that_is_not_one_is_named_by_its_fault() {
    let h = Harness::new();
    let fault = |form: &[(&str, &str)]| refused(&h.token(form));
    let is = |status: u16, name: &str| (status, name.to_owned());
    assert_eq!(fault(&[]), is(400, "invalid_request"));
    assert_eq!(
        fault(&[("grant_type", "client_credentials")]),
        is(400, "unsupported_grant_type")
    );
    let refresh = ("grant_type", "refresh_token");
    assert_eq!(fault(&[refresh]), is(400, "invalid_client"));
    assert_eq!(
        fault(&[refresh, ("client_id", "x"), ("refresh_token", "y")]),
        is(400, "invalid_client")
    );
    assert_eq!(
        fault(&[refresh, ("client_id", WEB.0)]),
        is(400, "invalid_request")
    );
    assert_eq!(
        fault(&[refresh, ("client_id", WEB.0), ("refresh_token", "y")]),
        invalid_grant()
    );
    assert_eq!(
        fault(&[refresh, refresh, ("client_id", WEB.0)]),
        is(400, "invalid_request")
    );
    let code = ("grant_type", "authorization_code");
    assert_eq!(
        fault(&[code, ("client_id", WEB.0)]),
        is(400, "invalid_request")
    );
    assert_eq!(
        fault(&[code, ("client_id", WEB.0), ("code", "x")]),
        is(400, "invalid_request")
    );
    let json = Page::read(&send(
        h.live.at,
        "POST",
        "/token",
        &["Content-Type: application/json"],
        r#"{"grant_type":"refresh_token"}"#,
    ));
    assert_eq!(refused(&json), is(400, "invalid_request"));
    let much = "a".repeat(9000);
    assert_eq!(fault(&[("code", &much)]), is(413, "invalid_request"));
    assert_eq!(h.get("/token", &[]).status, 405);
    let none = Page::read(&send(h.live.at, "POST", "/token", &[], ""));
    assert_eq!(refused(&none), is(400, "invalid_request"));
}

// ─── 6. Refresh tokens ───

#[test]
fn an_old_refresh_token_ends_the_sign_in_after_thirty_seconds() {
    let h = Harness::new();
    let first = h.sign_in(WEB);
    let second = signed_in(&h.refresh(WEB, &first.refresh));
    age(&mut lock(&h.door.sign_ins), Duration::from_secs(31));
    assert_eq!(refused(&h.refresh(WEB, &first.refresh)), invalid_grant());
    assert_eq!(h.mcp(&second.access), 401, "someone has a copy");
    assert_eq!(refused(&h.refresh(WEB, &second.refresh)), invalid_grant());
    assert_eq!(sizes(&lock(&h.door.sign_ins)).1, 0);
}

#[test]
fn a_sign_in_ends_thirty_days_after_github_s_page_however_often_it_is_refreshed() {
    let h = Harness::new();
    let mut held = h.sign_in(WEB);
    h.github.set(|g| g.lasts = 40 * 24 * 60 * 60);
    let day = Duration::from_secs(24 * 60 * 60);
    age(&mut lock(&h.door.sign_ins), 29 * day);
    let next = h.refresh(WEB, &held.refresh);
    held = signed_in(&next);
    assert_eq!(h.mcp(&held.access), 200);
    age(&mut lock(&h.door.sign_ins), day);
    assert_eq!(h.mcp(&held.access), 401);
    assert_eq!(refused(&h.refresh(WEB, &held.refresh)), invalid_grant());
}

/// GitHub's token has less left than the door's next one, so a refresh asks GitHub first.
pub(super) fn needing_github(limits: Limits) -> (Harness, SignedIn) {
    let h = Harness::with(&[], limits);
    h.github.set(|g| g.lasts = 60);
    let first = h.sign_in(WEB);
    (h, first)
}

#[test]
fn two_refreshes_at_once_use_github_s_refresh_token_once() {
    let (h, first) = needing_github(Limits::DEFAULT);
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_millis(700)));
    let (one, two) = std::thread::scope(|scope| {
        let one = scope.spawn(|| h.refresh(WEB, &first.refresh));
        std::thread::sleep(Duration::from_millis(200));
        let two = h.refresh(WEB, &first.refresh);
        (one.join().unwrap_or_else(|_| panic!("died")), two)
    });
    assert_eq!(refused(&two), (503, "temporarily_unavailable".into()));
    let next = signed_in(&one);
    assert_eq!(h.mcp(&next.access), 200);
    assert_eq!(h.github.asked("grant_type=refresh_token"), 1);
    // The one told to try again gets what the other got.
    assert_eq!(
        signed_in(&h.refresh(WEB, &first.refresh)).access,
        next.access
    );
    assert_eq!(h.github.asked("grant_type=refresh_token"), 1);
    // Without GitHub: both are given the same pair.
    let h = Harness::new();
    let first = h.sign_in(WEB);
    let answers = std::thread::scope(|scope| {
        let both: Vec<_> = (0..2)
            .map(|_| scope.spawn(|| h.refresh(WEB, &first.refresh)))
            .collect();
        both.into_iter()
            .map(|t| t.join().unwrap_or_else(|_| panic!("died")))
            .collect::<Vec<_>>()
    });
    let given: Vec<String> = answers.iter().map(|p| signed_in(p).access).collect();
    assert_eq!(given[0], given[1]);
    assert_eq!(h.mcp(&given[0]), 200, "the sign-in lives");
}

#[test]
fn refreshes_of_one_sign_in_are_limited() {
    let h = Harness::new();
    let mut held = h.sign_in(WEB);
    for _ in 0..10 {
        held = signed_in(&h.refresh(WEB, &held.refresh));
    }
    let over = h.refresh(WEB, &held.refresh);
    assert_eq!(over.status, 429);
    assert!(!over.header("retry-after").is_empty());
    assert_eq!(h.mcp(&held.access), 200, "and nothing is used up");
}

// ─── 7. GitHub behaving badly ───

fn moods() -> [(Mood, u16); 5] {
    [
        (Mood::Slow(Duration::from_secs(3)), 503),
        (Mood::Down, 503),
        (Mood::Says("bad_verification_code"), 400),
        (Mood::TooMuch, 503),
        (Mood::Elsewhere, 503),
    ]
}

fn hasty() -> Limits {
    Limits {
        github_time: Duration::from_millis(800),
        ..Limits::DEFAULT
    }
}

#[test]
fn a_sign_in_that_github_will_not_finish_allows_nothing() {
    for (mood, status) in moods() {
        let h = Harness::with(&[], hasty());
        let going = h.allow(WEB);
        let path = h.at_github(&going.to_github);
        h.github.set(|g| g.mood = mood.clone());
        let started = Instant::now();
        let page = h.callback(&path, &going.cookie);
        assert!(started.elapsed() < Duration::from_secs(2), "{mood:?}");
        assert_eq!(page.status, status, "{mood:?}: {}", page.body);
        assert_eq!(page.header("location"), "", "{mood:?}");
        assert!(page.sign_in_cookie().is_some_and(|c| c.ends_with('=')));
        assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0), "{mood:?}");
        assert_eq!(h.github.asked("/elsewhere"), 0, "no redirect is followed");
    }
    let h = Harness::new();
    h.github.set(|g| g.mood = Mood::NoExpiry);
    let page = h.back_from_github(WEB);
    assert_eq!((page.status, page.header("location")), (403, ""));
    assert!(page.body.contains("Expire user authorization tokens"));
    assert!(h.printed().contains("Expire user authorization tokens"));
    assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0));
}

#[test]
fn a_refresh_github_does_not_answer_leaves_the_door_s_token_working() {
    for (mood, _) in moods() {
        let (h, first) = needing_github(hasty());
        h.github.set(|g| {
            g.mood = match mood {
                // At a refresh, only this one means the person is gone.
                Mood::Says(_) => Mood::Says("incorrect_client_credentials"),
                ref other => other.clone(),
            }
        });
        let answer = h.refresh(WEB, &first.refresh);
        assert_eq!(
            refused(&answer),
            (503, "temporarily_unavailable".into()),
            "{mood:?}"
        );
        assert_eq!(h.mcp(&first.access), 200, "{mood:?}");
        // The stand-in kept its refresh token unless it was slow and used it.
        if !matches!(mood, Mood::Slow(_)) {
            h.github.set(|g| g.mood = Mood::Well);
            let next = signed_in(&h.refresh(WEB, &first.refresh));
            assert_eq!(h.mcp(&next.access), 200, "{mood:?}");
        }
        assert_eq!(h.github.asked("/elsewhere"), 0);
    }
}

#[test]
fn when_github_says_the_person_is_gone_the_sign_in_ends() {
    for mood in [Mood::Says("bad_refresh_token"), Mood::NoExpiry] {
        let (h, first) = needing_github(Limits::DEFAULT);
        h.github.set(|g| g.mood = mood.clone());
        assert_eq!(refused(&h.refresh(WEB, &first.refresh)), invalid_grant());
        assert_eq!(h.mcp(&first.access), 401, "{mood:?}");
        assert_eq!(sizes(&lock(&h.door.sign_ins)).1, 0);
    }
}

#[test]
fn what_github_gives_is_kept_even_when_the_app_stops_waiting() {
    let (h, first) = needing_github(Limits::DEFAULT);
    h.github.set(|g| {
        g.mood = Mood::Slow(Duration::from_millis(500));
        g.lasts = 8 * 60 * 60;
    });
    let body = wire::with_query(
        "",
        &[
            ("grant_type", "refresh_token"),
            ("client_id", WEB.0),
            ("refresh_token", &first.refresh),
        ],
    );
    let body = &body[1..];
    let mut gone = TcpStream::connect(h.live.at).unwrap_or_else(|e| panic!("{e}"));
    write!(
        gone,
        "POST /token HTTP/1.1\r\nHost: door.example.com\r\nContent-Type: \
         application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap_or_else(|e| panic!("{e}"));
    std::thread::sleep(Duration::from_millis(200));
    drop(gone);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(h.mcp(&first.access), 200, "the door's tokens are unchanged");
    let next = signed_in(&h.refresh(WEB, &first.refresh));
    assert_eq!(h.mcp(&next.access), 200);
    assert_eq!(
        h.github.asked("grant_type=refresh_token"),
        1,
        "GitHub's new token was kept, so it was not asked again"
    );
}

#[test]
fn while_github_hangs_the_door_answers_others_and_only_so_many_wait() {
    let limits = Limits {
        github_at_once: 1,
        github_wait: Duration::from_millis(200),
        github_time: Duration::from_secs(4),
        ..Limits::DEFAULT
    };
    let h = Harness::with(&[], limits);
    let token = h.sign_in(WEB).access;
    let (one, two) = (h.allow(WEB), h.allow(WEB));
    let (first, second) = (h.at_github(&one.to_github), h.at_github(&two.to_github));
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_secs(2)));
    let asked = h.github.asked("access_token");
    std::thread::scope(|scope| {
        let hanging = scope.spawn(|| h.callback(&first, &one.cookie));
        std::thread::sleep(Duration::from_millis(200));
        let started = Instant::now();
        assert_eq!(h.get("/healthz", &[]).status, 200);
        assert_eq!(h.mcp(&token), 200);
        assert_eq!(h.get(&authorize_path(WEB, &[]), &[]).status, 200);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        // The one turn is taken: the next waits a short time, then is told to try later.
        let started = Instant::now();
        let page = h.callback(&second, &two.cookie);
        assert_eq!(page.status, 503);
        assert!(started.elapsed() < Duration::from_secs(1));
        let done = hanging.join().unwrap_or_else(|_| panic!("died"));
        assert_eq!(done.status, 303, "{}", done.body);
    });
    assert_eq!(h.github.asked("access_token"), asked + 1);
}

// ─── 8. Other secrets as access tokens ───

#[test]
fn nothing_but_an_access_token_opens_mcp() {
    let h = Harness::new();
    let consent = h.get(&authorize_path(WEB, &[]), &[]);
    let going = h.allow(WEB);
    let path = h.at_github(&going.to_github);
    let code = h.callback(&path, &going.cookie).sent("code");
    let held = signed_in(&h.swap(WEB, &code));
    assert_eq!(h.mcp(&held.access), 200);
    let (form, form_cookie) = (
        consent.form_value(),
        consent.cookie(FORM_COOKIE).unwrap_or_default(),
    );
    for (name, other) in [
        ("GitHub's access token", "ghu_2"),
        ("GitHub's refresh token", "ghr_2"),
        ("the door's refresh token", held.refresh.as_str()),
        ("the door's code", code.as_str()),
        ("the form", form.as_str()),
        ("the form's cookie", form_cookie.as_str()),
        ("the sign-in cookie", going.cookie.as_str()),
    ] {
        assert!(!other.is_empty(), "{name}");
        assert_eq!(h.mcp(other), 401, "{name}");
    }
    // And an access token is not a refresh token.
    assert_eq!(refused(&h.refresh(WEB, &held.access)), invalid_grant());
    assert_eq!(refused(&h.refresh(WEB, &going.cookie)), invalid_grant());
}

// ─── 9. Markup in parameters ───

#[test]
fn markup_in_a_parameter_never_reaches_a_page() {
    let h = Harness::new();
    let nasty = "\"'><script>alert(1)</script>";
    let mut pages = Vec::new();
    for name in [
        "response_type",
        "client_id",
        "redirect_uri",
        "code_challenge",
        "code_challenge_method",
        "state",
        "scope",
        "resource",
        "other",
    ] {
        pages.push((
            name,
            h.get(&authorize_path(WEB, &[(name, Some(nasty))]), &[]),
        ));
        let port = format!("http://localhost:{nasty}/callback");
        pages.push((
            name,
            h.get(&authorize_path(CODE, &[("redirect_uri", Some(&port))]), &[]),
        ));
    }
    let consent = h.get(&authorize_path(WEB, &[]), &[]);
    pages.push(("action", h.press(&consent, nasty, &[])));
    let cookie = format!("Cookie: {FORM_COOKIE}={nasty}");
    pages.push(("form cookie", h.get(&authorize_path(WEB, &[]), &[&cookie])));
    pages.push((
        "form",
        h.submit(
            "/authorize",
            &[&cookie, &format!("Origin: {DOOR}")],
            &[("form", nasty), ("action", "allow")],
        ),
    ));
    let going = h.allow(WEB);
    let state = param(&going.to_github, "state");
    for query in [
        vec![("code", nasty), ("state", nasty)],
        vec![("error", nasty), ("state", &state)],
        vec![("code", nasty), ("state", &state)],
        vec![("error_description", nasty), ("state", &state)],
    ] {
        let path = wire::with_query("/callback", &query);
        pages.push(("callback", h.callback(&path, &going.cookie)));
    }
    pages.push(("cookie", h.callback("/callback?code=x&state=y", nasty)));
    for (name, page) in pages {
        assert!(!page.body.contains("<script"), "{name}: {}", page.body);
        assert!(!page.body.contains("alert(1)"), "{name}: {}", page.body);
        for value in page.head.lines() {
            assert!(!value.contains("<script"), "{name}: {value}");
        }
    }
}

// ─── 10. A crowd ───

#[test]
fn thousands_of_strangers_pressing_allow_keep_nothing_and_the_owner_signs_in() {
    let h = Harness::with(&[("AGENT_TALE_DOOR_PROXIES", "1")], Limits::DEFAULT);
    let origin = format!("Origin: {DOOR}");
    for i in 0..5000u32 {
        let from = format!(
            "X-Forwarded-For: 10.{}.{}.{}",
            i >> 16,
            (i >> 8) & 255,
            i & 255
        );
        let consent = h.get(&authorize_path(WEB, &[]), &[&from]);
        assert_eq!(consent.status, 200, "stranger {i}");
        let cookie = format!(
            "Cookie: {FORM_COOKIE}={}",
            consent.cookie(FORM_COOKIE).unwrap_or_default()
        );
        let allowed = h.submit(
            "/authorize",
            &[&cookie, &origin, &from],
            &[("form", &consent.form_value()), ("action", "allow")],
        );
        assert_eq!(allowed.status, 303, "stranger {i}");
    }
    assert_eq!(sizes(&lock(&h.door.sign_ins)), (0, 0, 0, 0));
    let counted = lock(&h.door.pages.state).per.len();
    assert!(counted <= Limits::DEFAULT.addresses_counted, "{counted}");
    assert_eq!(h.github.asked("/"), 0);
    // The table of addresses is full, and the owner's is new: it still passes.
    let token = {
        let owner = "X-Forwarded-For: 192.0.2.7";
        let consent = h.get(&authorize_path(WEB, &[]), &[owner]);
        let allowed = h.press(&consent, "allow", &[owner]);
        let path = h.at_github(allowed.header("location"));
        let cookie = allowed.sign_in_cookie().unwrap_or_default();
        let back = h.get(&path, &[&format!("Cookie: {cookie}"), owner]);
        let body = wire::with_query(
            "",
            &[
                ("grant_type", "authorization_code"),
                ("client_id", WEB.0),
                ("redirect_uri", WEB.1),
                ("code_verifier", VERIFIER),
                ("code", &back.sent("code")),
            ],
        );
        signed_in(&Page::read(&send(
            h.live.at,
            "POST",
            "/token",
            &["Content-Type: application/x-www-form-urlencoded", owner],
            &body[1..],
        )))
        .access
    };
    let answer = post(
        h.live.at,
        &token,
        &["X-Forwarded-For: 192.0.2.7"],
        INITIALIZE,
    );
    assert_eq!(Page::read(&answer).status, 200);
}

#[test]
fn a_flood_of_parameters_is_refused_before_it_is_gone_through() {
    let h = Harness::new();
    let many: String = (0..2000).map(|i| format!("&p{i}")).collect();
    let started = Instant::now();
    let page = h.get(&format!("{}{many}", authorize_path(WEB, &[])), &[]);
    assert_eq!((page.status, page.header("location")), (400, ""));
    assert!(started.elapsed() < Duration::from_secs(1));
}

// ─── Counts and ranges ───

#[test]
fn the_sign_in_paths_have_counts_of_their_own() {
    let h = Harness::with(
        &[],
        Limits {
            per_address_per_minute: 2,
            pages_per_minute: 3,
            tokens_per_minute: 2,
            ..Limits::DEFAULT
        },
    );
    let consent = || h.get(&authorize_path(WEB, &[]), &[]).status;
    assert_eq!(
        [consent(), consent(), consent(), consent()],
        [200, 200, 200, 429]
    );
    assert_eq!(
        h.get("/.well-known/oauth-authorization-server", &[]).status,
        429
    );
    let token = || h.refresh(WEB, "x").status;
    assert_eq!([token(), token()], [400, 400]);
    let over = h.refresh(WEB, "x");
    assert_eq!(refused(&over), (429, "invalid_request".into()));
    let elsewhere = h.submit("/token", &["Origin: https://evil.example"], &[]);
    assert_eq!(elsewhere.status, 403);
    assert_eq!(elsewhere.header("cache-control"), "no-store");
    // A return from GitHub that is refused for its address has matched nothing: no cookie is
    // touched.
    let page = h.get("/callback", &[]);
    assert_eq!(page.status, 429);
    assert_eq!(page.sign_in_cookie(), None);
    // None of that touched /healthz's or /mcp's.
    assert_eq!(h.get("/healthz", &[]).status, 200);
    assert_eq!(h.mcp("x"), 401);
    assert_eq!(h.get("/healthz", &[]).status, 429);
}

#[test]
fn returns_that_cost_a_call_to_github_are_limited() {
    let h = Harness::with(
        &[],
        Limits {
            callbacks_per_address: 2,
            ..Limits::DEFAULT
        },
    );
    let back = || h.back_from_github(WEB).status;
    assert_eq!([back(), back()], [303, 303]);
    // Refused after its `state` matched: it has had its use.
    let over = h.back_from_github(WEB);
    assert_eq!(over.status, 429);
    assert!(over.sign_in_cookie().is_some_and(|c| c.ends_with('=')));
    assert_eq!(h.github.asked("access_token"), 2);
}

#[test]
fn token_answers_only_the_allowed_ranges_and_the_pages_answer_anyone() {
    // 127.0.0.1 is outside these ranges.
    let h = Harness::with(&[("AGENT_TALE_DOOR_ALLOW", "10.0.0.0/8")], Limits::DEFAULT);
    let back = h.back_from_github(WEB);
    assert_eq!(back.status, 303, "a person's browser can be anywhere");
    let answer = h.swap(WEB, &back.sent("code"));
    assert_eq!(refused(&answer), (403, "invalid_request".into()));
    assert_eq!(sizes(&lock(&h.door.sign_ins)).1, 0);
    assert_eq!(
        h.get("/.well-known/oauth-authorization-server", &[]).status,
        200
    );
}

// ─── What is never written down ───

#[test]
fn nothing_secret_is_printed_or_shown_during_good_and_bad_sign_ins() {
    let h = Harness::new();
    h.github.set(|g| g.lasts = 60);
    let consent = h.get(&authorize_path(WEB, &[]), &[]);
    let allowed = h.press(&consent, "allow", &[]);
    let to_github = allowed.header("location").to_owned();
    let cookie = allowed.sign_in_cookie().unwrap_or_default();
    let path = h.at_github(&to_github);
    let back = h.callback(&path, &cookie);
    let code = back.sent("code");
    let first = signed_in(&h.swap(WEB, &code));
    let second = signed_in(&h.refresh(WEB, &first.refresh));
    h.mcp(&second.access);
    let mut shown = vec![consent.body.clone()];
    // The bad ways.
    shown.push(h.callback(&path, &cookie).body);
    shown.push(h.swap(WEB, &code).body);
    shown.push(h.refresh(WEB, &first.refresh).body);
    h.github.set(|g| g.number = 999);
    shown.push(h.back_from_github(CODE).body);
    h.github.set(|g| {
        g.number = 1;
        g.mood = Mood::Says("an-error-nobody-named-XYZZY");
    });
    shown.push(h.back_from_github(WEB).body);
    h.github.set(|g| g.mood = Mood::Down);
    shown.push(h.back_from_github(WEB).body);

    let github_code = param(&path, "code");
    let secrets = [
        "made-up-secret-77",
        "ann-gh",
        "bo-gh",
        APP_STATE,
        VERIFIER,
        &param(&to_github, "state"),
        &param(&to_github, "code_challenge"),
        &cookie,
        &consent.cookie(FORM_COOKIE).unwrap_or_default(),
        &github_code,
        &code,
        &first.access,
        &first.refresh,
        &second.access,
        &second.refresh,
        "ghu_",
        "ghr_",
        "XYZZY",
    ];
    let printed = h.printed();
    for secret in secrets {
        assert!(!secret.is_empty());
        assert!(!printed.contains(secret), "printed: {secret}\n{printed}");
    }
    assert!(!printed.contains('?'), "a query: {printed}");
    for body in &shown {
        for secret in secrets {
            // The consent page is the one place the form is; it holds none of these in clear.
            assert!(!body.contains(secret), "shown: {secret}\n{body}");
        }
    }
    // What is written says what happened.
    for said in [
        "a listed account signed in",
        "an account that is not on the list was refused",
        "GitHub did not accept the code (an error)",
        "GitHub did not answer",
        "GET /callback 303",
        "POST /token 200",
    ] {
        assert!(printed.contains(said), "{said}\n{printed}");
    }
    let debugged = format!("{:?} {:?}", lock(&h.door.sign_ins), h.door.settings);
    for secret in [
        &first.access,
        &second.access,
        &code,
        "ghu_",
        "ghr_",
        "ann-gh",
        "bo-gh",
        "made-up-secret-77",
    ] {
        assert!(!debugged.contains(secret), "{secret}");
    }
}

// ─── The review of 22 Dec ───

/// A browser's cookies: what a page sets, it sends back.
#[derive(Default)]
struct Jar(Vec<(String, String)>);

impl Jar {
    fn take(&mut self, page: &Page) {
        for cookie in page.headers("set-cookie") {
            let (name, rest) = cookie.split_once('=').unwrap_or((cookie, ""));
            let value = rest.split(';').next().unwrap_or("");
            self.0.retain(|(n, _)| n != name);
            if !value.is_empty() {
                self.0.push((name.to_owned(), value.to_owned()));
            }
        }
    }

    fn header(&self) -> String {
        let all: Vec<String> = self.0.iter().map(|(n, v)| format!("{n}={v}")).collect();
        format!("Cookie: {}", all.join("; "))
    }

    fn sign_in_cookies(&self) -> usize {
        self.0
            .iter()
            .filter(|(n, _)| n.starts_with(SIGN_IN_COOKIE))
            .count()
    }
}

/// What a real browser sends besides, so that a test of the headers' size is an honest one.
fn browser_headers() -> String {
    format!("User-Agent: {}", "a".repeat(1500))
}

impl Harness {
    fn visit(&self, jar: &mut Jar, path: &str) -> Page {
        let page = self.get(path, &[&jar.header(), &browser_headers()]);
        jar.take(&page);
        page
    }

    /// Press Allow on this consent page, with this browser's cookies.
    fn allow_in(&self, jar: &mut Jar, consent: &Page) -> Page {
        let page = self.submit(
            "/authorize",
            &[
                &jar.header(),
                &format!("Origin: {DOOR}"),
                &browser_headers(),
            ],
            &[("form", &consent.form_value()), ("action", "allow")],
        );
        jar.take(&page);
        page
    }

    /// A consent page, Allow, and GitHub's page: the path GitHub sends this browser back to.
    fn start_in(&self, jar: &mut Jar, path: &str) -> String {
        let consent = self.visit(jar, path);
        assert_eq!(consent.status, 200, "{}", consent.head);
        let allowed = self.allow_in(jar, &consent);
        assert_eq!(allowed.status, 303, "{}", allowed.head);
        self.at_github(allowed.header("location"))
    }
}

#[test]
fn however_the_address_is_spelt_in_the_settings_its_usual_form_is_answered() {
    for url in [
        "https://Door.Example.com/mcp",
        "https://door.example.com:443/mcp",
    ] {
        let h = Harness::with(&[("AGENT_TALE_DOOR_URL", url)], Limits::DEFAULT);
        let asked =
            |resource: &str| h.get(&authorize_path(WEB, &[("resource", Some(resource))]), &[]);
        for spelt in [
            "https://door.example.com/mcp",
            "https://DOOR.Example.com/mcp",
            "HTTPS://door.example.com:443/mcp",
        ] {
            let page = asked(spelt);
            assert_eq!(page.status, 200, "{url} {spelt}: {}", page.head);
        }
        for other in [
            "https://door.example.com/mcp/",
            "https://door.example.com/MCP",
            "https://door.example.com:8443/mcp",
            "http://door.example.com/mcp",
            "https://door.example.com.evil.example/mcp",
            "https://x@door.example.com/mcp",
        ] {
            assert_eq!(
                asked(other).sent("error"),
                "invalid_target",
                "{url} {other}"
            );
        }
        let meta = h.get("/.well-known/oauth-protected-resource/mcp", &[]);
        assert_eq!(meta.json()["resource"], format!("{DOOR}/mcp"), "{url}");
    }
}

#[test]
fn a_second_consent_page_does_not_undo_the_first() {
    for order in [[0, 1], [1, 0]] {
        let h = Harness::new();
        let mut jar = Jar::default();
        let first = h.visit(&mut jar, &authorize_path(WEB, &[]));
        let second = h.visit(&mut jar, &authorize_path(CODE, &[]));
        let back: Vec<String> = [&first, &second]
            .iter()
            .map(|consent| {
                let allowed = h.allow_in(&mut jar, consent);
                h.at_github(allowed.header("location"))
            })
            .collect();
        // Another site sends this browser to `/callback`: it cancels nothing.
        for stray in [
            "/callback",
            "/callback?code=x&state=other",
            "/callback?error=access_denied&state=",
        ] {
            assert_eq!(h.visit(&mut jar, stray).status, 400, "{stray}");
        }
        let answers: Vec<u16> = order
            .iter()
            .map(|&i| h.visit(&mut jar, &back[i]).status)
            .collect();
        assert_eq!(answers, [303, 303], "{order:?}");
        assert_eq!(jar.sign_in_cookies(), 0, "each is cleared once used");
    }
}

#[test]
fn a_third_sign_in_drops_the_oldest_and_the_headers_still_fit() {
    let h = Harness::new();
    let mut jar = Jar::default();
    // The longest `state` there is, of the letters that grow most on the way into a cookie.
    let longest = "\"".repeat(1024);
    let path = authorize_path(WEB, &[("state", Some(&longest))]);
    let back: Vec<String> = (0..3).map(|_| h.start_in(&mut jar, &path)).collect();
    assert_eq!(jar.sign_in_cookies(), 2);
    let oldest = h.visit(&mut jar, &back[0]);
    assert_eq!(oldest.status, 400, "{}", oldest.head);
    for path in &back[1..] {
        let page = h.visit(&mut jar, path);
        assert_eq!(page.status, 303, "{}", page.head);
        assert_eq!(page.sent("state"), longest);
    }
}

#[test]
fn one_ipv6_network_is_counted_as_one_however_many_addresses_it_uses() {
    let h = Harness::with(&[("AGENT_TALE_DOOR_PROXIES", "1")], Limits::DEFAULT);
    let page = |from: &str| {
        let from = format!("X-Forwarded-For: {from}");
        h.get(&authorize_path(WEB, &[]), &[&from]).status
    };
    let answered = (0..300)
        .filter(|n| page(&format!("2001:db8:1:2::{n:x}")) == 200)
        .count();
    assert_eq!(answered, 60);
    assert_eq!(page("2001:db8:1:2:ffff:ffff:ffff:ffff"), 429);
    assert_eq!(page("2001:db8:1:3::1"), 200, "the next network over");
    // An IPv4 address written as IPv6 is that IPv4 address, not one of a crowd in `::/64`.
    let answered = (0..61).filter(|_| page("::ffff:192.0.2.1") == 200).count();
    assert_eq!(answered, 60);
    assert_eq!(page("192.0.2.1"), 429);
    assert_eq!(page("::ffff:192.0.2.2"), 200);
    // The other counts too.
    for (path, most) in [("/healthz", 60), ("/mcp", 60)] {
        let answered = (0..80)
            .filter(|n| {
                let from = format!("X-Forwarded-For: 2001:db8:9:9::{n:x}");
                h.get(path, &[&from]).status != 429
            })
            .count();
        // `/healthz` and `/mcp` share one count.
        assert!(answered <= most, "{path}: {answered}");
    }
}

#[test]
fn one_ipv6_network_cannot_fill_the_returns_from_github() {
    let h = Harness::with(&[("AGENT_TALE_DOOR_PROXIES", "1")], Limits::DEFAULT);
    let back = |from: &str| {
        let from = format!("X-Forwarded-For: {from}");
        let consent = h.get(&authorize_path(WEB, &[]), &[&from]);
        let allowed = h.press(&consent, "allow", &[&from]);
        let cookies: Vec<String> = allowed
            .headers("set-cookie")
            .map(|c| c.split(';').next().unwrap_or("").to_owned())
            .collect();
        let path = h.at_github(allowed.header("location"));
        h.get(&path, &[&format!("Cookie: {}", cookies.join("; ")), &from])
            .status
    };
    // A stranger on one connection, a new address each time, and too few pages to be held back
    // there.
    h.github.set(|g| g.number = 999);
    let asked = (0..15)
        .filter(|n| back(&format!("2001:db8:1:2::{n:x}")) == 403)
        .count();
    assert_eq!(asked, 10);
    h.github.set(|g| g.number = 1);
    assert_eq!(back("203.0.113.7"), 303, "the owner gets in");
}

#[test]
fn the_refresh_token_just_replaced_gets_the_same_pair_again() {
    let h = Harness::new();
    let first = h.sign_in(WEB);
    let second = signed_in(&h.refresh(WEB, &first.refresh));
    // That answer was lost on the way, so the app asks again with what it has.
    let answer = h.refresh(WEB, &first.refresh);
    let again = signed_in(&answer);
    assert_eq!(again.access, second.access);
    assert!(
        answer.json()["expires_in"]
            .as_u64()
            .is_some_and(|s| s > 3500 && s <= 3600)
    );
    assert_eq!(h.mcp(&second.access), 200);
    assert_eq!(refused(&h.refresh(CODE, &first.refresh)), invalid_grant());
    assert_eq!(
        h.mcp(&second.access),
        200,
        "another app's name: only refused"
    );
    // Nothing moved on: what the second answer gave works as the first's would.
    let third = signed_in(&h.refresh(WEB, &again.refresh));
    assert_ne!(third.access, second.access);
    assert_eq!(
        signed_in(&h.refresh(WEB, &second.refresh)).access,
        third.access
    );
    // Two turns old is a copy.
    assert_eq!(refused(&h.refresh(WEB, &first.refresh)), invalid_grant());
    assert_eq!(h.mcp(&third.access), 401);
}

/// The door as a process of its own, for the test below: the program's own serving and stopping,
/// with a stand-in for GitHub. Run as a test by itself it does nothing.
#[test]
fn the_door_as_a_process() {
    let Ok(github) = std::env::var(CHILD) else {
        return;
    };
    let mut settings = settings(&[]);
    settings.port = 0;
    let client = GitHub::stand_in(&github, Limits::DEFAULT.github_at_once);
    let code = super::serve(settings, client, Log::standard_error());
    std::process::exit(code.into());
}

const CHILD: &str = "AGENT_TALE_TEST_DOOR_GITHUB";

/// Stops the child if the test fails before it has.
struct Stopped(std::process::Child);

impl Drop for Stopped {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
#[test]
fn it_stops_within_five_seconds_while_github_hangs() {
    use std::process::{Command, Stdio};
    let github = StandIn::start();
    github.set(|g| g.mood = Mood::Slow(Duration::from_secs(30)));
    let program = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    let child = Command::new(program)
        .args([
            "--exact",
            "remote::signin_tests::the_door_as_a_process",
            "--nocapture",
        ])
        .env(CHILD, format!("http://{}", github.at))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let mut child = Stopped(child);
    let mut lines = BufReader::new(child.0.stderr.take().unwrap_or_else(|| panic!("none")));
    let mut first = String::new();
    lines
        .read_line(&mut first)
        .unwrap_or_else(|e| panic!("{e}"));
    let at: SocketAddr = between(&first, "http://", ",")
        .parse()
        .unwrap_or_else(|e| panic!("{e}: {first:?}"));
    // What it says after that is read, so that it is never stuck saying it.
    std::thread::spawn(move || std::io::copy(&mut lines, &mut std::io::sink()));

    // As far as the return from GitHub, which the door then waits on.
    let consent = Page::read(&send(at, "GET", &authorize_path(WEB, &[]), &[], ""));
    let form_cookie = consent.cookie(FORM_COOKIE).unwrap_or_default();
    let body = wire::with_query("", &[("form", &consent.form_value()), ("action", "allow")]);
    let allowed = Page::read(&send(
        at,
        "POST",
        "/authorize",
        &[
            "Content-Type: application/x-www-form-urlencoded",
            &format!("Origin: {DOOR}"),
            &format!("Cookie: {FORM_COOKIE}={form_cookie}"),
        ],
        &body[1..],
    ));
    let cookie = allowed
        .header("set-cookie")
        .split(';')
        .next()
        .unwrap_or("")
        .to_owned();
    let to_github = allowed.header("location").to_owned();
    let asked = to_github
        .strip_prefix(&format!("http://{}", github.at))
        .unwrap_or_else(|| panic!("{}", allowed.head));
    let back = Page::read(&send(github.at, "GET", asked, &[], ""));
    let path = back
        .header("location")
        .strip_prefix(DOOR)
        .unwrap_or_else(|| panic!("{}", back.head))
        .to_owned();
    std::thread::spawn(move || send(at, "GET", &path, &[&format!("Cookie: {cookie}")], ""));
    let waiting = Instant::now();
    while github.asked("access_token") == 0 {
        assert!(waiting.elapsed() < Duration::from_secs(5), "never asked");
        std::thread::sleep(Duration::from_millis(20));
    }

    let asked_to_stop = Instant::now();
    Command::new("kill")
        .arg("-TERM")
        .arg(child.0.id().to_string())
        .status()
        .unwrap_or_else(|e| panic!("{e}"));
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap_or_else(|e| panic!("{e}")) {
            break status;
        }
        assert!(
            asked_to_stop.elapsed() < Duration::from_secs(20),
            "did not stop"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    let took = asked_to_stop.elapsed();
    assert_eq!(status.code(), Some(0));
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn token_refuses_another_resource() {
    let h = Harness::new();
    let with = |form: &[(&str, &str)], resource: Option<&str>| {
        let mut form = form.to_vec();
        if let Some(resource) = resource {
            form.push(("resource", resource));
        }
        h.token(&form)
    };
    let swap = |code: &str, resource| {
        with(
            &[
                ("grant_type", "authorization_code"),
                ("client_id", WEB.0),
                ("redirect_uri", WEB.1),
                ("code_verifier", VERIFIER),
                ("code", code),
            ],
            resource,
        )
    };
    let code = h.code(WEB);
    assert_eq!(
        refused(&swap(&code, Some("https://other.example/mcp"))),
        (400, "invalid_target".into())
    );
    assert_eq!(refused(&swap(&code, None)), invalid_grant(), "used up");
    assert_eq!(sizes(&lock(&h.door.sign_ins)).1, 0, "nothing was made");
    let held = signed_in(&swap(
        &h.code(WEB),
        Some("https://DOOR.example.com:443/mcp"),
    ));
    let refresh = |token: &str, resource| {
        with(
            &[
                ("grant_type", "refresh_token"),
                ("client_id", WEB.0),
                ("refresh_token", token),
            ],
            resource,
        )
    };
    assert_eq!(
        refused(&refresh(
            &held.refresh,
            Some("https://door.example.com/other")
        )),
        (400, "invalid_target".into())
    );
    signed_in(&refresh(
        &held.refresh,
        Some("https://door.example.com/mcp"),
    ));
    signed_in(&swap(&h.code(WEB), None));
}

#[test]
fn a_token_that_was_sent_and_is_no_good_is_called_invalid() {
    let h = Harness::new();
    let challenge = |headers: &[&str]| {
        let page = h.get("/mcp", headers);
        assert_eq!(page.status, 401);
        page.header("www-authenticate").to_owned()
    };
    let metadata = format!("{DOOR}/.well-known/oauth-protected-resource/mcp");
    let none = format!("Bearer resource_metadata=\"{metadata}\"");
    let wrong = format!("{none}, error=\"invalid_token\"");
    assert_eq!(challenge(&[]), none);
    assert_eq!(challenge(&["Authorization: Basic abc"]), none);
    assert_eq!(challenge(&["Authorization: Bearer wrong"]), wrong);
    let held = h.sign_in(WEB);
    age(&mut lock(&h.door.sign_ins), Duration::from_secs(3601));
    let ended = format!("Authorization: Bearer {}", held.access);
    assert_eq!(challenge(&[&ended]), wrong);
}

#[test]
fn a_code_nobody_swaps_is_forgotten_with_its_github_tokens() {
    let h = Harness::new();
    let _ = h.code(WEB);
    assert_eq!(sizes(&lock(&h.door.sign_ins)).0, 1);
    age(&mut lock(&h.door.sign_ins), Duration::from_secs(61));
    // Nothing is asked of the door.
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(sizes(&lock(&h.door.sign_ins)).0, 0);
}

#[test]
fn github_s_token_is_counted_from_before_the_door_asked_for_it() {
    let h = Harness::new();
    let going = h.allow(WEB);
    let path = h.at_github(&going.to_github);
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_millis(1500)));
    let before = Instant::now();
    assert_eq!(h.callback(&path, &going.cookie).status, 303);
    let ends = github_ends(&lock(&h.door.sign_ins));
    let latest = before + Duration::from_secs(8 * 60 * 60) + Duration::from_millis(500);
    assert_eq!(ends.len(), 1);
    assert!(ends[0] <= latest, "{:?} too late", ends[0] - latest);
}
