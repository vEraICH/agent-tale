//! `agent-tale dev`: a journal's site, served from memory to this machine only, rebuilt when a
//! file changes. The standard library only: a small, strict HTTP/1.1 server on `std::net`, and a
//! look at the files twice a second.
//!
//! - It listens on `127.0.0.1` and nowhere else, and answers only to `Host: 127.0.0.1:<port>`
//!   or `localhost:<port>`, so a page elsewhere cannot reach it through a DNS trick.
//! - `GET` and `HEAD` only. A request names an address in the site made in memory; it is never
//!   turned into a file path, so nothing outside the site can be served.
//! - It writes nothing to disk. It shows drafts.
//! - Every HTML page it serves gets one line, `<script src="/__dev/reload.js" defer></script>`:
//!   the script asks `/__dev/state` once a second, reloads the page after a good rebuild, and
//!   shows the journal's problems while there are any.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use agent_tale_core::SETTINGS_FILE;
use agent_tale_core::json::Json;

use crate::journal::{self, Failure, Options, Report, Seen, SiteFiles, Summary};
use crate::theme::escape_html;

/// The port `dev` listens on unless told otherwise.
pub const DEFAULT_PORT: u16 = 4321;
/// The line added to every HTML page `dev` serves.
pub const RELOAD_LINE: &str = "<script src=\"/__dev/reload.js\" defer></script>";
/// The largest request line and headers accepted.
pub const MAX_HEAD: usize = 16 * 1024;
/// How long a connection may send nothing before it is closed.
pub const IDLE: Duration = Duration::from_secs(5);
/// How many connections are served at once.
pub const MAX_CONNECTIONS: usize = 32;
/// How often the files are looked at.
pub const LOOK_EVERY: Duration = Duration::from_millis(500);
/// How long the files must stay unchanged after a change before the rebuild.
pub const SETTLE: Duration = Duration::from_millis(100);

const RELOAD_JS: &str = include_str!("dev/reload.js");
const DEV_CSS: &str = include_str!("dev/dev.css");

/// What happened, for the program to say.
#[derive(Debug, Clone)]
pub enum Event {
    /// A good build: the site served now.
    Built {
        number: u64,
        summary: Summary,
        /// What changed, for a rebuild: `tales/a.md`, or `3 files`.
        changed: Option<String>,
        took: Duration,
    },
    /// A build with errors: the last good site (if any) is still served.
    Failed {
        report: Report,
        changed: Option<String>,
        took: Duration,
        /// The number of the build still served, if there has been one.
        serving: Option<u64>,
    },
}

/// Why `dev` could not start.
#[derive(Debug)]
pub enum StartError {
    /// The folder is not a journal.
    NotAJournal(String),
    /// Something else on this machine has the port.
    PortInUse(u16),
    Io(io::Error),
}

type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// The site served now, its number, and the problems of the latest build.
#[derive(Default)]
struct State {
    number: u64,
    site: Option<Arc<SiteFiles>>,
    problems: Vec<String>,
}

/// `dev`, bound and built once, ready to run.
pub struct Dev {
    listener: TcpListener,
    address: SocketAddr,
    journal: PathBuf,
    options: Options,
    state: Arc<Mutex<State>>,
    on_event: OnEvent,
    idle: Duration,
    /// The files as they were just before the first build.
    first_look: Vec<Seen>,
}

impl Dev {
    /// Bind `127.0.0.1:<port>` (0: any free port) and build the journal once, with drafts. A
    /// journal with errors still starts: its problems are served until they are fixed.
    pub fn start(
        journal: &Path,
        options: Options,
        port: u16,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self, StartError> {
        let is_journal = journal
            .canonicalize()
            .is_ok_and(|root| root.join(SETTINGS_FILE).is_file());
        if !is_journal {
            return Err(StartError::NotAJournal(format!(
                "{} holds no {SETTINGS_FILE}, so it is not a journal; a journal's settings file sits at the top of its folder",
                journal.display()
            )));
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| {
            if e.kind() == io::ErrorKind::AddrInUse {
                StartError::PortInUse(port)
            } else {
                StartError::Io(e)
            }
        })?;
        let address = listener.local_addr().map_err(StartError::Io)?;
        let options = Options {
            drafts: true,
            ..options
        };
        // Look before building: a change made while the first build runs is then seen.
        let first_look = journal::look(journal, &options);
        let dev = Self {
            listener,
            address,
            journal: journal.to_path_buf(),
            options,
            state: Arc::new(Mutex::new(State::default())),
            on_event: Arc::new(on_event),
            idle: IDLE,
            first_look,
        };
        rebuild(&dev.journal, &dev.options, &dev.state, &dev.on_event, None);
        Ok(dev)
    }

    /// Where it listens: always `127.0.0.1`.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Close a connection that sends nothing for this long (5 seconds unless set; for tests).
    pub fn with_idle(mut self, idle: Duration) -> Self {
        self.idle = idle;
        self
    }

    /// Serve, and watch the files, until the process ends.
    pub fn run(self) -> io::Result<()> {
        let running = self.spawn();
        running.join();
        Ok(())
    }

    /// Serve and watch in the background, until [`Running::stop`].
    pub fn spawn(self) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (journal, options, state, on_event, stop, first) = (
                self.journal.clone(),
                self.options.clone(),
                Arc::clone(&self.state),
                Arc::clone(&self.on_event),
                Arc::clone(&stop),
                self.first_look,
            );
            thread::spawn(move || watch(&journal, &options, &state, &on_event, &stop, first))
        };
        let server = {
            let (state, stop, port, idle) = (
                Arc::clone(&self.state),
                Arc::clone(&stop),
                self.address.port(),
                self.idle,
            );
            let listener = self.listener;
            thread::spawn(move || serve(&listener, &state, &stop, port, idle))
        };
        Running {
            address: self.address,
            stop,
            threads: vec![watcher, server],
        }
    }
}

/// `dev` running in the background.
pub struct Running {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Running {
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Stop serving and watching, and wait for both to end.
    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the server, which waits for a connection.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
        self.join();
    }

    fn join(self) {
        for t in self.threads {
            let _ = t.join();
        }
    }
}

fn lock(state: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

// ─── Building ───

fn rebuild(
    journal: &Path,
    options: &Options,
    state: &Mutex<State>,
    on_event: &OnEvent,
    changed: Option<String>,
) {
    let started = Instant::now();
    let result = journal::site(journal, options);
    let took = started.elapsed();
    let event = {
        let mut s = lock(state);
        match result {
            Ok(site) => {
                s.number += 1;
                s.problems.clear();
                let summary = site.summary.clone();
                s.site = Some(Arc::new(site));
                Event::Built {
                    number: s.number,
                    summary,
                    changed,
                    took,
                }
            }
            Err(failure) => {
                let report = match failure {
                    Failure::Problems(report) => report,
                    Failure::NotAJournal(why) => Report {
                        errors: vec![journal::Problem {
                            file: None,
                            line: None,
                            message: why,
                        }],
                        warnings: Vec::new(),
                    },
                };
                s.problems = report.errors.iter().map(ToString::to_string).collect();
                Event::Failed {
                    report,
                    changed,
                    took,
                    serving: s.site.as_ref().map(|_| s.number),
                }
            }
        }
    };
    on_event(event);
}

/// Look at the files twice a second; after a change, wait for them to settle, then rebuild once.
fn watch(
    journal: &Path,
    options: &Options,
    state: &Mutex<State>,
    on_event: &OnEvent,
    stop: &AtomicBool,
    first: Vec<Seen>,
) {
    let mut last = first;
    while !stop.load(Ordering::SeqCst) {
        thread::sleep(LOOK_EVERY);
        let mut now = journal::look(journal, options);
        if now == last {
            continue;
        }
        loop {
            thread::sleep(SETTLE);
            let again = journal::look(journal, options);
            if again == now {
                break;
            }
            now = again;
        }
        let changed = what_changed(journal, &last, &now);
        last = now;
        rebuild(journal, options, state, on_event, Some(changed));
    }
}

/// `tales/a.md`, or `3 files`.
fn what_changed(journal: &Path, before: &[Seen], after: &[Seen]) -> String {
    let mut paths: Vec<&Path> = before
        .iter()
        .filter(|s| !after.contains(s))
        .chain(after.iter().filter(|s| !before.contains(s)))
        .map(|s| s.path.as_path())
        .collect();
    paths.sort();
    paths.dedup();
    match paths.as_slice() {
        [one] => {
            let root = journal
                .canonicalize()
                .unwrap_or_else(|_| journal.to_path_buf());
            let shown = one.strip_prefix(&root).unwrap_or(one);
            shown.to_string_lossy().replace('\\', "/")
        }
        many => format!("{} files", many.len()),
    }
}

// ─── Serving ───

fn serve(
    listener: &TcpListener,
    state: &Arc<Mutex<State>>,
    stop: &AtomicBool,
    port: u16,
    idle: Duration,
) {
    let active = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(mut stream) = stream else {
            continue;
        };
        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::SeqCst);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
            let _ = respond(
                &mut stream,
                &Response::text(503, "Too many connections"),
                false,
            );
            continue;
        }
        let (state, active) = (Arc::clone(state), Arc::clone(&active));
        thread::spawn(move || {
            handle(&mut stream, &state, port, idle);
            let _ = stream.shutdown(Shutdown::Both);
            active.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

struct Response {
    status: u16,
    content_type: String,
    body: Vec<u8>,
    extra: Vec<(&'static str, String)>,
}

impl Response {
    fn text(status: u16, text: &str) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8".to_owned(),
            body: format!("{text}\n").into_bytes(),
            extra: Vec::new(),
        }
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        301 => "Moved Permanently",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn respond(stream: &mut TcpStream, r: &Response, head_only: bool) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        r.status,
        reason(r.status),
        r.content_type,
        r.body.len()
    );
    for (name, value) in &r.extra {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    if !head_only {
        stream.write_all(&r.body)?;
    }
    stream.flush()
}

/// Read the request line and headers: `None` when the connection closed, went silent, or sent
/// more than [`MAX_HEAD`] (then it was answered 431).
fn read_head(stream: &mut TcpStream, idle: Duration) -> Option<String> {
    let _ = stream.set_read_timeout(Some(idle));
    let _ = stream.set_write_timeout(Some(idle));
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        let end = buf.windows(4).position(|w| w == b"\r\n\r\n");
        if end.unwrap_or(buf.len()) > MAX_HEAD {
            let _ = respond(
                stream,
                &Response::text(431, "The request's headers are too long"),
                false,
            );
            return None;
        }
        if let Some(end) = end {
            buf.truncate(end);
            return Some(String::from_utf8_lossy(&buf).into_owned());
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

fn handle(stream: &mut TcpStream, state: &Mutex<State>, port: u16, idle: Duration) {
    let Some(head) = read_head(stream, idle) else {
        return;
    };
    let (response, head_only) = answer(&head, state, port);
    let _ = respond(stream, &response, head_only);
}

/// The answer to one request, from its request line and headers.
fn answer(head: &str, state: &Mutex<State>, port: u16) -> (Response, bool) {
    let mut lines = head.split("\r\n");
    let request = lines.next().unwrap_or_default();
    let parts: Vec<&str> = request.split(' ').collect();
    let [method, target, version] = parts.as_slice() else {
        return (Response::text(400, "Bad request"), false);
    };
    if !version.starts_with("HTTP/1.") {
        return (Response::text(400, "Bad request"), false);
    }
    let hosts: Vec<&str> = lines
        .filter_map(|l| l.split_once(':'))
        .filter(|(name, _)| name.trim().eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim())
        .collect();
    let host_ok = match hosts.as_slice() {
        [host] => {
            let host = host.to_ascii_lowercase();
            host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
        }
        _ => false,
    };
    if !host_ok {
        return (
            Response::text(403, "This preview answers only to 127.0.0.1 and localhost"),
            false,
        );
    }
    let head_only = *method == "HEAD";
    if *method != "GET" && !head_only {
        let mut r = Response::text(405, "Only GET and HEAD");
        r.extra.push(("Allow", "GET, HEAD".to_owned()));
        return (r, false);
    }
    let Some(path) = clean_path(target) else {
        return (Response::text(400, "Bad request"), head_only);
    };
    (page(&path, state), head_only)
}

/// The path of a request target: from `/`, query and fragment dropped, percent-decoded once.
/// `None` for anything else (an absolute URL, `*`), bad encoding, or a decoded path holding
/// `..`, a backslash or a NUL.
fn clean_path(target: &str) -> Option<String> {
    if !target.starts_with('/') {
        return None;
    }
    let raw = target.split(['?', '#']).next().unwrap_or_default();
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = raw.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let path = String::from_utf8(out).ok()?;
    if path.contains("..") || path.contains('\\') || path.contains('\0') {
        return None;
    }
    Some(path)
}

/// What the site in memory has at `path`, or `dev`'s own files.
fn page(path: &str, state: &Mutex<State>) -> Response {
    match path {
        "/__dev/reload.js" => {
            return file_response(200, "reload.js", RELOAD_JS.as_bytes().to_vec());
        }
        "/__dev/dev.css" => return file_response(200, "dev.css", DEV_CSS.as_bytes().to_vec()),
        "/__dev/state" => {
            let s = lock(state);
            let json = Json::object([
                (
                    "number",
                    Json::from(usize::try_from(s.number).unwrap_or(usize::MAX)),
                ),
                (
                    "problems",
                    Json::List(s.problems.iter().map(|p| Json::from(p.as_str())).collect()),
                ),
            ]);
            return file_response(200, "state.json", json.to_string().into_bytes());
        }
        _ if path.starts_with("/__dev/") => return Response::text(404, "Not found"),
        _ => {}
    }
    let (site, problems) = {
        let s = lock(state);
        (s.site.clone(), s.problems.clone())
    };
    let Some(site) = site else {
        return problems_page(&problems);
    };
    let key = path.trim_start_matches('/');
    let key = if key.is_empty() || key.ends_with('/') {
        format!("{key}index.html")
    } else {
        key.to_owned()
    };
    if let Some(file) = site.get(&key) {
        return file_response(200, &key, with_reload(&key, &file.bytes));
    }
    if site.get(&format!("{key}/index.html")).is_some() {
        let mut r = Response::text(301, "Moved");
        r.extra.push(("Location", format!("/{key}/")));
        return r;
    }
    match site.get("404.html") {
        Some(file) => file_response(404, "404.html", with_reload("404.html", &file.bytes)),
        None => Response::text(404, "Not found"),
    }
}

fn file_response(status: u16, name: &str, body: Vec<u8>) -> Response {
    Response {
        status,
        content_type: content_type(name).to_owned(),
        body,
        extra: Vec::new(),
    }
}

/// An HTML page with [`RELOAD_LINE`] before `</head>` (or at the end, without one). Other files
/// as they are.
fn with_reload(name: &str, bytes: &[u8]) -> Vec<u8> {
    if !name.ends_with(".html") {
        return bytes.to_vec();
    }
    let html = String::from_utf8_lossy(bytes);
    match html.find("</head>") {
        Some(at) => format!("{}{RELOAD_LINE}\n{}", &html[..at], &html[at..]).into_bytes(),
        None => format!("{html}{RELOAD_LINE}\n").into_bytes(),
    }
}

/// The page every address gets while there has never been a good build.
fn problems_page(problems: &[String]) -> Response {
    let mut items = String::new();
    for p in problems {
        let _ = writeln!(items, "<li><pre>{}</pre></li>", escape_html(p));
    }
    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>agent-tale dev: the journal has problems</title>\n<link rel=\"stylesheet\" href=\"/__dev/dev.css\">\n{RELOAD_LINE}\n</head>\n<body data-dev-problems>\n<main class=\"agent-tale-dev-page\">\n<h1>The journal has problems</h1>\n<p>Nothing has been built yet. Fix these, and this page refreshes by itself.</p>\n<ul>\n{items}</ul>\n</main>\n</body>\n</html>\n"
    );
    file_response(503, "problems.html", html.into_bytes())
}

/// The `Content-Type` for a file, by its extension.
fn content_type(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "svg" => "image/svg+xml; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_path_is_decoded_once_and_refused_when_it_climbs() {
        assert_eq!(clean_path("/tales/a/?x=1#y").as_deref(), Some("/tales/a/"));
        assert_eq!(clean_path("/t%C3%A9/").as_deref(), Some("/té/"));
        // Decoded once: %252e stays %2e, which is not `..`.
        assert_eq!(clean_path("/%252e%252e/").as_deref(), Some("/%2e%2e/"));
        for bad in [
            "/../agent-tale.yaml",
            "/%2e%2e/%2e%2e/etc/passwd",
            "/..%2fagent-tale.yaml",
            "/tales\\..\\x",
            "/%5c%2e%2e",
            "/a%00b",
            "/%zz",
            "/%e9",
            "http://127.0.0.1:4321/agent-tale.yaml",
            "*",
            "",
        ] {
            assert_eq!(clean_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn text_is_utf_8_and_the_rest_by_extension() {
        assert_eq!(content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(content_type("assets/a.WOFF2"), "font/woff2");
        assert_eq!(content_type("share.png"), "image/png");
        assert_eq!(content_type("LICENSE"), "application/octet-stream");
    }

    #[test]
    fn the_reload_line_goes_before_the_head_s_end() {
        let html = with_reload(
            "a.html",
            b"<html><head><title>x</title></head><body></body></html>",
        );
        assert_eq!(
            String::from_utf8_lossy(&html),
            format!("<html><head><title>x</title>{RELOAD_LINE}\n</head><body></body></html>")
        );
        assert_eq!(with_reload("a.css", b"x"), b"x");
    }
}
