//! rust-07a's trial modes, run as the program: the listener answers `GET /healthz` and nothing
//! else, on 127.0.0.1 unless told; and an unsupported processor stops both modes with a sentence,
//! never a panic. The HTTPS check itself needs the network, so it is not run here (the pull
//! request's report shows it run).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_agent-tale-mcp"))
}

/// The listener, on a port the system picks, and the address it says it listens on.
struct Listener {
    child: Child,
    at: String,
}

impl Listener {
    fn start(args: &[&str]) -> Self {
        let mut child = program()
            .args(args)
            .env("PORT", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        let stderr = child.stderr.take().unwrap_or_else(|| panic!("no stderr"));
        let mut line = String::new();
        BufReader::new(stderr)
            .read_line(&mut line)
            .unwrap_or_else(|e| panic!("{e}"));
        let at = line
            .split("http://")
            .nth(1)
            .and_then(|r| r.split(',').next())
            .unwrap_or_else(|| panic!("no address in {line:?}"))
            .to_owned();
        assert!(
            line.contains("a trial (rust-07a), not the remote door"),
            "{line}"
        );
        Self { child, at }
    }

    /// The status line of one request.
    fn ask(&self, method: &str, path: &str) -> String {
        let mut stream = TcpStream::connect(&self.at).unwrap_or_else(|e| panic!("{e}"));
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap_or_else(|e| panic!("{e}"));
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
            self.at
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let mut answer = String::new();
        stream
            .read_to_string(&mut answer)
            .unwrap_or_else(|e| panic!("{e}"));
        answer.lines().next().unwrap_or_default().to_owned()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_trial_listener_answers_healthz_and_nothing_else() {
    let l = Listener::start(&["--trial-listen"]);
    assert!(l.at.starts_with("127.0.0.1:"), "{}", l.at);
    assert_eq!(l.ask("GET", "/healthz"), "HTTP/1.1 200 OK");
    for (method, path) in [
        ("GET", "/"),
        ("POST", "/healthz"),
        ("GET", "/healthz/"),
        ("POST", "/mcp"),
        ("GET", "/mcp"),
        ("GET", "/tales/welcome"),
        ("DELETE", "/healthz"),
    ] {
        assert_eq!(
            l.ask(method, path),
            "HTTP/1.1 401 Unauthorized",
            "{method} {path}"
        );
    }
}

#[test]
fn the_trial_listener_listens_where_it_is_told() {
    let l = Listener::start(&["--trial-listen=127.0.0.1"]);
    assert!(l.at.starts_with("127.0.0.1:"), "{}", l.at);
    assert_eq!(l.ask("GET", "/healthz"), "HTTP/1.1 200 OK");
}

#[test]
fn a_trial_mode_stands_alone_and_a_bad_port_is_refused() {
    for args in [
        vec!["--trial-listen", "--as", "tim"],
        vec!["journal", "--trial-check-https"],
        vec!["--trial-listen="],
    ] {
        let out = program()
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    let out = program()
        .arg("--trial-listen")
        .env("PORT", "http")
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("PORT is 'http', not a port number"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// graviola, built for tests (with debug assertions), reads GRAVIOLA_CPU_DISABLE_<feature> to act
/// as if the processor lacked one. A release build ignores it. With `aes` gone, both modes say
/// the door cannot make secure connections here and stop, with no panic and no request.
#[test]
fn an_unsupported_processor_is_an_error_never_a_panic() {
    for mode in ["--trial-check-https", "--trial-listen"] {
        let out = program()
            .arg(mode)
            .env("GRAVIOLA_CPU_DISABLE_aes", "1")
            .env("PORT", "0")
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode}: {err}");
        assert!(
            err.contains("so the door cannot make secure connections here"),
            "{mode}: {err}"
        );
        assert!(
            !err.contains("panicked") && !err.contains("fault"),
            "{mode}: {err}"
        );
        assert!(
            !err.contains("api.github.com"),
            "{mode}: nothing is asked: {err}"
        );
    }
}
