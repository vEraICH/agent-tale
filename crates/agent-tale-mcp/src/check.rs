//! `--remote-check` (rust-07b, rust-07c1): what is right and what is wrong, one line each. It
//! reads the settings, checks the chip, asks <https://api.github.com/zen> once, and asks GitHub
//! about each listed account, with no token. It listens on nothing.
//!
//! This is the only part of the remote door that calls out: the running door never does.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use crate::accounts::{self, Named};
use crate::remote::{PREFIX, Settings, environment, secure_connections_here};

/// Where GitHub answers questions.
const API: &str = "https://api.github.com";
/// The most of one answer that is read. An account's is under 2 KiB.
const MOST_ANSWER: u64 = 64 * 1024;
/// How long one question may take.
const WAIT: Duration = Duration::from_secs(20);

pub fn run() -> ExitCode {
    let mut good = true;
    let mut say = |ok: bool, line: &str| {
        good &= ok;
        // On standard error, as everything this program says.
        eprintln!("{}  {line}", if ok { "ok   " } else { "WRONG" });
    };
    match Settings::from_env() {
        Ok(s) => {
            say(
                true,
                &format!("the settings: the door's address is {}", s.url),
            );
            say(
                true,
                &format!(
                    "it would listen on {}, port {}",
                    if s.all_addresses {
                        "all addresses"
                    } else {
                        "127.0.0.1 only"
                    },
                    s.port
                ),
            );
        }
        Err(wrong) => {
            for w in wrong {
                say(false, &w);
            }
        }
    }
    match secure_connections_here() {
        Ok(()) => say(true, "this processor can make secure connections"),
        Err(why) => {
            say(false, &why);
            eprintln!("agent-tale-mcp: the check is not complete: GitHub was not asked.");
            return ExitCode::from(1);
        }
    }
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(Arc::new(rustls_graviola::default_provider()))
        .build();
    let agent: ureq::Agent = config().https_only(true).tls_config(tls).build().into();
    let zen = format!("{API}/zen");
    match ask(&agent, &zen) {
        Ok((200, _)) => say(
            true,
            &format!(
                "GitHub answered: 200 OK from {zen}, over rustls with graviola and Mozilla's roots"
            ),
        ),
        Ok((status, _)) => say(false, &format!("GitHub answered {status} from {zen}")),
        Err(why) => say(false, &format!("GitHub did not answer {zen}: {why}")),
    }
    // The accounts are read apart from the other settings, so that one with no number, which the
    // door refuses, can still be looked up.
    let setting = environment()
        .into_iter()
        .find(|(k, _)| k.strip_prefix(PREFIX) == Some("ACCOUNTS"))
        .map(|(_, v)| v.trim().to_owned())
        .unwrap_or_default();
    if !setting.is_empty() {
        for named in accounts::read(&setting).named {
            let (ok, line) = account(&agent, API, &named);
            say(ok, &line);
        }
    }
    if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Every question's rules: no redirect is followed, so an answer only comes from where it was
/// asked, and none may take for ever.
fn config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(WAIT))
        .http_status_as_error(false)
}

/// Ask once: the status and, at most [`MOST_ANSWER`], the answer.
fn ask(agent: &ureq::Agent, url: &str) -> Result<(u16, Vec<u8>), String> {
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let answer = response
        .body_mut()
        .with_config()
        .limit(MOST_ANSWER)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    Ok((status, answer))
}

/// What GitHub says of one account, as a line for the owner.
fn account(agent: &ureq::Agent, api: &str, named: &Named) -> (bool, String) {
    let Named { login, number } = named;
    // The login passed GitHub's rule, so it is safe in an address.
    let (status, answer) = match ask(agent, &format!("{api}/users/{login}")) {
        Ok(answered) => answered,
        Err(why) => return (false, format!("GitHub did not answer about {login}: {why}")),
    };
    let found = serde_json::from_slice::<serde_json::Value>(&answer)
        .ok()
        .and_then(|v| v.get("id")?.as_u64());
    match (status, found, *number) {
        (200, Some(id), None) => (
            false,
            format!("{login} has no account number: write {login}:{id}=…"),
        ),
        (200, Some(id), Some(n)) if id == n => (true, format!("{login} is GitHub account {n}")),
        // Never "write the new number": someone else may have taken the name.
        (200, Some(id), Some(n)) => (
            false,
            format!(
                "{login} is now GitHub account {id}, not {n}. The door goes by the number, so it \
                 lets in account {n}. Change it only if {id} is the person you mean"
            ),
        ),
        (200, None, _) => (
            false,
            format!("GitHub's answer about {login} held no account number"),
        ),
        (404, _, None) => (
            false,
            format!("GitHub has no account named {login}: check how it is written"),
        ),
        (404, _, Some(n)) => (
            false,
            format!(
                "nobody on GitHub is named {login} now: account {n} may have been renamed. The \
                 door still goes by the number; write the new login"
            ),
        ),
        (403 | 429, ..) => (
            false,
            format!(
                "GitHub would not say who {login} is ({status}): it takes only so many questions \
                 an hour with no token. Try again later"
            ),
        ),
        _ => (
            false,
            format!("GitHub did not say who {login} is ({status})"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    use super::*;

    /// A stand-in for GitHub on this machine: it gives `answer` to each request, and tells the
    /// request's first line.
    fn stand_in(answer: String) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let at = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
        let (tell, asked) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
                let first = lines.next().unwrap_or_default();
                for line in lines {
                    if line.is_empty() {
                        break;
                    }
                }
                let _ = tell.send(first);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (format!("http://{at}"), asked)
    }

    fn reply(status: &str, extra: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn line(answer: String, number: Option<u64>) -> (bool, String) {
        let (api, asked) = stand_in(answer);
        let agent: ureq::Agent = config().proxy(None).build().into();
        let named = Named {
            login: "ann-gh".into(),
            number,
        };
        let said = account(&agent, &api, &named);
        let first = asked
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_default();
        assert_eq!(first, "GET /users/ann-gh HTTP/1.1");
        said
    }

    #[test]
    fn each_answer_about_an_account_gets_its_own_line() {
        let ann = || reply("200 OK", "", r#"{"login":"ann-gh","id":12345}"#);
        assert_eq!(
            line(ann(), Some(12345)),
            (true, "ann-gh is GitHub account 12345".into())
        );
        assert_eq!(
            line(ann(), None),
            (
                false,
                "ann-gh has no account number: write ann-gh:12345=…".into()
            )
        );
        let none = || reply("404 Not Found", "", r#"{"message":"Not Found"}"#);
        for (answer, number, wanted) in [
            (ann(), Some(7), "is now GitHub account 12345, not 7"),
            (none(), Some(7), "nobody on GitHub is named ann-gh now"),
            (none(), None, "GitHub has no account named ann-gh"),
            (
                reply("403 Forbidden", "", "{}"),
                Some(7),
                "would not say who ann-gh is (403)",
            ),
            (
                reply("500 Oops", "", "{}"),
                Some(7),
                "did not say who ann-gh is (500)",
            ),
            (
                reply("200 OK", "", "<html>"),
                Some(7),
                "held no account number",
            ),
        ] {
            let (ok, said) = line(answer, number);
            assert!(!ok && said.contains(wanted), "{wanted:?}: {said}");
        }
    }

    #[test]
    fn no_redirect_is_followed_and_a_long_answer_is_not_read() {
        let (elsewhere, asked_elsewhere) =
            stand_in(reply("200 OK", "", r#"{"login":"ann-gh","id":7}"#));
        let moved = reply(
            "301 Moved Permanently",
            &format!("Location: {elsewhere}/users/ann-gh\r\n"),
            "",
        );
        let (ok, said) = line(moved, Some(7));
        assert!(!ok && said.contains("(301)"), "{said}");
        assert!(
            asked_elsewhere
                .recv_timeout(Duration::from_millis(300))
                .is_err(),
            "the redirect was followed"
        );
        let long = format!(r#"{{"id":7,"bio":"{}"}}"#, "a".repeat(70 * 1024));
        let (ok, said) = line(reply("200 OK", "", &long), Some(7));
        assert!(
            !ok && said.contains("GitHub did not answer about ann-gh"),
            "{said}"
        );
    }
}
