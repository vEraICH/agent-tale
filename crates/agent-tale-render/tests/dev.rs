//! `agent-tale dev`'s server and watcher, started on port 0 in the test and spoken to with a
//! plain TCP client. Timing tests wait for their condition with a deadline; none sleeps a fixed
//! time and hopes.

use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use agent_tale_render::dev::{self, Dev, Running};
use agent_tale_render::journal::{self, Options};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("agent-tale-dev-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.canonicalize().unwrap_or(dir))
    }
    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap_or(&self.0)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{e}"));
    for entry in fs::read_dir(from)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

const SETTINGS: &str = "title: Dev Journal\naddress: https://journal.example\n";

fn journal(name: &str) -> Temp {
    let j = Temp::new(name);
    j.write("agent-tale.yaml", SETTINGS);
    j.write(
        "tales/a.md",
        "---\ntitle: A\ndate: 2026-04-01\n---\nFirst words.\n",
    );
    j.write(
        "tales/b.md",
        "---\ntitle: B\ndate: 2026-04-02\n---\nSee [[a]].\n",
    );
    j.write(
        "tales/wip.md",
        "---\ntitle: Work in progress\ndate: 2026-04-03\ndraft: true\n---\nNot yet.\n",
    );
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/theme"),
        &j.0.join("theme"),
    );
    j
}

fn start(j: &Temp) -> Running {
    Dev::start(&j.0, Options::default(), 0, |_| {})
        .unwrap_or_else(|e| panic!("{e:?}"))
        .with_idle(Duration::from_millis(300))
        .spawn()
}

struct Reply {
    status: u16,
    head: String,
    body: String,
}

/// Send `raw` as it is and read the whole answer.
fn send(address: SocketAddr, raw: &str) -> Reply {
    let mut stream = TcpStream::connect(address).unwrap_or_else(|e| panic!("{e}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap_or_default();
    stream
        .write_all(raw.as_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Reply {
        status,
        head: head.to_owned(),
        body: body.to_owned(),
    }
}

fn get(address: SocketAddr, path: &str) -> Reply {
    send(
        address,
        &format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            address.port()
        ),
    )
}

/// The build number `/__dev/state` gives, and its problems.
fn state(address: SocketAddr) -> (u64, String) {
    let body = get(address, "/__dev/state").body;
    let number = body
        .split("\"number\":")
        .nth(1)
        .and_then(|r| r.split(',').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    (number, body)
}

/// Wait for `ok`, up to `limit`.
fn within(limit: Duration, mut ok: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if ok() {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn it_listens_on_the_loopback_address_only() {
    let j = journal("loopback");
    let dev = start(&j);
    assert!(dev.address().ip().is_loopback());
    assert_eq!(dev.address().ip().to_string(), "127.0.0.1");
    dev.stop();
}

#[test]
fn it_answers_only_to_its_own_host() {
    let j = journal("host");
    let dev = start(&j);
    let a = dev.address();
    let port = a.port();
    for host in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ] {
        let r = send(a, &format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert_eq!(r.status, 200, "{host}");
    }
    for raw in [
        "GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n".to_owned(),
        format!("GET / HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"),
        "GET / HTTP/1.1\r\n\r\n".to_owned(),
        format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            port.wrapping_add(1)
        ),
        "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".to_owned(),
        format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nHost: evil.example\r\n\r\n"),
    ] {
        let r = send(a, &raw);
        assert_eq!(r.status, 403, "{raw:?}");
        assert!(!r.body.contains("<html"), "{raw:?}");
    }
    dev.stop();
}

#[test]
fn get_and_head_only() {
    let j = journal("methods");
    let dev = start(&j);
    let a = dev.address();
    let port = a.port();
    let get = send(
        a,
        &format!("GET / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
    );
    assert_eq!(get.status, 200);
    let head = send(
        a,
        &format!("HEAD / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
    );
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());
    assert!(
        head.head
            .contains(&format!("Content-Length: {}", get.body.len()))
    );
    for method in ["POST", "PUT", "DELETE", "OPTIONS", "PATCH"] {
        let r = send(
            a,
            &format!("{method} / HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Length: 0\r\n\r\n"),
        );
        assert_eq!(r.status, 405, "{method}");
        assert!(r.head.contains("Allow: GET, HEAD"));
    }
    dev.stop();
}

#[test]
fn addresses_pages_redirects_and_the_not_found_page() {
    let j = journal("addresses");
    let dev = start(&j);
    let a = dev.address();
    let page = get(a, "/tales/a/");
    assert_eq!(page.status, 200);
    assert!(page.body.contains("title=A"));
    for header in [
        "Content-Type: text/html; charset=utf-8",
        "Cache-Control: no-store",
        "X-Content-Type-Options: nosniff",
    ] {
        assert!(page.head.contains(header), "{header}");
    }
    let query = get(a, "/tales/a/?utm=x");
    assert_eq!(query.body, page.body);
    let redirect = get(a, "/tales/a");
    assert_eq!(redirect.status, 301);
    assert!(redirect.head.contains("Location: /tales/a/"));
    let markdown = get(a, "/tales/a.md");
    assert_eq!(markdown.status, 200);
    assert!(
        markdown
            .head
            .contains("Content-Type: text/markdown; charset=utf-8")
    );
    let missing = get(a, "/no/such/page/");
    assert_eq!(missing.status, 404);
    assert!(
        missing.body.contains("noindex=True"),
        "the site's own 404.html"
    );
    // No listing of a folder: the address of one with no index is just not found.
    assert_eq!(get(a, "/tales/").status, 200);
    assert_eq!(get(a, "/assets/").status, 404);
    dev.stop();
}

#[test]
fn hostile_requests_never_reach_outside_the_site() {
    let j = journal("hostile");
    let dev = start(&j);
    let a = dev.address();
    let port = a.port();
    let settings = "title: Dev Journal";
    for target in [
        "/../agent-tale.yaml",
        "/%2e%2e/%2e%2e/etc/passwd",
        "/..%2fagent-tale.yaml",
        "/tales\\..\\..\\agent-tale.yaml",
        "/%5c..%5cagent-tale.yaml",
        "/a%00.html",
        "/%zz",
        "http://127.0.0.1/agent-tale.yaml",
        "*",
    ] {
        let r = send(
            a,
            &format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        );
        assert_eq!(r.status, 400, "{target}");
        assert!(!r.body.contains(settings), "{target}");
    }
    // The settings file is not in the site: not found, not served.
    let r = get(a, "/agent-tale.yaml");
    assert_eq!(r.status, 404);
    assert!(!r.body.contains(settings));
    // Not HTTP/1.
    assert_eq!(
        send(
            a,
            &format!("GET / HTTP/2.0\r\nHost: 127.0.0.1:{port}\r\n\r\n")
        )
        .status,
        400
    );
    dev.stop();
}

#[test]
fn oversized_headers_are_refused_and_silent_connections_closed() {
    let j = journal("limits");
    let dev = start(&j);
    let a = dev.address();
    let big = format!(
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Big: {}\r\n\r\n",
        a.port(),
        "x".repeat(dev::MAX_HEAD + 10)
    );
    let r = send(a, &big);
    assert_eq!(r.status, 431);
    // Silent: closed after the idle time (300 ms here; 5 seconds in the program).
    assert_eq!(dev::IDLE, Duration::from_secs(5));
    let mut silent = TcpStream::connect(a).unwrap_or_else(|e| panic!("{e}"));
    silent
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap_or_default();
    let started = Instant::now();
    let mut buf = [0u8; 16];
    let n = silent.read(&mut buf).unwrap_or(usize::MAX);
    assert_eq!(n, 0, "closed without an answer");
    assert!(started.elapsed() < Duration::from_secs(3));
    dev.stop();
}

#[test]
fn the_reload_line_is_in_served_html_and_nowhere_else() {
    let j = journal("reload-line");
    let dev = start(&j);
    let a = dev.address();
    for path in ["/", "/tales/a/", "/no/such/"] {
        let body = get(a, path).body;
        assert_eq!(body.matches(dev::RELOAD_LINE).count(), 1, "{path}");
        assert!(body.find(dev::RELOAD_LINE) < body.find("</head>").or(Some(usize::MAX)));
    }
    assert!(!get(a, "/tales/a.md").body.contains("__dev"));
    assert!(
        get(a, "/__dev/reload.js")
            .head
            .contains("Content-Type: text/javascript; charset=utf-8")
    );
    dev.stop();
    // The site in memory, and a built one, hold no trace of it.
    let site = journal::site(&j.0, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(
        site.files
            .iter()
            .all(|f| !String::from_utf8_lossy(&f.bytes).contains("__dev"))
    );
    let out = Temp::new("reload-line-out");
    let options = Options {
        out: Some(out.0.join("site")),
        ..Options::default()
    };
    journal::build(&j.0, &options).unwrap_or_else(|e| panic!("{e:?}"));
    for entry in walk(&out.0) {
        let text = fs::read(&entry).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&text).contains("__dev"),
            "{entry:?}"
        );
    }
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        if entry.path().is_dir() {
            out.extend(walk(&entry.path()));
        } else {
            out.push(entry.path());
        }
    }
    out
}

#[test]
fn a_change_rebuilds_and_the_new_text_is_served() {
    let j = journal("change");
    let dev = start(&j);
    let a = dev.address();
    assert_eq!(state(a).0, 1);
    j.write(
        "tales/a.md",
        "---\ntitle: A\ndate: 2026-04-01\n---\nNew words, longer than before.\n",
    );
    assert!(
        within(Duration::from_secs(2), || state(a).0 == 2),
        "no rebuild within 2 s"
    );
    assert!(get(a, "/tales/a/").body.contains("New words"));
    // A new tale appearing is a change too.
    j.write(
        "tales/c.md",
        "---\ntitle: C\ndate: 2026-04-04\n---\nThird.\n",
    );
    assert!(within(Duration::from_secs(2), || state(a).0 == 3));
    assert_eq!(get(a, "/tales/c/").status, 200);
    dev.stop();
}

#[test]
fn a_broken_tale_keeps_the_last_good_site_and_says_why() {
    let j = journal("broken");
    let dev = start(&j);
    let a = dev.address();
    j.write("tales/a.md", "---\ntitle: A\n---\nNo date now.\n");
    assert!(
        within(Duration::from_secs(2), || state(a)
            .1
            .contains("tales/a.md: date: must be a date")),
        "{}",
        state(a).1
    );
    assert_eq!(state(a).0, 1, "a build with errors does not count");
    assert!(
        get(a, "/tales/a/").body.contains("First words"),
        "the old page is still served"
    );
    j.write(
        "tales/a.md",
        "---\ntitle: A\ndate: 2026-04-01\n---\nFixed.\n",
    );
    assert!(within(Duration::from_secs(2), || state(a).0 == 2));
    assert_eq!(state(a).1, "{\"number\":2,\"problems\":[]}");
    dev.stop();
}

#[test]
fn starting_on_a_broken_journal_serves_the_problems() {
    let j = journal("broken-start");
    j.write("tales/a.md", "---\ntitle: A <b>\n---\nNo date.\n");
    let dev = start(&j);
    let a = dev.address();
    for path in ["/", "/tales/b/", "/anything"] {
        let r = get(a, path);
        assert_eq!(r.status, 503, "{path}");
        assert!(r.body.contains("The journal has problems"));
        assert!(r.body.contains("tales/a.md: date: must be a date"));
        assert!(r.body.contains(dev::RELOAD_LINE));
    }
    assert_eq!(state(a).0, 0);
    j.write(
        "tales/a.md",
        "---\ntitle: A\ndate: 2026-04-01\n---\nFixed.\n",
    );
    assert!(within(Duration::from_secs(2), || state(a).0 == 1));
    assert_eq!(get(a, "/").status, 200);
    dev.stop();
}

#[test]
fn drafts_show_under_dev_and_not_in_a_build() {
    let j = journal("drafts");
    let dev = start(&j);
    let page = get(dev.address(), "/tales/wip/");
    assert_eq!(page.status, 200);
    assert!(page.body.contains("draft=True"));
    assert!(get(dev.address(), "/tales/a/").body.contains("draft=False"));
    dev.stop();
    let site = journal::site(&j.0, &Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(site.get("tales/wip/index.html").is_none());
    assert!(site.get("tales/a/index.html").is_some());
}

#[test]
fn dev_serves_a_redirect_s_page_like_any_other_file() {
    let j = journal("redirect");
    j.write(
        "agent-tale.yaml",
        &format!("{SETTINGS}redirects:\n  - {{from: /posts/a, to: /tales/a/}}\n  - {{from: /old.html, to: /tales/b/}}\n"),
    );
    let dev = start(&j);
    let a = dev.address();
    // dev's own move to the folder's address, then the redirect's page.
    let folder = get(a, "/posts/a");
    assert_eq!(folder.status, 301);
    assert!(folder.head.contains("Location: /posts/a/"));
    let page = get(a, "/posts/a/");
    assert_eq!(page.status, 200);
    assert!(page.head.contains("Content-Type: text/html; charset=utf-8"));
    assert!(
        page.body.contains(
            "<meta http-equiv=\"refresh\" content=\"0; url=https://journal.example/tales/a/\">"
        ),
        "{}",
        page.body
    );
    let old = get(a, "/old.html");
    assert_eq!(old.status, 200);
    assert!(old.body.contains("url=https://journal.example/tales/b/"));
    dev.stop();
}

#[test]
fn a_taken_port_is_said_not_swapped() {
    let j = journal("port");
    let first = start(&j);
    let taken = first.address().port();
    match Dev::start(&j.0, Options::default(), taken, |_| {}) {
        Err(dev::StartError::PortInUse(p)) => assert_eq!(p, taken),
        Err(e) => panic!("{e:?}"),
        Ok(_) => panic!("started on a taken port"),
    }
    first.stop();
}
