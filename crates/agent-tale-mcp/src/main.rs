//! `agent-tale-mcp`: the door over MCP, on the writer's own machine (D25). An assistant starts it
//! and talks to it through its standard input and output; it opens no port, and it ends when its
//! standard input closes. With `--remote` it is the remote door instead (rust-07b, rust-07c,
//! `remote.rs`): it listens, and lets in only those the owner listed.
//!
//! Standard output carries the protocol and nothing else. Everything a person might read (help,
//! the version, a problem, a panic) goes to standard error.

#![forbid(unsafe_code)]

mod accounts;
mod apps;
mod check;
mod github;
mod prompts;
mod remote;
mod seal;
mod server;
mod show;
mod signin;
mod wire;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use agent_tale_core::Date;
use agent_tale_door::Door;
use rmcp::ServiceExt;
use rmcp::transport::async_rw::AsyncRwTransport;

use crate::server::{Mode, Pinned, Server};

const HELP: &str = "agent-tale-mcp: the door to a journal, for an assistant on this machine.

Usage:
  agent-tale-mcp [journal folder] [--as <author>] [--read-only]
  agent-tale-mcp --help | --version
  agent-tale-mcp --remote | --remote-check

An assistant starts this program and speaks MCP to it over standard input and output. It opens
no port. It ends when its standard input closes.

Options:
  --as <author>   Every tale and revision is by this author (their slug or name). The tools then
                  take no author, so a caller cannot name another. Recommended: give each
                  assistant's configuration its own author.
  --read-only     Offer only the tools that read.
  --help          Show this help.
  --version       Show the version.

The remote door (docs/door.md, The remote door), each alone, with no journal folder:
  --remote        Listen over plain HTTP, behind a host that gives HTTPS. Sign-in is required:
                  GitHub says who a person is, and only the listed accounts get in. They can
                  read the journal in a repo on GitHub, with the tools and prompts of
                  --read-only. Its settings come from the environment:
                  AGENT_TALE_DOOR_URL, AGENT_TALE_DOOR_GITHUB_CLIENT_ID,
                  AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET, AGENT_TALE_DOOR_ACCOUNTS and
                  AGENT_TALE_DOOR_REPO (required); PORT, AGENT_TALE_DOOR_BRANCH (main),
                  AGENT_TALE_DOOR_COPY (a folder for the copy of the journal; the system's
                  temporary folder), AGENT_TALE_DOOR_LISTEN, AGENT_TALE_DOOR_PROXIES,
                  AGENT_TALE_DOOR_ALLOW, AGENT_TALE_DOOR_LOG_ADDRESSES,
                  AGENT_TALE_DOOR_LOOK (a folder with a look of your own for the sign-in pages).
  --remote-check  Read those settings, try the copy's folder, check this processor, and ask
                  https://api.github.com/zen once, with no token. Listens on nothing.

The journal folder is the current folder unless one is given; it must hold agent-tale.yaml.
Standard output carries the protocol only: this help, the version and every message go to
standard error.
Exit codes: 0 done, 1 the door stopped on a problem, 2 the command was used wrongly.
";

/// The longest line the door reads: a tale of 200 kB, escaped, fits with room to spare.
const MAX_LINE: usize = 4 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Help,
    Version,
    Serve {
        folder: PathBuf,
        as_author: Option<String>,
        read_only: bool,
    },
    /// The remote door, and its check: alone, never with a journal.
    Remote,
    RemoteCheck,
}

/// Read the arguments, by hand. `Err` is what was used wrongly, in one line.
fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut folder: Option<PathBuf> = None;
    let mut as_author = None;
    let mut read_only = false;
    // The remote door stands alone: its journal is a repo on GitHub (rust-07d), and its
    // settings come from the environment.
    if let Some(r) = args
        .iter()
        .find(|a| *a == "--remote" || *a == "--remote-check")
    {
        if args.len() != 1 {
            return Err(format!(
                "{r} takes no journal folder, --as or --read-only: its settings come from the \
                 environment"
            ));
        }
        return Ok(if r == "--remote" {
            Parsed::Remote
        } else {
            Parsed::RemoteCheck
        });
    }
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (arg.as_str(), None),
        };
        match name {
            "--help" | "-h" => return Ok(Parsed::Help),
            "--version" | "-V" => return Ok(Parsed::Version),
            "--as" => {
                let v = inline.or_else(|| rest.next().cloned()).unwrap_or_default();
                if v.trim().is_empty() || v.starts_with("--") {
                    return Err("--as needs an author after it".to_owned());
                }
                as_author = Some(v);
            }
            "--read-only" if inline.is_none() => read_only = true,
            other if other.starts_with('-') => return Err(format!("unknown option {arg}")),
            _ if folder.is_some() => {
                return Err(format!("more than one journal folder given ({arg})"));
            }
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    Ok(Parsed::Serve {
        folder: folder.unwrap_or_else(|| PathBuf::from(".")),
        as_author,
        read_only,
    })
}

/// "Now", in UTC: the one place the clock is read.
fn now() -> Date {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    Date::from_millisecond(ms)
        .unwrap_or_else(|| Date::from_millisecond(0).unwrap_or_else(|| unreachable!()))
}

fn main() -> ExitCode {
    // A panic goes to standard error, never to standard output.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("agent-tale-mcp: stopped by a fault in the program: {info}");
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, as_author, read_only) = match parse(&args) {
        Ok(Parsed::Help) => {
            eprint!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Version) => {
            eprintln!("agent-tale-mcp {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Remote) => return remote::run(),
        Ok(Parsed::RemoteCheck) => return check::run(),
        Ok(Parsed::Serve {
            folder,
            as_author,
            read_only,
        }) => (folder, as_author, read_only),
        Err(wrong) => {
            eprintln!("agent-tale-mcp: {wrong} (see agent-tale-mcp --help)");
            return ExitCode::from(2);
        }
    };
    let door = match Door::open(&folder) {
        Ok(door) => door,
        Err(refusal) => {
            eprintln!("agent-tale-mcp: {}", refusal.message);
            return ExitCode::from(2);
        }
    };
    // --as must name an author with a valid file; the door then writes as their slug, and
    // names them to a caller by their name.
    let as_author = match as_author {
        None => None,
        Some(name) => {
            let authors = match door.list_authors() {
                Ok(a) => a,
                Err(refusal) => {
                    eprintln!("agent-tale-mcp: {}", refusal.message);
                    return ExitCode::from(2);
                }
            };
            match authors.iter().find(|a| a.slug == name || a.name == name) {
                Some(a) => Some(Pinned {
                    slug: a.slug.clone(),
                    name: a.name.clone(),
                }),
                None => {
                    eprintln!(
                        "agent-tale-mcp: --as {name:?}: no author with that slug or name has a \
                         valid file in the journal's authors folder"
                    );
                    return ExitCode::from(2);
                }
            }
        }
    };
    let server = Server::new(
        door,
        Mode {
            as_author,
            read_only,
            remote: false,
        },
        now,
    );
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("agent-tale-mcp: cannot start: {e}");
            return ExitCode::from(1);
        }
    };
    runtime.block_on(serve(server))
}

async fn serve(server: Server) -> ExitCode {
    // Standard input and output, through rmcp's line transport. Not rmcp's `transport-io`
    // feature, which would turn on tokio's networking.
    let transport = AsyncRwTransport::new_server(tokio::io::stdin(), tokio::io::stdout())
        .with_max_line_length(MAX_LINE);
    match server.serve(transport).await {
        Ok(running) => match running.waiting().await {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("agent-tale-mcp: stopped: {e}");
                ExitCode::from(1)
            }
        },
        // Standard input closed before any request: nothing to do.
        Err(rmcp::service::ServerInitializeError::ConnectionClosed(_)) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("agent-tale-mcp: stopped: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_its_arguments() {
        assert_eq!(
            parse(&args(&[])),
            Ok(Parsed::Serve {
                folder: PathBuf::from("."),
                as_author: None,
                read_only: false
            })
        );
        assert_eq!(
            parse(&args(&["j", "--as", "tim", "--read-only"])),
            Ok(Parsed::Serve {
                folder: PathBuf::from("j"),
                as_author: Some("tim".into()),
                read_only: true
            })
        );
        assert_eq!(
            parse(&args(&["--as=ann"])),
            Ok(Parsed::Serve {
                folder: PathBuf::from("."),
                as_author: Some("ann".into()),
                read_only: false
            })
        );
        assert_eq!(parse(&args(&["--help"])), Ok(Parsed::Help));
        assert_eq!(parse(&args(&["--version"])), Ok(Parsed::Version));
        assert!(parse(&args(&["--as"])).is_err());
        assert!(parse(&args(&["--as", "--read-only"])).is_err());
        assert!(parse(&args(&["--port", "1"])).is_err());
        // The remote door, alone only.
        assert_eq!(parse(&args(&["--remote"])), Ok(Parsed::Remote));
        assert_eq!(parse(&args(&["--remote-check"])), Ok(Parsed::RemoteCheck));
        for wrong in [
            vec!["j", "--remote"],
            vec!["--remote", "--as", "tim"],
            vec!["--remote", "--read-only"],
            vec!["--remote-check", "j"],
        ] {
            assert!(
                parse(&args(&wrong)).is_err_and(|e| e.contains("takes no journal folder")),
                "{wrong:?}"
            );
        }
    }

    #[test]
    fn now_is_after_the_project_began() {
        assert!(now().to_string().as_str() > "2026-01-01");
    }
}
