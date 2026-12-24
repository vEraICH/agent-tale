//! The remote door (rust-07b, rust-07c, rust-07d1), run as the program: its paths, sign-in that cannot be
//! got past, its limits, who is calling, what it writes down, and how it stops. Each test starts
//! its own door on a port the system picks, so its counters are its own. The whole way through
//! sign-in needs a stand-in for GitHub, so it is tested inside the program
//! (`src/remote/signin_tests.rs`); no setting changes GitHub's address.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const URL: &str = "https://door.example.com/mcp";
/// The secret every door here is given, to look for in what it prints.
const SECRET: &str = "made-up-secret-hunter2";
/// The other settings it cannot start without.
const SIGN_IN: [(&str, &str); 4] = [
    ("AGENT_TALE_DOOR_REPO", "ann-gh/private-journal"),
    ("AGENT_TALE_DOOR_GITHUB_CLIENT_ID", "Iv1.made-up"),
    ("AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET", SECRET),
    ("AGENT_TALE_DOOR_ACCOUNTS", "ann-gh:12345=ann,assistant"),
];

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_agent-tale-mcp"))
}

trait ToItsEnd {
    /// Run the program to its end, which must come: a door that should have stopped and has not
    /// is killed, so that no test waits on it for ever.
    fn to_its_end(&mut self) -> Output;
}

impl ToItsEnd for Command {
    fn to_its_end(&mut self) -> Output {
        let mut child = self
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        let by = Instant::now() + Duration::from_secs(60);
        // What it says is short, well within what a pipe holds, so it cannot wait on us.
        while child.try_wait().unwrap_or_else(|e| panic!("{e}")).is_none() {
            if Instant::now() > by {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the program did not stop");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
    }
}

/// A folder of a door's own, under the build's.
fn a_folder() -> std::path::PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("door-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
    folder
}

/// The program with every setting the remote door needs.
fn configured() -> Command {
    let mut command = program();
    command
        .env("AGENT_TALE_DOOR_URL", URL)
        .env("AGENT_TALE_DOOR_COPY", a_folder())
        .envs(SIGN_IN);
    command
}

/// A remote door, and what it writes to standard error.
struct Remote {
    child: Child,
    at: String,
    lines: Receiver<String>,
    said: Vec<String>,
}

impl Remote {
    fn start(env: &[(&str, &str)]) -> Self {
        let mut command = configured();
        command
            .arg("--remote")
            .env("PORT", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in env {
            command.env(k, v);
        }
        let mut child = command.spawn().unwrap_or_else(|e| panic!("{e}"));
        let stderr = child.stderr.take().unwrap_or_else(|| panic!("no stderr"));
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        // Made before anything can fail, so that a failing test still stops its door.
        let mut remote = Self {
            child,
            at: String::new(),
            lines,
            said: Vec::new(),
        };
        let first = remote
            .lines
            .recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|e| panic!("no first line: {e}"));
        assert!(
            first.contains("Sign-in is required: GitHub says who a person is"),
            "{first}"
        );
        remote.at = first
            .split("http://")
            .nth(1)
            .and_then(|r| r.split(',').next())
            .unwrap_or_else(|| panic!("no address in {first:?}"))
            .to_owned();
        remote.said.push(first);
        remote
    }

    /// Send these bytes as one request; the whole answer, as text.
    fn raw(&self, request: &str) -> String {
        let mut stream = TcpStream::connect(&self.at).unwrap_or_else(|e| panic!("{e}"));
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap_or_else(|e| panic!("{e}"));
        stream
            .write_all(request.as_bytes())
            .unwrap_or_else(|e| panic!("{e}"));
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        String::from_utf8_lossy(&answer).into_owned()
    }

    /// One request with these headers and no body.
    fn ask(&self, method: &str, path: &str, headers: &[&str]) -> String {
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            self.at
        );
        for h in headers {
            request.push_str(h);
            request.push_str("\r\n");
        }
        request.push_str("\r\n");
        self.raw(&request)
    }

    /// The status code of an answer.
    fn status(&self, method: &str, path: &str, headers: &[&str]) -> u16 {
        code(&self.ask(method, path, headers))
    }

    /// Everything it has written to standard error so far.
    fn log(&mut self) -> String {
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(300)) {
            self.said.push(line);
        }
        self.said.join("\n")
    }

    /// Ask it to stop as a host does (SIGTERM); its exit code and all it said.
    fn stop(mut self) -> (i32, String) {
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(self.child.id().to_string())
            .status();
        let status = self.child.wait().unwrap_or_else(|e| panic!("{e}"));
        let log = self.log();
        (status.code().unwrap_or(-1), log)
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn code(answer: &str) -> u16 {
    answer
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

fn header<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
    answer
        .split("\r\n\r\n")
        .next()?
        .lines()
        .find_map(|l| {
            l.split_once(':')
                .filter(|(k, _)| k.eq_ignore_ascii_case(name))
        })
        .map(|(_, v)| v.trim())
}

fn body(answer: &str) -> &str {
    answer.split_once("\r\n\r\n").map_or("", |(_, b)| b)
}

// ─── Its paths ───

#[test]
fn these_paths_and_nothing_else() {
    let mut r = Remote::start(&[]);
    assert!(
        r.at.starts_with("127.0.0.1:"),
        "localhost unless asked: {}",
        r.at
    );
    let health = r.ask("GET", "/healthz", &[]);
    assert_eq!(code(&health), 200);
    assert_eq!(body(&health), "ok\n", "a few bytes, nothing about the door");
    for path in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let answer = r.ask("GET", path, &[]);
        assert_eq!(code(&answer), 200, "{path}");
        assert_eq!(header(&answer, "content-type"), Some("application/json"));
        let meta: serde_json::Value =
            serde_json::from_str(body(&answer)).unwrap_or_else(|e| panic!("{e}: {answer}"));
        assert_eq!(meta["resource"], URL, "the public address, exactly");
        assert_eq!(
            meta["authorization_servers"],
            serde_json::json!(["https://door.example.com"])
        );
    }
    // The MCP endpoint, with no token: 401 and where the metadata is.
    let answer = r.ask(
        "POST",
        "/mcp",
        &["Content-Type: application/json", "Content-Length: 0"],
    );
    assert_eq!(code(&answer), 401);
    assert_eq!(
        header(&answer, "www-authenticate"),
        Some(
            "Bearer resource_metadata=\"https://door.example.com/.well-known/oauth-protected-resource/mcp\""
        )
    );
    let answer = r.ask("GET", "/.well-known/oauth-authorization-server", &[]);
    assert_eq!(code(&answer), 200);
    assert!(body(&answer).contains(r#""issuer":"https://door.example.com""#));
    // The sign-in paths, asked with nothing, allow nothing.
    for (method, path, want) in [
        ("GET", "/authorize", 400),
        ("GET", "/callback", 400),
        ("PUT", "/authorize", 405),
        ("POST", "/callback", 405),
        ("GET", "/token", 405),
    ] {
        assert_eq!(r.status(method, path, &[]), want, "{method} {path}");
    }
    // Every other path and method.
    for (method, path, want) in [
        ("POST", "/healthz", 405),
        ("DELETE", "/healthz", 405),
        ("POST", "/.well-known/oauth-protected-resource", 405),
        ("GET", "/", 404),
        ("GET", "/tales", 404),
        ("GET", "/.well-known/openid-configuration", 404),
        ("GET", "/register", 404),
        ("GET", "/authorize/", 404),
        ("GET", "/healthz/", 404),
    ] {
        let answer = r.ask(method, path, &[]);
        assert_eq!(code(&answer), want, "{method} {path}");
        assert!(
            body(&answer).len() < 8,
            "{method} {path}: no body worth reading"
        );
    }
    let log = r.log();
    assert!(log.contains("agent-tale-mcp: GET /healthz 200"), "{log}");
    assert!(log.contains("agent-tale-mcp: POST /mcp 401"), "{log}");
}

// ─── Sign-in cannot be switched off or got past ───

#[test]
fn every_way_past_sign_in_gets_401_or_nothing() {
    let r = Remote::start(&[]);
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
    let json = |extra: &[&str]| {
        let mut h = vec![
            "Content-Type: application/json".to_owned(),
            "Accept: application/json, text/event-stream".to_owned(),
            format!("Content-Length: {}", initialize.len()),
        ];
        h.extend(extra.iter().map(|s| (*s).to_owned()));
        h
    };
    let post = |path: &str, extra: &[&str]| {
        let mut request = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            r.at
        );
        for h in json(extra) {
            request.push_str(&h);
            request.push_str("\r\n");
        }
        request.push_str("\r\n");
        request.push_str(initialize);
        r.raw(&request)
    };
    // Tokens of every shape, and the places a token is not read from.
    for extra in [
        vec![],
        vec!["Authorization: Bearer x"],
        vec!["Authorization: bearer x"],
        vec!["Authorization: Bearer "],
        vec!["Authorization: Basic dXNlcjpwYXNz"],
        vec!["Authorization: Bearer x", "Authorization: Bearer y"],
        vec!["Authorization: Bearer ghp_0123456789abcdefghijklmnopqrstuvwxyz0123"],
        // The shape of the door's own tokens, and the things the owner knows.
        vec!["Authorization: Bearer AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"],
        vec!["Authorization: Bearer made-up-secret-hunter2"],
        vec!["Authorization: Bearer 12345"],
        vec!["Cookie: token=x; session=admin"],
        vec!["X-Forwarded-User: owner", "X-Auth-Request-User: owner"],
        vec!["X-Agent-Tale-Sign-In: off"],
        vec!["Mcp-Session-Id: 00000000-0000-0000-0000-000000000000"],
    ] {
        let answer = post("/mcp", &extra);
        assert_eq!(code(&answer), 401, "{extra:?}: {answer}");
        assert!(
            !body(&answer).contains("jsonrpc"),
            "{extra:?}: an MCP answer"
        );
    }
    for path in ["/mcp?access_token=x", "/mcp?token=x&sign_in=off"] {
        assert_eq!(code(&post(path, &[])), 401, "{path}");
    }
    // Other ways to name the path reach nothing.
    for path in [
        "/mcp/",
        "/MCP",
        "//mcp",
        "/./mcp",
        "/mcp%2F",
        "/%6dcp",
        "/mcp/../mcp",
        "/mcp;x",
    ] {
        let c = code(&post(path, &[]));
        assert!(c == 404 || c == 400, "{path}: {c}");
    }
    // Other methods on the MCP path, and an old version of HTTP.
    for method in ["GET", "DELETE", "OPTIONS", "PUT", "PATCH"] {
        assert_eq!(r.status(method, "/mcp", &[]), 401, "{method}");
    }
    let old = r.raw(&format!(
        "POST /mcp HTTP/1.0\r\nHost: {}\r\nContent-Length: 0\r\n\r\n",
        r.at
    ));
    assert_eq!(code(&old), 401, "{old}");
}

#[test]
fn no_setting_flag_or_feature_switches_sign_in_off() {
    // A setting that looks like a switch is refused, and the door does not start.
    for (name, value) in [
        ("AGENT_TALE_DOOR_SIGN_IN", "off"),
        ("AGENT_TALE_DOOR_AUTH", "none"),
        ("AGENT_TALE_DOOR_INSECURE", "1"),
        ("AGENT_TALE_DOOR_TOKEN", "x"),
    ] {
        let out = configured()
            .arg("--remote")
            .env(name, value)
            .env("PORT", "0")
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{name}: {err}");
        assert!(
            err.contains(&format!("{name} is not a setting of the remote door")),
            "{err}"
        );
        assert!(!err.contains("listens"), "{name}: it started");
    }
    // A flag after --remote, or a flag that sounds like one, is refused.
    for args in [
        vec!["--remote", "--no-auth"],
        vec!["--remote", "--insecure"],
        vec!["--no-sign-in", "--remote"],
    ] {
        let out = configured().args(&args).stdin(Stdio::null()).to_its_end();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    // No build feature: the program has none at all.
    let manifest = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !manifest.contains("[features]"),
        "agent-tale-mcp has no features"
    );
    for (name, text) in sources() {
        assert!(!text.contains("cfg(feature"), "a feature in {name}");
    }
}

/// Every source file of the door, by its path under `src/`.
fn sources() -> Vec<(String, String)> {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![src.clone()];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            let name = path.strip_prefix(&src).unwrap_or(&path);
            found.push((name.to_string_lossy().replace('\\', "/"), text));
        }
    }
    found
}

/// A sign-in is made in one place: the end of a good code exchange, for a code that was made in
/// one place, after the account's number was found on the list. The compiler holds that `add` is
/// private to the store; this checks the rest, in the program's code without its tests.
#[test]
fn a_sign_in_is_made_in_one_place() {
    let code: Vec<(String, String)> = sources()
        .into_iter()
        .filter(|(name, _)| name != "remote/signin_tests.rs")
        .map(|(name, text)| {
            let before_tests = [
                "\n#[cfg(test)]\nmod tests",
                "\n#[cfg(test)]\npub mod for_tests",
            ]
            .iter()
            .filter_map(|mark| text.find(mark))
            .min()
            .unwrap_or(text.len());
            (name, text[..before_tests].to_owned())
        })
        .collect();
    let calls = |what: &str| -> Vec<&str> {
        code.iter()
            .flat_map(|(name, text)| text.match_indices(what).map(move |_| name.as_str()))
            .collect()
    };
    let store = code
        .iter()
        .find(|(name, _)| name == "signin.rs")
        .map_or("", |(_, text)| text.as_str());
    assert!(store.contains("\n    fn add("), "add is private");
    assert_eq!(calls(".add("), ["signin.rs"]);
    assert_eq!(store.matches("self.add(").count(), 1, "one way in");
    assert_eq!(store.matches("held.insert(").count(), 1);
    // The code a sign-in is made from: one maker, and only once the number is on the list.
    assert_eq!(calls(".code_for("), ["remote/oauth.rs"]);
    let oauth = code
        .iter()
        .find(|(name, _)| name == "remote/oauth.rs")
        .map_or("", |(_, text)| text.as_str());
    let listed = oauth.find(".accounts.iter().find(|a| a.number == number)");
    let made = oauth.find(".code_for(");
    assert!(listed.is_some() && listed < made, "{listed:?} {made:?}");
    // The stand-in for GitHub is for tests alone, and nothing else names another address.
    let github = code
        .iter()
        .find(|(name, _)| name == "github.rs")
        .map_or("", |(_, text)| text.as_str());
    assert!(github.contains("#[cfg(test)]\n    pub fn stand_in("));
    assert_eq!(calls("GitHub::stand_in"), Vec::<&str>::new());
}

/// The real program sends a person to GitHub itself, and no setting says otherwise.
#[test]
fn allow_sends_the_browser_to_github_and_nowhere_else() {
    let r = Remote::start(&[]);
    let query = "response_type=code\
        &client_id=https%3A%2F%2Fclaude.ai%2Foauth%2Fmcp-oauth-client-metadata\
        &redirect_uri=https%3A%2F%2Fclaude.ai%2Fapi%2Fmcp%2Fauth_callback\
        &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256";
    let consent = r.ask("GET", &format!("/authorize?{query}"), &[]);
    assert_eq!(code(&consent), 200, "{consent}");
    assert!(
        header(&consent, "content-security-policy").is_some_and(
            |p| p.ends_with("form-action 'self' https://github.com https://claude.ai")
        ),
        "{consent}"
    );
    let cookie = header(&consent, "set-cookie")
        .and_then(|c| c.split(';').next())
        .unwrap_or_default();
    let form = body(&consent)
        .split("name=\"form\" value=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default();
    let sent = format!("form={form}&action=allow");
    let answer = r.raw(&format!(
        "POST /authorize HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nOrigin: \
         https://door.example.com\r\nCookie: {cookie}\r\nContent-Type: \
         application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{sent}",
        r.at,
        sent.len()
    ));
    assert_eq!(code(&answer), 303, "{answer}");
    assert!(
        header(&answer, "location").is_some_and(|to| {
            to.starts_with("https://github.com/login/oauth/authorize?client_id=Iv1.made-up&")
                && to.contains("&redirect_uri=https%3A%2F%2Fdoor.example.com%2Fcallback&")
                && !to.contains(SECRET)
        }),
        "{answer}"
    );
}

// ─── Limits ───

#[test]
fn a_body_too_big_headers_too_big_and_too_many_are_refused() {
    let r = Remote::start(&[]);
    // A body over 512 KiB, by its declared length: refused before it is read.
    assert_eq!(r.status("POST", "/mcp", &["Content-Length: 524289"]), 413);
    // Just within it, the door still asks who is calling.
    let at_limit = r.raw(&format!(
        "POST /mcp HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: 524288\r\n\r\n",
        r.at
    ));
    assert_eq!(code(&at_limit), 401);
    // Headers over 16 KiB, and more than 64 of them.
    let long = format!("X-Long: {}", "a".repeat(17 * 1024));
    assert_eq!(r.status("GET", "/healthz", &[&long]), 431);
    let many: Vec<String> = (0..70).map(|i| format!("X-H{i}: 1")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(r.status("GET", "/healthz", &many), 431);
}

#[test]
fn over_sixty_requests_a_minute_from_one_address_get_429_with_retry_after() {
    let r = Remote::start(&[]);
    for i in 0..60 {
        assert_eq!(r.status("GET", "/healthz", &[]), 200, "request {}", i + 1);
    }
    let answer = r.ask("GET", "/healthz", &[]);
    assert_eq!(code(&answer), 429);
    let wait: u64 = header(&answer, "retry-after")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    assert!((1..=60).contains(&wait), "Retry-After: {wait}");
}

#[test]
fn a_slow_sender_does_not_hold_a_place() {
    let r = Remote::start(&[]);
    // Half a request's headers, then nothing: closed within the 10 seconds headers may take.
    let mut stream = TcpStream::connect(&r.at).unwrap_or_else(|e| panic!("{e}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap_or_else(|e| panic!("{e}"));
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: x\r\n")
        .unwrap_or_else(|e| panic!("{e}"));
    let started = std::time::Instant::now();
    let mut rest = Vec::new();
    let _ = stream.read_to_end(&mut rest);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(9) && took < Duration::from_secs(15),
        "closed after {took:?}"
    );
}

// ─── What it holds on to ───

/// The door's resident memory in KiB: from `/proc` where there is one, else from `ps`.
fn resident_kib(pid: u32) -> u64 {
    let told = std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .map(|v| v.trim().trim_end_matches("kB").trim().to_owned())
        })
        .unwrap_or_else(|| {
            let out = Command::new("ps")
                .args(["-o", "rss=", "-p", &pid.to_string()])
                .output()
                .unwrap_or_else(|e| panic!("ps: {e}"));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        });
    told.parse()
        .unwrap_or_else(|e| panic!("memory {told:?}: {e}"))
}

/// A host's health checks and passing scanners open connections for as long as the door runs, so
/// a connection that has ended must leave nothing behind.
#[test]
fn memory_does_not_grow_with_the_connections_it_has_served() {
    let r = Remote::start(&[]);
    // One connection, taken and answered (200, then 429 past the rate): never closed unread.
    let serve = |connections: u32| {
        for i in 0..connections {
            let c = r.status("GET", "/healthz", &[]);
            assert!(c == 200 || c == 429, "connection {i}: {c}");
        }
    };
    serve(2_000);
    let before = resident_kib(r.child.id());
    serve(10_000);
    let after = resident_kib(r.child.id());
    assert!(
        after.saturating_sub(before) < 4 * 1024,
        "10,000 connections later: {before} KiB, then {after} KiB"
    );
}

// ─── Who is calling ───

#[test]
fn the_allowed_ranges_and_the_origin_guard_the_mcp_endpoint() {
    let r = Remote::start(&[("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21")]);
    // 127.0.0.1 is not in Anthropic's range: 403 on the MCP endpoint and /token, not on /healthz
    // or the pages a person's browser opens.
    assert_eq!(r.status("POST", "/mcp", &["Content-Length: 0"]), 403);
    assert_eq!(r.status("POST", "/token", &["Content-Length: 0"]), 403);
    assert_eq!(r.status("GET", "/authorize", &[]), 400);
    assert_eq!(r.status("GET", "/healthz", &[]), 200);
    // A forged forwarding header is not read when no proxy is set.
    assert_eq!(
        r.status(
            "POST",
            "/mcp",
            &["Content-Length: 0", "X-Forwarded-For: 160.79.104.9"]
        ),
        403
    );
    let r = Remote::start(&[]);
    for origin in [
        "https://evil.example",
        "null",
        "https://door.example.com.evil.example",
        "http://door.example.com",
    ] {
        assert_eq!(
            r.status(
                "POST",
                "/mcp",
                &["Content-Length: 0", &format!("Origin: {origin}")]
            ),
            403,
            "{origin}"
        );
    }
    assert_eq!(
        r.status(
            "POST",
            "/mcp",
            &["Content-Length: 0", "Origin: https://door.example.com"]
        ),
        401
    );
}

#[test]
fn behind_a_proxy_only_the_trusted_end_of_the_forwarding_header_is_read() {
    let r = Remote::start(&[
        ("AGENT_TALE_DOOR_PROXIES", "1"),
        ("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21"),
    ]);
    // The proxy wrote the last entry: that is the caller. What the caller wrote before it is not.
    for (forwarded, want) in [
        ("160.79.104.9", 401),
        ("1.2.3.4, 160.79.104.9", 401),
        ("160.79.104.9, 1.2.3.4", 403),
        ("not-an-address", 400),
    ] {
        assert_eq!(
            r.status(
                "POST",
                "/mcp",
                &[
                    "Content-Length: 0",
                    &format!("X-Forwarded-For: {forwarded}")
                ]
            ),
            want,
            "{forwarded}"
        );
    }
    // No forwarding header at all, behind a proxy that should have written one: 400.
    assert_eq!(r.status("POST", "/mcp", &["Content-Length: 0"]), 400);
}

// ─── Whose rate is spent ───

/// A request from `from`, as the one proxy in front would write it: the status it got.
fn call(r: &Remote, method: &str, path: &str, from: &str, more: &[&str]) -> u16 {
    let forwarded = format!("X-Forwarded-For: {from}");
    let mut headers = vec!["Content-Length: 0", forwarded.as_str()];
    headers.extend_from_slice(more);
    r.status(method, path, &headers)
}

const RANGES: [(&str, &str); 2] = [
    ("AGENT_TALE_DOOR_PROXIES", "1"),
    ("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21"),
];

/// Ten strangers, sixty requests each: the whole shared count of a minute.
fn a_crowd(r: &Remote, method: &str, path: &str, more: &[&str], want: u16) {
    for stranger in 1..=10 {
        let from = format!("203.0.113.{stranger}");
        for i in 0..60 {
            assert_eq!(
                call(r, method, path, &from, more),
                want,
                "{method} {path} from {from}, request {}",
                i + 1
            );
        }
    }
}

#[test]
fn strangers_outside_the_ranges_do_not_spend_the_allowed_callers_rate() {
    let owner = "160.79.104.9";
    let r = Remote::start(&RANGES);
    assert_eq!(call(&r, "POST", "/mcp", owner, &[]), 401);
    assert_eq!(call(&r, "POST", "/mcp", "203.0.113.1", &[]), 403);
    a_crowd(&r, "POST", "/mcp", &[], 403);
    assert_eq!(call(&r, "POST", "/mcp", owner, &[]), 401, "after the crowd");
    // An allowed address still has its own limit: two used above, 58 left.
    for _ in 0..58 {
        assert_eq!(call(&r, "POST", "/mcp", owner, &[]), 401);
    }
    assert_eq!(call(&r, "POST", "/mcp", owner, &[]), 429);
}

#[test]
fn strangers_on_the_open_paths_have_a_shared_count_of_their_own() {
    let r = Remote::start(&RANGES);
    a_crowd(&r, "GET", "/healthz", &[], 200);
    // The strangers are held back together: an eleventh gets nothing this minute.
    assert_eq!(call(&r, "GET", "/healthz", "203.0.113.200", &[]), 429);
    // The allowed callers are not.
    assert_eq!(call(&r, "POST", "/mcp", "160.79.104.9", &[]), 401);
    assert_eq!(call(&r, "GET", "/healthz", "160.79.104.9", &[]), 200);
}

#[test]
fn a_request_from_another_origin_spends_nothing() {
    let r = Remote::start(&[("AGENT_TALE_DOOR_PROXIES", "1")]);
    let elsewhere = ["Origin: https://evil.example"];
    a_crowd(&r, "POST", "/mcp", &elsewhere, 403);
    assert_eq!(call(&r, "POST", "/mcp", "203.0.113.1", &[]), 401);
}

#[test]
fn with_no_ranges_a_crowd_is_held_back_by_the_one_shared_count() {
    let r = Remote::start(&[("AGENT_TALE_DOOR_PROXIES", "1")]);
    a_crowd(&r, "POST", "/mcp", &[], 401);
    assert_eq!(call(&r, "POST", "/mcp", "198.51.100.7", &[]), 429);
}

// ─── What it writes down ───

#[test]
fn it_writes_method_path_and_status_and_nothing_personal_unless_asked() {
    let mut r = Remote::start(&[]);
    let _ = r.ask(
        "POST",
        "/mcp?code=secret-query",
        &[
            "Authorization: Bearer secret-token-42",
            "Cookie: secret-cookie",
            "Content-Length: 0",
        ],
    );
    let log = r.log();
    assert!(log.contains("agent-tale-mcp: POST /mcp 401"), "{log}");
    for secret in [
        "secret-token-42",
        "secret-cookie",
        "secret-query",
        "127.0.0.1 ",
        "Bearer",
    ] {
        assert!(!log.contains(secret), "{secret} in the log:\n{log}");
    }
    let mut r = Remote::start(&[("AGENT_TALE_DOOR_LOG_ADDRESSES", "yes")]);
    let _ = r.ask("GET", "/healthz", &[]);
    let log = r.log();
    assert!(
        log.contains("agent-tale-mcp: GET /healthz 200 127.0.0.1"),
        "{log}"
    );
}

#[test]
fn a_wrong_setting_stops_it_naming_the_setting_and_never_its_value() {
    let out = program()
        .arg("--remote")
        .env(
            "AGENT_TALE_DOOR_URL",
            "http://hunter2-password@door.example.com/mcp",
        )
        .env("AGENT_TALE_DOOR_LISTEN", "everywhere-please")
        .stdin(Stdio::null())
        .to_its_end();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(
        err.contains("AGENT_TALE_DOOR_URL must start with https://"),
        "{err}"
    );
    assert!(
        err.contains("AGENT_TALE_DOOR_LISTEN must be localhost"),
        "{err}"
    );
    assert!(
        !err.contains("hunter2") && !err.contains("everywhere-please"),
        "{err}"
    );
    let out = configured()
        .arg("--remote")
        .env_remove("AGENT_TALE_DOOR_URL")
        .stdin(Stdio::null())
        .to_its_end();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("AGENT_TALE_DOOR_URL is not set"));
}

/// A look's folder is read with the other settings: a broken one stops the program and its
/// check, in a sentence that names the file and not the folder. A good one is taken.
#[test]
fn a_look_that_breaks_a_rule_stops_it_naming_the_file_and_not_the_folder() {
    let folder =
        std::env::temp_dir().join(format!("agent-tale-remote-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).unwrap_or_else(|e| panic!("{e}"));
    let put = |name: &str, text: &str| {
        std::fs::write(folder.join(name), text).unwrap_or_else(|e| panic!("{e}"));
    };
    put("sign-in.css", "body { background: url(sky.svg) }");
    let setting = folder.to_string_lossy().into_owned();
    let sentence = "AGENT_TALE_DOOR_LOOK: sign-in.css asks for a file that is not in the folder: \
                    url(sky.svg)";
    // The check reports every setting and goes on to GitHub; here to a port nothing listens on,
    // so that no test needs the network.
    for (mode, code, said) in [
        ("--remote", 2, format!("agent-tale-mcp: {sentence}.\n")),
        ("--remote-check", 1, format!("WRONG  {sentence}\n")),
    ] {
        let out = configured()
            .arg(mode)
            .env("PORT", "0")
            .env("AGENT_TALE_DOOR_LOOK", &folder)
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{mode}: {err}");
        assert!(err.contains(&said), "{mode}: {err}");
        assert!(!err.contains(&setting), "{mode}: {err}");
    }
    put("sky.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
    let r = Remote::start(&[("AGENT_TALE_DOOR_LOOK", &setting)]);
    assert_eq!(r.status("GET", "/healthz", &[]), 200);
    let (code, _) = r.stop();
    assert_eq!(code, 0);
    let _ = std::fs::remove_dir_all(&folder);
}

// ─── The settings for signing in ───

#[test]
fn it_does_not_start_without_each_setting_for_signing_in() {
    for (name, _) in SIGN_IN {
        let out = configured()
            .arg("--remote")
            .env("PORT", "0")
            .env_remove(name)
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{name}: {err}");
        assert!(err.contains(&format!("{name} is not set")), "{err}");
        assert!(!err.contains("listens"), "{name}: it started");
    }
}

/// The secret is in nothing the program prints: not when it serves, not when another setting is
/// wrong, not when it is wrong itself, and not in the check, whose questions to GitHub are sent
/// to a port nothing listens on, so that no test needs the network.
#[test]
fn the_client_secret_appears_in_no_output() {
    let nowhere = ("HTTPS_PROXY", "http://127.0.0.1:1");
    let mut said = Vec::new();
    for (mode, name, value) in [
        ("--remote", "AGENT_TALE_DOOR_LISTEN", "everywhere"),
        ("--remote", "AGENT_TALE_DOOR_ACCOUNTS", SECRET),
        ("--remote", "AGENT_TALE_DOOR_GITHUB_CLIENT_ID", "two words"),
        (
            "--remote",
            "AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET",
            "made-up-secret-hunter2 with-a-space",
        ),
        ("--remote-check", "PORT", "8787"),
        ("--remote-check", "AGENT_TALE_DOOR_ACCOUNTS", SECRET),
        ("--remote-check", "AGENT_TALE_DOOR_ACCOUNTS", "ann-gh=ann"),
    ] {
        let out = configured()
            .arg(mode)
            .env("PORT", "0")
            .env(name, value)
            .env(nowhere.0, nowhere.1)
            .stdin(Stdio::null())
            .to_its_end();
        let text = [out.stdout, out.stderr].concat();
        let text = String::from_utf8_lossy(&text).into_owned();
        assert_ne!(out.status.code(), Some(0), "{mode} {name}: {text}");
        said.push(text);
    }
    let all = said.join("\n");
    assert!(
        all.contains("GitHub did not answer about ann-gh"),
        "the accounts were asked about: {all}"
    );
    let r = Remote::start(&[]);
    let _ = r.ask(
        "POST",
        "/mcp",
        &["Authorization: Bearer x", "Content-Length: 0"],
    );
    let (_, log) = r.stop();
    for text in [all, log] {
        assert!(!text.contains("hunter2"), "{text}");
    }
}

// ─── The journal's repo and its copy (rust-07d1) ───

#[test]
fn a_wrong_repo_branch_or_copy_folder_stops_the_door_and_is_not_repeated() {
    for (name, value) in [
        (
            "AGENT_TALE_DOOR_REPO",
            "https://github.com/ann-gh/private-journal",
        ),
        ("AGENT_TALE_DOOR_BRANCH", "two words"),
        ("AGENT_TALE_DOOR_COPY", "relative/folder"),
        ("AGENT_TALE_DOOR_COPY", "/no/such/folder/private"),
    ] {
        let out = configured()
            .arg("--remote")
            .env("PORT", "0")
            .env(name, value)
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{name}: {err}");
        assert!(err.contains(name), "{err}");
        assert!(!err.contains(value), "{err}");
    }
}

#[cfg(unix)]
#[test]
fn it_does_not_start_when_it_cannot_write_its_folder() {
    use std::os::unix::fs::PermissionsExt;
    let folder = a_folder();
    let shut = std::fs::Permissions::from_mode(0o500);
    std::fs::set_permissions(&folder, shut).unwrap_or_else(|e| panic!("{e}"));
    // Root writes where the mode says nobody may: there is nothing to refuse then.
    if std::fs::write(folder.join("writable-after-all"), "").is_ok() {
        eprintln!("skipped: this user can write a folder whose mode is 0500");
        return;
    }
    for mode in ["--remote", "--remote-check"] {
        let out = configured()
            .arg(mode)
            .env("PORT", "0")
            .env("AGENT_TALE_DOOR_COPY", &folder)
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode}: {err}");
        assert!(
            err.contains("AGENT_TALE_DOOR_COPY: the door cannot write there"),
            "{mode}: {err}"
        );
        assert!(!err.contains("listens"), "{mode}: {err}");
    }
    let open = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(&folder, open).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn it_clears_its_own_folder_at_start_and_touches_nothing_else() {
    let folder = a_folder();
    let own = folder.join("agent-tale-door-copy-0");
    std::fs::create_dir_all(own.join("7/tales")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(own.join("7/tales/old.md"), "old").unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(folder.join("someone-elses"), "kept").unwrap_or_else(|e| panic!("{e}"));
    let setting = folder.to_string_lossy().into_owned();
    let r = Remote::start(&[("AGENT_TALE_DOOR_COPY", &setting)]);
    assert_eq!(r.status("GET", "/healthz", &[]), 200);
    let inside = std::fs::read_dir(&own).map(Iterator::count);
    assert_eq!(inside.ok(), Some(0), "not cleared");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&own).map(|m| m.permissions().mode() & 0o777);
        assert_eq!(mode.ok(), Some(0o700), "others on the machine may read it");
    }
    assert_eq!(
        std::fs::read_to_string(folder.join("someone-elses")).ok(),
        Some("kept".to_owned())
    );
    drop(r);
}

#[cfg(unix)]
#[test]
fn a_link_in_the_place_of_its_folder_stops_it_and_is_not_followed() {
    let folder = a_folder();
    let elsewhere = a_folder();
    std::fs::write(elsewhere.join("kept"), "kept").unwrap_or_else(|e| panic!("{e}"));
    std::os::unix::fs::symlink(&elsewhere, folder.join("agent-tale-door-copy-0"))
        .unwrap_or_else(|e| panic!("{e}"));
    let out = configured()
        .arg("--remote")
        .env("PORT", "0")
        .env("AGENT_TALE_DOOR_COPY", &folder)
        .stdin(Stdio::null())
        .to_its_end();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("AGENT_TALE_DOOR_COPY"), "{err}");
    assert!(elsewhere.join("kept").is_file());
}

#[test]
fn the_check_says_the_repo_is_not_asked_about_and_names_neither_it_nor_the_folder() {
    let folder = a_folder();
    let out = configured()
        .arg("--remote-check")
        .env("PORT", "0")
        .env("AGENT_TALE_DOOR_COPY", &folder)
        .env("HTTPS_PROXY", "http://127.0.0.1:1")
        .stdin(Stdio::null())
        .to_its_end();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("the repo itself is not asked about"), "{err}");
    assert!(err.contains("can write its copy of the journal"), "{err}");
    assert!(!err.contains("private-journal"), "{err}");
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned());
    assert!(!err.contains(&name.unwrap_or_default()), "{err}");
    // It left nothing behind.
    assert_eq!(
        std::fs::read_dir(&folder).map(Iterator::count).ok(),
        Some(0)
    );
}

// ─── Stopping ───

#[test]
fn it_stops_cleanly_when_the_host_asks() {
    let r = Remote::start(&[]);
    assert_eq!(r.status("GET", "/healthz", &[]), 200);
    // A connection left open, idle, does not keep it from stopping.
    let _idle = TcpStream::connect(&r.at).unwrap_or_else(|e| panic!("{e}"));
    let started = std::time::Instant::now();
    let (code, log) = r.stop();
    assert_eq!(code, 0, "{log}");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "{:?}",
        started.elapsed()
    );
    assert!(
        log.contains("asked to stop") && log.contains("agent-tale-mcp: stopped."),
        "{log}"
    );
}

// ─── Condition 1: the local door works on every chip ───

fn local_door_answers_initialize(env: &[(&str, &str)]) -> String {
    let journal =
        std::env::temp_dir().join(format!("agent-tale-remote-chip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&journal);
    std::fs::create_dir_all(journal.join("authors")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(journal.join("agent-tale.yaml"), "title: T\n").unwrap_or_else(|e| panic!("{e}"));
    let mut command = program();
    command
        .arg(&journal)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        command.env(k, v);
    }
    let mut child = command.spawn().unwrap_or_else(|e| panic!("{e}"));
    let mut stdin: ChildStdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-11-25","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}}}}}"#
    )
    .unwrap_or_else(|e| panic!("{e}"));
    drop(stdin);
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    let _ = std::fs::remove_dir_all(&journal);
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| l.contains("\"id\":1"))
        .unwrap_or_default()
        .to_owned()
}

/// graviola, built for tests (with debug assertions), reads GRAVIOLA_CPU_DISABLE_<feature> to act
/// as if the processor lacked one; a release build ignores it.
#[test]
fn on_a_chip_without_the_instructions_the_local_door_works_and_the_remote_door_says_so() {
    let deny = [("GRAVIOLA_CPU_DISABLE_aes", "1")];
    let answer = local_door_answers_initialize(&deny);
    assert!(
        answer.contains("\"serverInfo\"") && answer.contains("\"name\":\"agent-tale\""),
        "the local door: {answer:?}"
    );
    for mode in ["--remote", "--remote-check"] {
        let out = program()
            .arg(mode)
            .env("AGENT_TALE_DOOR_URL", URL)
            .env("PORT", "0")
            .env(deny[0].0, deny[0].1)
            .stdin(Stdio::null())
            .to_its_end();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode}: {err}");
        assert!(
            err.contains("lacks instructions its secure connections need")
                && err.contains("the remote door cannot run here (the local door can)"),
            "{mode}: {err}"
        );
        assert!(
            !err.contains("panicked") && !err.contains("listens"),
            "{mode}: {err}"
        );
        assert!(!err.contains("GitHub answered"), "{mode}: GitHub was asked");
    }
}
