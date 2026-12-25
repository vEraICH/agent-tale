//! The remote door (rust-07b, rust-07c, rust-07d1): `agent-tale-mcp --remote`. It listens, it
//! limits, it lets in only those the owner listed, once GitHub has said who they are, and behind
//! sign-in it lets them read the journal (`remote/reading.rs`). Nothing is written yet.
//!
//! - Plain HTTP/1.1 only, on 127.0.0.1 unless all addresses are asked for in words. The host in
//!   front gives HTTPS: the program never holds a certificate (D49).
//! - These paths and nothing else: `GET /healthz`; the MCP endpoint, `/mcp`, served by rmcp's
//!   Streamable HTTP service **behind the sign-in check, which runs before any MCP code**; the
//!   protected resource metadata (RFC 9728); and the sign-in paths (`remote/oauth.rs`).
//!   Everything else: 404 or 405.
//! - Sign-in is one seam, `who`: "is this token valid, and whose is it?". It asks the store of
//!   sign-ins (`signin.rs`), which only a finished sign-in fills. Nothing switches it off.
//! - Limits on size, time, connections and rate, with counters in a bounded amount of memory.
//! - No MCP sessions: every request is served on its own, so there is no session to keep or to
//!   take over.
//! - It writes one line per request to standard error: method, path, status. No address, header,
//!   token or body, unless an address is asked for.
//!
//! It calls out only to GitHub (`github.rs`): to sign someone in, to read the journal's repo, and
//! for `--remote-check`.

mod description;
mod fetch;
pub(crate) mod giveback;
#[cfg(test)]
mod giveback_tests;
mod look;
mod oauth;
mod pages;
mod reading;
#[cfg(test)]
mod reading_tests;
#[cfg(test)]
mod signin_tests;
mod writing;
#[cfg(test)]
mod writing_tests;

pub use reading::can_write;

use std::collections::HashMap;
use std::convert::Infallible;
use std::hash::Hash;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{self, HeaderValue};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use crate::accounts::{self, Account};
use crate::github::{self, GitHub};
use crate::seal::{Sealer, Secret};
use crate::signin::{Caller, SignIns};

/// The one MCP path. The public address must end in it.
pub const MCP_PATH: &str = "/mcp";
/// The protected resource metadata, at the well-known path and with the MCP path added.
pub const METADATA_PATH: &str = "/.well-known/oauth-protected-resource";
/// The settings' prefix; `PORT` is the host's own, and has none.
pub const PREFIX: &str = "AGENT_TALE_DOOR_";

// ─── The settings ───

/// The remote door's settings, from the environment, where a container host sets them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The door's public address, `https://<host>/mcp`, in its one spelling: the origin and the
    /// path, however the owner wrote it. It is what the door says its resource is.
    pub url: String,
    /// `https://<host>`: the door's own origin, and its issuer.
    pub origin: String,
    pub port: u16,
    /// Listen on all addresses, not only 127.0.0.1.
    pub all_addresses: bool,
    /// How many proxies stand in front, whose `X-Forwarded-For` is trusted; 0 reads none.
    pub proxies: usize,
    /// Address ranges allowed to reach the MCP endpoint; empty lets every address try.
    pub allow: Vec<Net>,
    /// Add the caller's address to the log line.
    pub log_addresses: bool,
    /// The GitHub App's client id.
    pub client_id: String,
    /// The GitHub App's client secret.
    pub client_secret: Secret,
    /// Who may sign in, and as which authors.
    pub accounts: Vec<Account>,
    /// How the sign-in pages look: the door's own, or the owner's folder, read with the rest.
    pub look: look::Look,
    /// The journal's repo on GitHub, `owner/name`. Not a secret, but never printed: it may be
    /// private, and it holds a login.
    pub repo: Secret,
    /// The branch the tales are read from.
    pub branch: String,
    /// The folder the door may write its copy of the journal in.
    pub copy: PathBuf,
}

const KNOWN: [&str; 12] = [
    "URL",
    "GITHUB_CLIENT_ID",
    "GITHUB_CLIENT_SECRET",
    "ACCOUNTS",
    "LISTEN",
    "PROXIES",
    "ALLOW",
    "LOG_ADDRESSES",
    "LOOK",
    "REPO",
    "BRANCH",
    "COPY",
];

/// The environment as text. A value that is not text is read with marks where it is broken, which
/// no setting accepts: it is never a panic that would print it.
pub fn environment() -> Vec<(String, String)> {
    std::env::vars_os()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

impl Settings {
    /// Read them. `vars` is every variable of the environment. Each problem is one sentence,
    /// naming the setting and never repeating its value.
    pub fn read(vars: &[(String, String)]) -> Result<Self, Vec<String>> {
        let get = |name: &str| {
            vars.iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.trim().to_owned())
        };
        let mut wrong = Vec::new();
        for (k, _) in vars {
            if let Some(rest) = k.strip_prefix(PREFIX)
                && !KNOWN.contains(&rest)
            {
                wrong.push(format!(
                    "{k} is not a setting of the remote door (they are {})",
                    KNOWN.map(|n| format!("{PREFIX}{n}")).join(", ")
                ));
            }
        }
        let (url, origin) = match get(&format!("{PREFIX}URL")) {
            None => {
                wrong.push(format!(
                    "{PREFIX}URL is not set: give the door's public address, such as \
                     https://<the door's host>{MCP_PATH}"
                ));
                (String::new(), String::new())
            }
            Some(u) => match public_url(&u) {
                Ok(origin) => (format!("{origin}{MCP_PATH}"), origin),
                Err(why) => {
                    wrong.push(format!("{PREFIX}URL {why}"));
                    (String::new(), String::new())
                }
            },
        };
        let port = match get("PORT") {
            None => 8787,
            Some(p) => p.parse::<u16>().unwrap_or_else(|_| {
                wrong.push("PORT is not a port number (0 to 65535)".to_owned());
                0
            }),
        };
        let all_addresses = match get(&format!("{PREFIX}LISTEN")).as_deref() {
            None | Some("localhost") => false,
            Some("all-addresses") => true,
            Some(_) => {
                wrong.push(format!(
                    "{PREFIX}LISTEN must be localhost (the default) or all-addresses"
                ));
                false
            }
        };
        let proxies = match get(&format!("{PREFIX}PROXIES")) {
            None => 0,
            Some(p) => match p.parse::<usize>() {
                Ok(n) if n <= 9 => n,
                _ => {
                    wrong.push(format!(
                        "{PREFIX}PROXIES must be how many proxies stand in front, 0 to 9"
                    ));
                    0
                }
            },
        };
        let allow = match get(&format!("{PREFIX}ALLOW")) {
            None => Vec::new(),
            Some(list) if list.is_empty() => Vec::new(),
            Some(list) => {
                let mut nets = Vec::new();
                for (i, part) in list.split(',').map(str::trim).enumerate() {
                    match Net::parse(part) {
                        Some(n) => nets.push(n),
                        None => wrong.push(format!(
                            "{PREFIX}ALLOW: its entry {} is not an address range such as \
                             160.79.104.0/21",
                            i + 1
                        )),
                    }
                }
                nets
            }
        };
        let log_addresses = match get(&format!("{PREFIX}LOG_ADDRESSES")).as_deref() {
            None | Some("no") => false,
            Some("yes") => true,
            Some(_) => {
                wrong.push(format!("{PREFIX}LOG_ADDRESSES must be yes or no"));
                false
            }
        };
        let mut needed = |name: &str, give: &str| {
            let value = get(&format!("{PREFIX}{name}")).filter(|v| !v.is_empty());
            if value.is_none() {
                wrong.push(format!("{PREFIX}{name} is not set: give {give}"));
            }
            value
        };
        let client_id = needed("GITHUB_CLIENT_ID", "your GitHub App's client id");
        let client_secret = needed("GITHUB_CLIENT_SECRET", "your GitHub App's client secret");
        let accounts = needed(
            "ACCOUNTS",
            "who may sign in, as login:account-number=author, such as ann-gh:12345=ann",
        );
        let client_id = client_id.unwrap_or_default();
        if !client_id.is_empty()
            && (client_id.len() > 100
                || !client_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')))
        {
            wrong.push(format!(
                "{PREFIX}GITHUB_CLIENT_ID must be the client id alone: letters, digits, dots and \
                 hyphens"
            ));
        }
        let client_secret = client_secret.unwrap_or_default();
        if client_secret.len() > 200 || !client_secret.bytes().all(|b| b.is_ascii_graphic()) {
            wrong.push(format!(
                "{PREFIX}GITHUB_CLIENT_SECRET must be the client secret alone, with no spaces or \
                 line breaks in it"
            ));
        }
        let accounts = accounts.map_or_else(Vec::new, |setting| {
            let listed = accounts::read(&setting);
            wrong.extend(
                listed
                    .wrong
                    .iter()
                    .map(|why| format!("{PREFIX}ACCOUNTS: {why}")),
            );
            listed.accounts
        });
        let look = match get(&format!("{PREFIX}LOOK")).filter(|v| !v.is_empty()) {
            None => look::Look::built_in(),
            Some(folder) => look::Look::read(Path::new(&folder)).unwrap_or_else(|why| {
                wrong.push(format!("{PREFIX}LOOK: {why}"));
                look::Look::built_in()
            }),
        };
        let repo = get(&format!("{PREFIX}REPO")).filter(|v| !v.is_empty());
        let repo = match repo {
            None => {
                wrong.push(format!(
                    "{PREFIX}REPO is not set: give the journal's repo on GitHub, as owner/name"
                ));
                String::new()
            }
            Some(repo) => {
                if !github::is_repo_name(&repo) {
                    wrong.push(format!(
                        "{PREFIX}REPO must be owner/name, as GitHub writes a repo's name, with no \
                         address around it"
                    ));
                }
                repo
            }
        };
        let branch = get(&format!("{PREFIX}BRANCH"))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "main".to_owned());
        if !github::is_branch_name(&branch) {
            wrong.push(format!("{PREFIX}BRANCH is not a name a branch can have"));
        }
        // The door's own branches are `tale/…`: the journal's can never be one of them.
        if branch == "tale" || branch.starts_with("tale/") {
            wrong.push(format!(
                "{PREFIX}BRANCH must not be tale or start with tale/: the door makes its own \
                 branches there"
            ));
        }
        let copy = match get(&format!("{PREFIX}COPY")).filter(|v| !v.is_empty()) {
            Some(folder) => {
                let folder = PathBuf::from(folder);
                if !folder.is_absolute() || !folder.is_dir() {
                    wrong.push(format!(
                        "{PREFIX}COPY must be the full path of a folder that is there"
                    ));
                }
                folder
            }
            None => {
                let folder = std::env::temp_dir();
                if !folder.is_absolute() || !folder.is_dir() {
                    wrong.push(format!(
                        "{PREFIX}COPY is not set, and the system's temporary folder is not there: \
                         name a folder the door may write in"
                    ));
                }
                folder
            }
        };
        if wrong.is_empty() {
            Ok(Self {
                url,
                origin,
                port,
                all_addresses,
                proxies,
                allow,
                log_addresses,
                client_id,
                client_secret: Secret::new(client_secret),
                accounts,
                look,
                repo: Secret::new(repo),
                branch,
                copy,
            })
        } else {
            Err(wrong)
        }
    }

    pub fn from_env() -> Result<Self, Vec<String>> {
        Self::read(&environment())
    }

    /// Does this name the door's resource? Its address exactly, forgiving only the case of the
    /// scheme and of the host, and a `:443`, which says what `https` says already.
    pub fn is_address(&self, resource: &str) -> bool {
        let Some((scheme, rest)) = resource.split_once("://") else {
            return false;
        };
        let Some(authority) = rest.strip_suffix(MCP_PATH) else {
            return false;
        };
        let authority = authority.strip_suffix(":443").unwrap_or(authority);
        let ours = self.origin.strip_prefix("https://").unwrap_or_default();
        scheme.eq_ignore_ascii_case("https") && authority.eq_ignore_ascii_case(ours)
    }

    /// Where the metadata about this resource is, for `WWW-Authenticate`.
    pub fn metadata_url(&self) -> String {
        format!("{}{METADATA_PATH}{MCP_PATH}", self.origin)
    }

    fn listen_on(&self) -> SocketAddr {
        let ip = if self.all_addresses {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        };
        SocketAddr::new(ip, self.port)
    }
}

/// Check a public address and give its origin: `https://`, a host, an optional port, the path
/// `/mcp`, and nothing else (no user, query or fragment).
fn public_url(url: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or("must start with https://: the host in front of the door gives HTTPS")?;
    if rest.contains(['?', '#', '@', ' ', '\\']) {
        return Err(
            "must be only https://, a host and the path, with no user, query or fragment"
                .to_owned(),
        );
    }
    let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let path = format!("/{path}");
    if path != MCP_PATH {
        return Err(format!(
            "must end in the door's path, {MCP_PATH}, such as https://<the door's host>{MCP_PATH}"
        ));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || authority.starts_with('[') => {
            if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) || p.parse::<u16>().is_err() {
                return Err("has a port that is not a number".to_owned());
            }
            (h, Some(p))
        }
        _ => (authority, None),
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'))
    {
        return Err("has no host, or a host with letters a host cannot have".to_owned());
    }
    let host = host.to_ascii_lowercase();
    Ok(match port.and_then(|p| p.parse::<u16>().ok()) {
        Some(p) if p != 443 => format!("https://{host}:{p}"),
        _ => format!("https://{host}"),
    })
}

/// An address range, such as 160.79.104.0/21, or one address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Net {
    base: IpAddr,
    bits: u8,
}

impl Net {
    pub fn parse(text: &str) -> Option<Self> {
        let (addr, bits) = match text.split_once('/') {
            Some((a, b)) => (a, Some(b)),
            None => (text, None),
        };
        let base: IpAddr = addr.trim().parse().ok()?;
        let max = if base.is_ipv4() { 32 } else { 128 };
        let bits = match bits {
            None => max,
            Some(b) => b.trim().parse::<u8>().ok().filter(|&b| b <= max)?,
        };
        Some(Self { base, bits })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.base, plain(ip)) {
            (IpAddr::V4(n), IpAddr::V4(a)) => {
                let mask = u32::MAX.checked_shl(32 - u32::from(self.bits)).unwrap_or(0);
                u32::from(n) & mask == u32::from(a) & mask
            }
            (IpAddr::V6(n), IpAddr::V6(a)) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.bits))
                    .unwrap_or(0);
                u128::from(n) & mask == u128::from(a) & mask
            }
            _ => false,
        }
    }
}

/// An IPv4 address that arrived as IPv6 (`::ffff:a.b.c.d`) is the IPv4 address.
fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// Who a count by address is for: an IPv4 address, or an IPv6 /64, which is what one connection
/// is commonly given. Every count by address takes this and not an address, so none can count the
/// whole of an IPv6 address by mistake. The allowed ranges and the log see the address itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Counted(IpAddr);

impl Counted {
    fn of(ip: IpAddr) -> Self {
        Self(match plain(ip) {
            IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & (u128::MAX << 64))),
            v4 => v4,
        })
    }
}

// ─── The limits ───

/// Every limit, with its number. [`Limits::DEFAULT`] is the door's; tests use smaller ones.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// A request's body. A tale's text is at most 200 KiB (the door's own limit), and JSON's
    /// escaping can double it; 512 KiB leaves room for its other fields.
    pub body_bytes: usize,
    /// All of a request's headers together.
    pub header_bytes: usize,
    /// How many headers a request may have.
    pub headers: usize,
    /// How long a request's headers may take to arrive, and how long an idle connection is kept:
    /// hyper starts this clock whenever it waits for a request's headers.
    pub header_time: Duration,
    /// How long one request may take, once its headers are in: answered 503 after it.
    pub request_time: Duration,
    /// How many connections at once, in all.
    pub connections: usize,
    /// How many connections at once from one address (not applied behind a proxy, where every
    /// connection comes from the proxy).
    pub connections_per_address: usize,
    /// Requests per minute from one address.
    pub per_address_per_minute: u32,
    /// Requests per minute in all.
    pub all_per_minute: u32,
    /// Requests to the MCP endpoint per minute from one signed-in account, over all its tokens.
    /// They count against nothing else.
    pub per_account_per_minute: u32,
    /// The most addresses counted at once; beyond it, new addresses share one count.
    pub addresses_counted: usize,
    /// How long requests in hand may take to finish when the host asks the door to stop.
    pub stop_time: Duration,
    /// The body of a sign-in form, and of a request to `/token`.
    pub form_bytes: usize,
    /// How long such a body may take to arrive.
    pub form_time: Duration,
    /// Requests per minute from one address to the sign-in pages and metadata, which cost
    /// nothing. There is no count in all: a crowd must not stop everyone's.
    pub pages_per_minute: u32,
    /// Requests per minute from one address to `/token`, with no count in all either.
    pub tokens_per_minute: u32,
    /// Returns from GitHub per minute that make the door call GitHub, from one address.
    pub callbacks_per_address: u32,
    /// And in all.
    pub callbacks_in_all: u32,
    /// A look's big files (all over 8 KB but the stylesheet), together, per minute in all. When
    /// it is spent a page does without: the system's font, a picture missing.
    pub big_files_per_minute: u32,
    /// Refreshes of one sign-in per minute.
    pub refreshes_per_minute: u32,
    /// Calls to GitHub at once: each takes a thread that waits.
    pub github_at_once: usize,
    /// How long one more waits for its turn before it is told 503.
    pub github_wait: Duration,
    /// All the time a sign-in or a refresh has to hear from GitHub, waiting included.
    pub github_time: Duration,
    /// How long GitHub's answer to "may this account read?" is used again.
    pub fresh: Duration,
    /// Those questions to GitHub at once, apart from the sign-ins' calls.
    pub checks_at_once: usize,
    /// Calls to GitHub at once for fetching the journal, apart from the sign-ins' calls.
    pub fetches_at_once: usize,
    /// Readings of the journal at once, for the whole door.
    pub readings_at_once: usize,
    /// How long a call waits for a fetch, from its start, before it is told to try again. The
    /// fetch goes on.
    pub fetch_wait: Duration,
    /// The most a journal may be.
    pub bounds: fetch::Bounds,
    /// Writes to GitHub at once, for the whole door: the next waits.
    pub writes_at_once: usize,
    /// All the time one write has, its wait for that turn included.
    pub write_time: Duration,
    /// Writes a minute by one account.
    pub writes_per_minute: u32,
    /// Writes an hour by one account.
    pub writes_per_hour: u32,
    /// Tales that may wait at once, for the whole journal.
    pub waiting_at_once: usize,
    /// GitHub's tokens that may wait to be given back: one more is left to run out.
    pub give_back_queue: usize,
}

impl Limits {
    pub const DEFAULT: Self = Self {
        body_bytes: 512 * 1024,
        header_bytes: 16 * 1024,
        headers: 64,
        header_time: Duration::from_secs(10),
        request_time: Duration::from_secs(30),
        connections: 64,
        connections_per_address: 8,
        per_address_per_minute: 60,
        all_per_minute: 600,
        per_account_per_minute: 120,
        addresses_counted: 4096,
        stop_time: Duration::from_secs(5),
        form_bytes: 8 * 1024,
        form_time: Duration::from_secs(5),
        pages_per_minute: 60,
        tokens_per_minute: 60,
        callbacks_per_address: 10,
        callbacks_in_all: 120,
        big_files_per_minute: 60,
        refreshes_per_minute: 10,
        github_at_once: 4,
        github_wait: Duration::from_secs(1),
        github_time: Duration::from_secs(8),
        fresh: Duration::from_secs(10),
        checks_at_once: 4,
        fetches_at_once: 8,
        readings_at_once: 2,
        // Within the request time.
        fetch_wait: Duration::from_secs(20),
        bounds: fetch::Bounds::DEFAULT,
        writes_at_once: 1,
        // Within the request time.
        write_time: Duration::from_secs(20),
        writes_per_minute: 5,
        writes_per_hour: 30,
        waiting_at_once: 20,
        give_back_queue: 64,
    };
}

/// Requests per minute, per key and in all, in fixed windows of a minute. Its memory is bounded:
/// at most `keys` keys, and the rest share one count, or are not counted at all (for what costs
/// nothing to answer). Two count `/mcp` and `/healthz` by address (with allowed ranges set, the
/// addresses outside them apart) and one by signed-in account; the sign-in paths have three of
/// their own.
struct Rate<K> {
    per_key: u32,
    all: u32,
    keys: usize,
    /// How long a window lasts: a minute, unless said.
    window: Duration,
    /// When `keys` are counted already, a new one passes uncounted.
    free_when_full: bool,
    state: Mutex<RateState<K>>,
}

struct RateState<K> {
    window: Instant,
    all: u32,
    per: HashMap<K, u32>,
    others: u32,
}

impl<K: Eq + Hash> Rate<K> {
    fn new(per_key: u32, all: u32, keys: usize) -> Self {
        Self {
            per_key,
            all,
            keys,
            window: Duration::from_secs(60),
            free_when_full: false,
            state: Mutex::new(RateState {
                window: Instant::now(),
                all: 0,
                per: HashMap::new(),
                others: 0,
            }),
        }
    }

    /// By key only, and never a refusal for what others sent.
    fn by_key_only(per_key: u32, keys: usize) -> Self {
        Self {
            free_when_full: true,
            ..Self::new(per_key, u32::MAX, keys)
        }
    }

    /// The same counts, over windows this long.
    fn every(self, window: Duration) -> Self {
        Self { window, ..self }
    }

    /// Count one request for `key`; `Err(seconds)` until the window ends when over a limit.
    fn take(&self, key: K) -> Result<(), u64> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if now.duration_since(s.window) >= self.window {
            s.window = now;
            s.all = 0;
            s.per.clear();
            s.others = 0;
        }
        let wait = (self
            .window
            .saturating_sub(now.duration_since(s.window))
            .as_secs())
        .max(1);
        if s.all >= self.all {
            return Err(wait);
        }
        let full = s.per.len() >= self.keys;
        let count = match s.per.get_mut(&key) {
            Some(c) => c,
            None if full && self.free_when_full => return Ok(()),
            None if full => &mut s.others,
            None => s.per.entry(key).or_insert(0),
        };
        if *count >= self.per_key {
            return Err(wait);
        }
        *count += 1;
        s.all = s.all.saturating_add(1);
        Ok(())
    }
}

/// Connections open now, in all and per address. An entry goes when its count reaches 0, so the
/// map holds at most `connections` addresses.
struct Open {
    limits: Limits,
    per_address: bool,
    state: Mutex<(usize, HashMap<Counted, usize>)>,
}

/// One connection's place; it is given back when dropped.
struct Place {
    open: Arc<Open>,
    ip: Counted,
}

impl Open {
    fn take(self: &Arc<Self>, ip: Counted) -> Option<Place> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.0 >= self.limits.connections {
            return None;
        }
        let here = s.1.get(&ip).copied().unwrap_or(0);
        if self.per_address && here >= self.limits.connections_per_address {
            return None;
        }
        s.0 += 1;
        s.1.insert(ip, here + 1);
        Some(Place {
            open: Arc::clone(self),
            ip,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut s = self
            .open
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        s.0 = s.0.saturating_sub(1);
        if let Some(n) = s.1.get_mut(&self.ip) {
            *n -= 1;
            if *n == 0 {
                s.1.remove(&self.ip);
            }
        }
    }
}

// ─── Sign-in: the one seam ───

/// The bearer token of a request, if it has one in the `Authorization` header (the only place a
/// token is read: not a query, a cookie or any other header). Two such headers are none.
fn bearer(request: &Request<Incoming>) -> Option<&str> {
    let mut values = request.headers().get_all(header::AUTHORIZATION).iter();
    let (Some(value), None) = (values.next(), values.next()) else {
        return None;
    };
    let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

// ─── The door ───

type Body = BoxBody<Bytes, Infallible>;

struct Door {
    settings: Settings,
    limits: Limits,
    /// The count of those who may call: every address, or those in the allowed ranges.
    rate: Rate<Counted>,
    /// The count of the addresses outside the allowed ranges, on the paths open to them.
    outside: Rate<Counted>,
    /// The count of each signed-in account.
    signed_in: Rate<u64>,
    /// The sign-in pages and metadata, by address.
    pages: Rate<Counted>,
    /// `/token`, by address.
    tokens: Rate<Counted>,
    /// The returns from GitHub that cost a call, by address and in all.
    callbacks: Rate<Counted>,
    /// The look's files big enough to matter: a count in all, for everyone together.
    big_files: Rate<()>,
    /// How many sign-ins have gone on to GitHub: it orders a browser's sign-in cookies.
    begun: std::sync::atomic::AtomicU64,
    /// Shared with the task that refreshes GitHub's token.
    sign_ins: Arc<Mutex<SignIns>>,
    github: Arc<GitHub>,
    /// Where GitHub's tokens wait to be given back.
    give_back: giveback::Queue,
    /// What empties it, until the serving door takes it.
    giver: Mutex<Option<giveback::Worker>>,
    /// Its key is new at each start, so a restart undoes everything sealed before.
    sealer: Sealer,
    /// The sign-in pages and their look.
    frame: pages::Frame,
    /// What sealed values' ages are counted from.
    started: Instant,
    /// Seconds the tests say have passed besides.
    #[cfg(test)]
    skew: std::sync::atomic::AtomicU64,
    log: Log,
    /// The journal, as the signed-in read it. The service holds it too; the tests move its
    /// clock.
    #[cfg(test)]
    library: Arc<reading::Library>,
    mcp: StreamableHttpService<reading::Reading, NeverSessionManager>,
}

/// A test's door takes its folder with it.
#[cfg(test)]
impl Drop for Door {
    fn drop(&mut self) {
        let name = self.settings.copy.file_name().and_then(|n| n.to_str());
        if name.is_some_and(|n| n.starts_with(tests::TEST_FOLDERS)) {
            let _ = std::fs::remove_dir_all(&self.settings.copy);
        }
    }
}

/// Where the door's lines go: standard error. Tests keep them, to look for what must never be
/// written.
#[derive(Clone)]
pub struct Log(Arc<dyn Fn(&str) + Send + Sync>);

impl Log {
    fn standard_error() -> Self {
        Self(Arc::new(|line| eprintln!("{line}")))
    }

    fn say(&self, line: &str) {
        (self.0)(line);
    }
}

/// A short answer. Every refusal also closes the connection, so a sender cannot hold its place
/// by trickling a body the door never reads.
fn text(status: StatusCode, body: &'static str) -> Response<Body> {
    let mut r = Response::new(Full::new(Bytes::from_static(body.as_bytes())).boxed());
    *r.status_mut() = status;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    if !status.is_success() {
        r.headers_mut()
            .insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    r
}

/// A request's answer within the request time, or 503.
async fn in_time(
    limit: Duration,
    answer: impl std::future::Future<Output = Response<Body>>,
) -> Response<Body> {
    tokio::time::timeout(limit, answer)
        .await
        .unwrap_or_else(|_| text(StatusCode::SERVICE_UNAVAILABLE, ""))
}

fn too_many(seconds: u64) -> Response<Body> {
    let mut r = text(StatusCode::TOO_MANY_REQUESTS, "");
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    r
}

fn not_allowed(allow: &'static str) -> Response<Body> {
    let mut r = text(StatusCode::METHOD_NOT_ALLOWED, "");
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(allow));
    r
}

impl Door {
    /// The error is why the door cannot start.
    fn new(settings: Settings, limits: Limits, github: GitHub, log: Log) -> Result<Self, String> {
        let host = settings.origin.trim_start_matches("https://").to_owned();
        let config = StreamableHttpServerConfig::default()
            .with_allowed_hosts([host])
            .with_allowed_origins([settings.origin.clone()])
            .with_max_request_body_bytes(limits.body_bytes)
            .with_json_response(true)
            .with_legacy_session_mode(false);
        let folder = reading::own_folder(&settings.copy, settings.port)
            .map_err(|why| format!("{PREFIX}COPY: {why}"))?;
        let sealer = Sealer::new().ok_or("the system gives no random numbers")?;
        let (give_back, giver) = giveback::queue(limits.give_back_queue, log.clone());
        let github = Arc::new(github.giving_back_to(give_back.clone()));
        let sign_ins: Arc<Mutex<SignIns>> = Arc::default();
        let library = Arc::new(reading::Library::new(
            Arc::clone(&github),
            Arc::clone(&sign_ins),
            settings.repo.expose().to_owned(),
            settings.branch.clone(),
            folder,
            limits,
            log.clone(),
        ));
        #[cfg(test)]
        let kept = Arc::clone(&library);
        let writing = writing::Writing::new(Arc::clone(&library), limits, accounts::MOST);
        let reading = reading::Reading::new(library, writing);
        let mcp = StreamableHttpService::new(
            move || Ok(reading.clone()),
            Arc::new(NeverSessionManager::default()),
            config,
        );
        let by_address = || {
            Rate::new(
                limits.per_address_per_minute,
                limits.all_per_minute,
                limits.addresses_counted,
            )
        };
        let free = |per_key| Rate::by_key_only(per_key, limits.addresses_counted);
        Ok(Self {
            rate: by_address(),
            outside: by_address(),
            pages: free(limits.pages_per_minute),
            tokens: free(limits.tokens_per_minute),
            callbacks: Rate::new(
                limits.callbacks_per_address,
                limits.callbacks_in_all,
                limits.addresses_counted,
            ),
            big_files: Rate::new(limits.big_files_per_minute, limits.big_files_per_minute, 1),
            begun: std::sync::atomic::AtomicU64::new(0),
            // Only listed accounts sign in, so there are never more keys than these.
            signed_in: Rate::new(limits.per_account_per_minute, u32::MAX, accounts::MOST),
            sign_ins,
            github,
            give_back,
            giver: Mutex::new(Some(giver)),
            sealer,
            frame: pages::Frame::new(&settings.origin, settings.look.clone()),
            started: Instant::now(),
            #[cfg(test)]
            skew: std::sync::atomic::AtomicU64::new(0),
            log,
            settings,
            limits,
            #[cfg(test)]
            library: kept,
            mcp,
        })
    }

    /// Is this token valid, and whose is it? The one place it is decided, before any MCP code:
    /// a hash and one lookup.
    fn who(&self, token: Option<&str>) -> Option<Caller> {
        self.sign_ins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .whose(token?, Instant::now())
    }

    /// Who is asking, as far as can be trusted: the connection's address, or behind N proxies
    /// the Nth address from the right of `X-Forwarded-For` (the end the last proxy wrote).
    fn caller_address(&self, peer: IpAddr, request: &Request<Incoming>) -> Option<IpAddr> {
        if self.settings.proxies == 0 {
            return Some(plain(peer));
        }
        let mut all = Vec::new();
        for value in request.headers().get_all("x-forwarded-for") {
            for part in value.to_str().ok()?.split(',') {
                all.push(part.trim().to_owned());
            }
        }
        let at = all.len().checked_sub(self.settings.proxies)?;
        all.get(at)?.parse().ok().map(plain)
    }

    /// 401, and where to sign in; `bad_token` when a token was sent and is no good.
    fn unauthorized(&self, bad_token: bool) -> Response<Body> {
        let mut r = text(StatusCode::UNAUTHORIZED, "");
        let error = if bad_token {
            ", error=\"invalid_token\""
        } else {
            ""
        };
        let challenge = format!(
            "Bearer resource_metadata=\"{}\"{error}",
            self.settings.metadata_url()
        );
        if let Ok(v) = HeaderValue::from_str(&challenge) {
            r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
        }
        r
    }

    async fn answer(&self, peer: IpAddr, request: Request<Incoming>) -> Response<Body> {
        let Some(ip) = self.caller_address(peer, &request) else {
            return text(StatusCode::BAD_REQUEST, "");
        };
        // First, what is refused for where it comes from. It is refused before any count, so it
        // spends nothing of the allowance of those who may call.
        // Not the look's files: they are public and read no cookie, and a page reached as
        // `127.0.0.1` asks for its fonts with that origin. No CORS header is added, so another
        // site's page still cannot read them.
        let a_look_file =
            request.method() == Method::GET && request.uri().path().starts_with(look::PREFIX);
        if !a_look_file
            && let Some(origin) = request.headers().get(header::ORIGIN)
            && !origin
                .to_str()
                .is_ok_and(|o| o.eq_ignore_ascii_case(&self.settings.origin))
        {
            return text(StatusCode::FORBIDDEN, "");
        }
        let path = request.uri().path();
        let method = request.method();
        let counted = Counted::of(ip);
        let outside =
            !self.settings.allow.is_empty() && !self.settings.allow.iter().any(|n| n.contains(ip));
        if outside && path == MCP_PATH {
            return text(StatusCode::FORBIDDEN, "");
        }
        // The app asks for tokens from where it calls `/mcp`. The pages are for a person's
        // browser, which can be anywhere.
        if outside && path == oauth::TOKEN_PATH {
            return oauth::refused_outside();
        }
        // The sign-in paths have counts of their own.
        if oauth::serves(path) {
            if path == oauth::TOKEN_PATH
                && let Err(seconds) = self.tokens.take(counted)
            {
                return oauth::too_many_for_token(seconds);
            }
            return self.sign_in_paths(counted, request).await;
        }
        // Then who is asking, before any count of addresses: a signed-in caller has an allowance
        // of their own, which strangers cannot use up.
        let caller = if path == MCP_PATH {
            self.who(bearer(&request))
        } else {
            None
        };
        // The other paths are open to every address. Those outside the ranges share a count of
        // their own, so a crowd of them cannot fill the count of those inside.
        let spent = match caller {
            Some(caller) => self.signed_in.take(caller.account),
            None if outside => self.outside.take(counted),
            None => self.rate.take(counted),
        };
        if let Err(seconds) = spent {
            return too_many(seconds);
        }
        if path == "/healthz" {
            return if method == Method::GET {
                text(StatusCode::OK, "ok\n")
            } else {
                not_allowed("GET")
            };
        }
        if path != MCP_PATH {
            return text(StatusCode::NOT_FOUND, "");
        }
        // The MCP endpoint: the size, then sign-in, before any MCP code.
        let declared = request
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        if declared.is_some_and(|n| n > self.limits.body_bytes as u64) {
            return text(StatusCode::PAYLOAD_TOO_LARGE, "");
        }
        if caller.is_none() {
            // RFC 6750: a token that was sent and is no good is named so.
            return self.unauthorized(bearer(&request).is_some());
        }
        // Signed in: the request goes on to rmcp, its body read to its limit only.
        let (mut parts, body) = request.into_parts();
        let Some(caller) = caller else {
            return text(StatusCode::UNAUTHORIZED, "");
        };
        let signed_out = Arc::new(AtomicBool::new(false));
        parts.extensions.insert(reading::Asking {
            account: caller.account,
            sign_in: caller.sign_in,
            signed_out: Arc::clone(&signed_out),
        });
        let limited = Request::from_parts(parts, Limited::new(body, self.limits.body_bytes));
        let answer = self.mcp.handle(limited).await;
        // GitHub said, under this very call, that the sign-in is over.
        if signed_out.load(Ordering::Relaxed) {
            return self.unauthorized(true);
        }
        answer
    }
}

/// One line per request: method, path (no query), status; the address only if asked for.
fn log(door: &Door, method: &Method, path: &str, status: StatusCode, ip: IpAddr) {
    let path: String = path.chars().take(200).collect();
    let status = status.as_u16();
    door.log.say(&if door.settings.log_addresses {
        format!("agent-tale-mcp: {method} {path} {status} {ip}")
    } else {
        format!("agent-tale-mcp: {method} {path} {status}")
    });
}

/// How often the store of sign-ins is cleared of what has run out.
const TIDY_EVERY: Duration = Duration::from_secs(1);
/// What of the stop time is left for the program itself to end.
const STOP_MARGIN: Duration = Duration::from_millis(500);

/// Serve on `listener` until `stop` says so; then finish what is in hand within the stop time.
async fn serve_door(
    listener: tokio::net::TcpListener,
    door: Arc<Door>,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let limits = door.limits;
    // Less than the stop time, which is the whole of the stop: the program still has to end.
    let drain = limits.stop_time.saturating_sub(STOP_MARGIN);
    let open = Arc::new(Open {
        limits,
        per_address: door.settings.proxies == 0,
        state: Mutex::new((0, HashMap::new())),
    });
    let mut connections = tokio::task::JoinSet::new();
    // GitHub's tokens are given back beside everything else, and nothing waits for it.
    let giver = door
        .giver
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let giving = giver.map(|worker| {
        let (tell, told) = tokio::sync::oneshot::channel();
        let client = giveback::Client {
            id: door.settings.client_id.clone(),
            secret: door.settings.client_secret.clone(),
        };
        let github = Arc::clone(&door.github);
        let each = limits.github_time;
        (tell, tokio::spawn(worker.run(github, client, each, told)))
    });
    // What has run out goes on time, whether or not anyone signs in again.
    let mut tidy = tokio::time::interval(TIDY_EVERY);
    tidy.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            _ = tidy.tick() => {
                door.sign_ins
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear(Instant::now());
                continue;
            }
            // Let go of each connection that has ended: the set keeps a finished task until it
            // is joined, so without this the door grows with every connection, for ever.
            Some(_) = connections.join_next() => continue,
            _ = stop.changed() => break,
        };
        let Ok((stream, peer)) = accepted else {
            continue;
        };
        // Too many open, in all or from this address: closed at once, unread.
        let Some(place) = open.take(Counted::of(peer.ip())) else {
            drop(stream);
            continue;
        };
        let door = Arc::clone(&door);
        let mut stop = stop.clone();
        connections.spawn(async move {
            let _place = place;
            let service = service_fn(move |request: Request<Incoming>| {
                let door = Arc::clone(&door);
                async move {
                    let method = request.method().clone();
                    let path = request.uri().path().to_owned();
                    let ip = door
                        .caller_address(peer.ip(), &request)
                        .unwrap_or(plain(peer.ip()));
                    let mut response =
                        in_time(door.limits.request_time, door.answer(peer.ip(), request)).await;
                    // No answer from `/token` is kept, whoever refused it.
                    if path == oauth::TOKEN_PATH {
                        response
                            .headers_mut()
                            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                    }
                    log(&door, &method, &path, response.status(), ip);
                    Ok::<_, Infallible>(response)
                }
            });
            let mut builder = http1::Builder::new();
            builder
                .timer(TokioTimer::new())
                .header_read_timeout(limits.header_time)
                .max_buf_size(limits.header_bytes.max(8192))
                .max_headers(limits.headers)
                .keep_alive(true);
            let connection = builder.serve_connection(TokioIo::new(stream), service);
            tokio::pin!(connection);
            tokio::select! {
                _ = connection.as_mut() => {}
                _ = stop.changed() => {
                    connection.as_mut().graceful_shutdown();
                    let _ = tokio::time::timeout(drain, connection).await;
                }
            }
        });
    }
    // Stopping: no new connection; those in hand finish within the stop time.
    let by = tokio::time::Instant::now() + drain;
    let _ = tokio::time::timeout_at(by, async {
        while connections.join_next().await.is_some() {}
    })
    .await;
    connections.shutdown().await;
    // Those in hand came first. Now everyone is signed out, and what is left of the same time
    // gives their tokens back.
    let dropped_before = door.give_back.dropped();
    door.sign_ins
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget_all();
    if let Some((tell, giving)) = giving {
        let _ = tell.send(giveback::Stopping { by, dropped_before });
        let _ = giving.await;
    }
}

// ─── The chip ───

/// What the processor must have for graviola, by its own check, and BMI2 and POPCNT on x86-64 as
/// well: graviola's `util::is_cpu_supported()` (0.4.6) leaves both out on x86-64 (its issue #252),
/// yet its X25519 and big-number code use `mulx`, a BMI2 instruction, without checking for it.
/// Checked only when the remote door is asked for (D52): the local door runs on every chip.
pub fn secure_connections_here() -> Result<(), String> {
    let graviola = graviola::util::is_cpu_supported();
    #[cfg(target_arch = "x86_64")]
    let more = std::arch::is_x86_feature_detected!("bmi2")
        && std::arch::is_x86_feature_detected!("popcnt");
    #[cfg(not(target_arch = "x86_64"))]
    let more = true;
    if graviola && more {
        return Ok(());
    }
    let needs = if cfg!(target_arch = "x86_64") {
        "aes, pclmulqdq, bmi1, bmi2, popcnt, adx, avx and avx2"
    } else if cfg!(target_arch = "aarch64") {
        "neon, aes, pmull and sha2"
    } else {
        "instructions this build does not know"
    };
    Err(format!(
        "this processor lacks instructions its secure connections need ({needs}), so the remote \
         door cannot run here (the local door can)"
    ))
}

// ─── The mode ───

/// `--remote`: until the host asks it to stop.
pub fn run() -> ExitCode {
    if let Err(why) = secure_connections_here() {
        eprintln!("agent-tale-mcp: {why}.");
        return ExitCode::from(1);
    }
    let settings = match Settings::from_env() {
        Ok(s) => s,
        Err(wrong) => {
            for w in wrong {
                eprintln!("agent-tale-mcp: {w}.");
            }
            return ExitCode::from(2);
        }
    };
    let github = GitHub::real(Limits::DEFAULT.github_at_once, Limits::DEFAULT.github_time);
    ExitCode::from(serve(settings, github, Log::standard_error()))
}

/// Listen and serve until asked to stop: the program's exit code.
fn serve(settings: Settings, github: GitHub, log: Log) -> u8 {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("agent-tale-mcp: cannot start: {e}");
            return 1;
        }
    };
    let code = runtime.block_on(async move {
        let at = settings.listen_on();
        let listener = match tokio::net::TcpListener::bind(at).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("agent-tale-mcp: cannot listen on {at}: {e}");
                return 1;
            }
        };
        let door = match Door::new(settings, Limits::DEFAULT, github, log) {
            Ok(door) => door,
            Err(why) => {
                eprintln!("agent-tale-mcp: cannot start: {why}.");
                return 1;
            }
        };
        let settings = &door.settings;
        let bound = listener.local_addr().unwrap_or(at);
        eprintln!(
            "agent-tale-mcp: the remote door listens on http://{bound}, for {}. Sign-in is \
             required: GitHub says who a person is, and only the listed accounts get in.",
            settings.url
        );
        let (tell, stop) = tokio::sync::watch::channel(false);
        tokio::spawn(async move {
            stopped().await;
            eprintln!("agent-tale-mcp: asked to stop: finishing the requests in hand.");
            let _ = tell.send(true);
        });
        serve_door(listener, Arc::new(door), stop).await;
        eprintln!("agent-tale-mcp: stopped.");
        0
    });
    // Not waited for: a thread still asking GitHub would hold the program up for as long as
    // GitHub takes, and what it brings back would be forgotten with everything else.
    runtime.shutdown_background();
    code
}

/// When the host asks the program to stop: SIGTERM, or Ctrl-C.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = term.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signin::{TOKEN_TIME, for_tests};

    fn vars(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    /// Every setting the door cannot start without, with made-up values.
    const NEEDED: [(&str, &str); 5] = [
        ("AGENT_TALE_DOOR_REPO", "ann-gh/private-journal"),
        ("AGENT_TALE_DOOR_URL", "https://door.example.com/mcp"),
        ("AGENT_TALE_DOOR_GITHUB_CLIENT_ID", "Iv1.made-up"),
        ("AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET", "made-up-secret-77"),
        ("AGENT_TALE_DOOR_ACCOUNTS", "ann-gh:1=ann;bo-gh:2=bo"),
    ];

    /// `list`, with every needed setting it does not give itself.
    pub(super) fn with_needed(list: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut all = vars(list);
        if !list.iter().any(|(k, _)| *k == "AGENT_TALE_DOOR_COPY") {
            // A folder of its own for each, so that no door clears another's copy.
            all.push(("AGENT_TALE_DOOR_COPY".to_owned(), a_folder()));
        }
        for (k, v) in NEEDED {
            if !list.iter().any(|(given, _)| *given == k) {
                all.push((k.to_owned(), v.to_owned()));
            }
        }
        all
    }

    /// The start of every folder a test's door writes in.
    pub(super) const TEST_FOLDERS: &str = "agent-tale-mcp-test-";

    fn a_folder() -> String {
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("{TEST_FOLDERS}{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
        folder.to_string_lossy().into_owned()
    }

    pub(super) fn settings(list: &[(&str, &str)]) -> Settings {
        Settings::read(&with_needed(list)).unwrap_or_else(|e| panic!("{e:?}"))
    }

    #[test]
    fn the_settings_are_read_and_each_wrong_one_is_named_without_its_value() {
        let s = settings(&[("AGENT_TALE_DOOR_URL", "https://Door.Example.com/mcp")]);
        assert_eq!(s.url, "https://door.example.com/mcp");
        assert_eq!(s.origin, "https://door.example.com");
        assert_eq!(s.port, 8787);
        assert!(!s.all_addresses && s.proxies == 0 && s.allow.is_empty() && !s.log_addresses);
        assert_eq!(
            s.metadata_url(),
            "https://door.example.com/.well-known/oauth-protected-resource/mcp"
        );
        assert_eq!(
            (s.client_id.as_str(), s.client_secret.expose()),
            ("Iv1.made-up", "made-up-secret-77")
        );
        assert_eq!(s.accounts.len(), 2);
        let s = Settings::read(&with_needed(&[
            ("AGENT_TALE_DOOR_URL", "https://door.example.com:8443/mcp"),
            ("PORT", "9000"),
            ("AGENT_TALE_DOOR_LISTEN", "all-addresses"),
            ("AGENT_TALE_DOOR_PROXIES", "1"),
            ("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21, 2001:db8::/32"),
            ("AGENT_TALE_DOOR_LOG_ADDRESSES", "yes"),
        ]))
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(s.origin, "https://door.example.com:8443");
        assert_eq!(
            (
                s.port,
                s.all_addresses,
                s.proxies,
                s.allow.len(),
                s.log_addresses
            ),
            (9000, true, 1, 2, true)
        );
        // Each needed setting, left out.
        for (name, _) in NEEDED {
            let without: Vec<_> = with_needed(&[])
                .into_iter()
                .filter(|(k, _)| k != name)
                .collect();
            for all in [
                without.clone(),
                [without, vec![(name.to_owned(), "  ".to_owned())]].concat(),
            ] {
                let e = Settings::read(&all).err().unwrap_or_default().join(" | ");
                assert!(e.starts_with(name), "{name}: {e:?}");
                assert!(!e.contains(" | "), "one sentence: {e:?}");
            }
        }
        for (list, wrong) in [
            (
                vec![("AGENT_TALE_DOOR_URL", "http://door.example.com/mcp")],
                "must start with https://",
            ),
            (
                vec![("AGENT_TALE_DOOR_URL", "https://door.example.com/")],
                "must end in the door's path, /mcp",
            ),
            (
                vec![("AGENT_TALE_DOOR_URL", "https://door.example.com")],
                "must end in the door's path",
            ),
            (
                vec![("AGENT_TALE_DOOR_URL", "https://door.example.com/mcp?x=1")],
                "no user, query or fragment",
            ),
            (
                vec![(
                    "AGENT_TALE_DOOR_URL",
                    "https://me:secret@door.example.com/mcp",
                )],
                "no user, query or fragment",
            ),
            (
                vec![("AGENT_TALE_DOOR_URL", "https://door.example.com:http/mcp")],
                "a port that is not a number",
            ),
            (vec![("PORT", "eighty")], "PORT is not a port number"),
            (
                vec![("AGENT_TALE_DOOR_LISTEN", "0.0.0.0")],
                "must be localhost (the default) or all-addresses",
            ),
            (vec![("AGENT_TALE_DOOR_PROXIES", "lots")], "0 to 9"),
            (
                vec![("AGENT_TALE_DOOR_ALLOW", "160.79.104.0/21,10.0.0.0/99")],
                "its entry 2 is not an address range",
            ),
            (
                vec![("AGENT_TALE_DOOR_LOG_ADDRESSES", "true")],
                "must be yes or no",
            ),
            (
                vec![("AGENT_TALE_DOOR_SIGN_IN", "off")],
                "AGENT_TALE_DOOR_SIGN_IN is not a setting of the remote door",
            ),
            (
                vec![("AGENT_TALE_DOOR_GITHUB_CLIENT_ID", "an id with spaces")],
                "GITHUB_CLIENT_ID must be the client id alone",
            ),
            (
                vec![("AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET", "hunter2\nhunter3")],
                "GITHUB_CLIENT_SECRET must be the client secret alone",
            ),
            (
                vec![("AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET", "hunter2-\u{fffd}")],
                "GITHUB_CLIENT_SECRET must be the client secret alone",
            ),
            (
                vec![("AGENT_TALE_DOOR_ACCOUNTS", "ann-gh=ann")],
                "AGENT_TALE_DOOR_ACCOUNTS: its entry 1 has no account number",
            ),
            (
                vec![("AGENT_TALE_DOOR_BRANCH", "tale/journal/0a1b2c")],
                "BRANCH must not be tale or start with tale/",
            ),
        ] {
            let e = Settings::read(&with_needed(&list))
                .err()
                .unwrap_or_default()
                .join(" | ");
            assert!(e.contains(wrong), "{list:?}: {wrong:?} missing from {e:?}");
            // A value is never repeated, so a secret set by mistake is not printed.
            for (_, v) in &list {
                if v.len() > 3 {
                    assert!(!e.contains(v), "{list:?}: the value is repeated in {e:?}");
                }
            }
        }
    }

    #[test]
    fn the_secret_cannot_be_printed() {
        let s = settings(&[]);
        assert_eq!(format!("{:?}", s.client_secret), "[secret]");
        for printed in [format!("{s:?}"), format!("{s:#?}")] {
            assert!(!printed.contains("made-up-secret-77"), "{printed}");
        }
    }

    #[test]
    fn address_ranges_hold_what_they_should() {
        let anthropic = Net::parse("160.79.104.0/21").unwrap_or_else(|| panic!());
        for (ip, inside) in [
            ("160.79.104.1", true),
            ("160.79.111.255", true),
            ("160.79.112.0", false),
            ("160.79.103.255", false),
            ("::ffff:160.79.105.9", true),
            ("2001:db8::1", false),
        ] {
            assert_eq!(
                anthropic.contains(ip.parse().unwrap_or_else(|_| panic!())),
                inside,
                "{ip}"
            );
        }
        let six = Net::parse("2001:db8::/32").unwrap_or_else(|| panic!());
        assert!(six.contains("2001:db8:ffff::1".parse().unwrap_or_else(|_| panic!())));
        assert!(!six.contains("2001:db9::1".parse().unwrap_or_else(|_| panic!())));
        let one = Net::parse("10.1.2.3").unwrap_or_else(|| panic!());
        assert!(one.contains("10.1.2.3".parse().unwrap_or_else(|_| panic!())));
        assert!(!one.contains("10.1.2.4".parse().unwrap_or_else(|_| panic!())));
        assert!(
            Net::parse("0.0.0.0/0")
                .is_some_and(|n| n.contains("8.8.8.8".parse().unwrap_or_else(|_| panic!())))
        );
        for bad in ["", "10.0.0.0/33", "door.example.com", "10.0.0/8", "::/129"] {
            assert!(Net::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_rate_is_counted_per_address_and_in_all_in_bounded_memory() {
        let rate = Rate::new(3, 5, 2);
        let a: IpAddr = "10.0.0.1".parse().unwrap_or_else(|_| panic!());
        let b: IpAddr = "10.0.0.2".parse().unwrap_or_else(|_| panic!());
        for _ in 0..3 {
            assert!(rate.take(a).is_ok());
        }
        let wait = rate.take(a).err().unwrap_or_default();
        assert!((1..=60).contains(&wait), "{wait}");
        assert!(rate.take(b).is_ok());
        assert!(rate.take(b).is_ok());
        // Five in all this minute: everyone waits now.
        assert!(rate.take(b).is_err());
        // Bounded: with two addresses counted, a third shares the others' count.
        let rate = Rate::new(3, 1000, 2);
        for i in 0..100 {
            let ip: IpAddr = format!("10.1.0.{i}").parse().unwrap_or_else(|_| panic!());
            let _ = rate.take(ip);
        }
        let s = rate.state.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(s.per.len() <= 2, "{}", s.per.len());
        assert_eq!(s.others, 3, "the other 98 addresses shared one count of 3");
    }

    #[test]
    fn connections_are_counted_in_all_and_per_address_and_given_back() {
        let open = Arc::new(Open {
            limits: Limits {
                connections: 3,
                connections_per_address: 2,
                ..Limits::DEFAULT
            },
            per_address: true,
            state: Mutex::new((0, HashMap::new())),
        });
        let a = counted("10.0.0.1");
        let b = counted("10.0.0.2");
        let one = open.take(a);
        let two = open.take(a);
        assert!(one.is_some() && two.is_some());
        assert!(open.take(a).is_none(), "a third from one address");
        let three = open.take(b);
        assert!(three.is_some());
        assert!(open.take(b).is_none(), "a fourth in all");
        drop(one);
        assert!(open.take(a).is_some(), "a place given back");
        drop((two, three));
        let s = open.state.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(s.1.len() <= 1);
    }

    fn counted(address: &str) -> Counted {
        Counted::of(address.parse().unwrap_or_else(|_| panic!("{address}")))
    }

    #[test]
    fn connection_places_are_counted_by_ipv6_network_too() {
        let open = Arc::new(Open {
            limits: Limits::DEFAULT,
            per_address: true,
            state: Mutex::new((0, HashMap::new())),
        });
        let held: Vec<_> = (0..20)
            .filter_map(|n| open.take(counted(&format!("2001:db8:1:2::{n:x}"))))
            .collect();
        assert_eq!(held.len(), Limits::DEFAULT.connections_per_address);
        assert!(open.take(counted("2001:db8:1:3::1")).is_some());
        assert_eq!(counted("::ffff:192.0.2.1"), counted("192.0.2.1"));
        assert_ne!(counted("::ffff:192.0.2.1"), counted("::ffff:192.0.2.2"));
    }

    /// A door that writes its lines nowhere. It calls the real GitHub only if a test makes it,
    /// and none here does.
    fn quiet_door(settings: Settings, limits: Limits) -> Door {
        let github = GitHub::real(limits.github_at_once, limits.github_time);
        Door::new(settings, limits, github, Log(Arc::new(|_| {})))
            .unwrap_or_else(|why| panic!("no door: {why}"))
    }

    #[test]
    fn a_new_door_s_store_is_empty_so_sign_in_says_no_to_every_token() {
        let door = quiet_door(settings(&[]), Limits::DEFAULT);
        let shaped = "A".repeat(43);
        for token in [
            None,
            Some(""),
            Some("x"),
            Some("ghp_0000"),
            Some("admin"),
            Some("Bearer"),
            Some("made-up-secret-77"),
            Some(shaped.as_str()),
        ] {
            assert!(door.who(token).is_none(), "{token:?}");
        }
    }

    // ─── Live, in this process, with small limits ───

    /// A door on 127.0.0.1, served on its own thread; dropping the handle stops it.
    pub(super) struct Live {
        pub(super) at: SocketAddr,
        stop: Option<tokio::sync::watch::Sender<bool>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Live {
        fn start(limits: Limits) -> Self {
            Self::serving(Arc::new(quiet_door(settings(&[]), limits)))
        }

        pub(super) fn serving(door: Arc<Door>) -> Self {
            let (tell, stop) = tokio::sync::watch::channel(false);
            let (send_at, at) = std::sync::mpsc::channel();
            let thread = std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap_or_else(|e| panic!("{e}"));
                runtime.block_on(async move {
                    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                        .await
                        .unwrap_or_else(|e| panic!("{e}"));
                    let _ = send_at.send(listener.local_addr().unwrap_or_else(|e| panic!("{e}")));
                    serve_door(listener, door, stop).await;
                });
                // As the program does: a thread still asking GitHub is not waited for.
                runtime.shutdown_background();
            });
            let at = at.recv().unwrap_or_else(|e| panic!("{e}"));
            Self {
                at,
                stop: Some(tell),
                thread: Some(thread),
            }
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            if let Some(t) = self.stop.take() {
                let _ = t.send(true);
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    fn healthz(stream: &mut std::net::TcpStream) -> String {
        use std::io::{Read, Write};
        let _ = stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: x\r\n\r\n");
        let mut buf = [0u8; 512];
        let n = stream.read(&mut buf).unwrap_or(0);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }

    /// True when the server has closed this connection (a read gives nothing).
    fn closed(stream: &mut std::net::TcpStream) -> bool {
        use std::io::Read;
        let mut buf = [0u8; 16];
        matches!(stream.read(&mut buf), Ok(0) | Err(_))
    }

    #[test]
    fn an_idle_connection_is_closed_after_the_header_time() {
        let live = Live::start(Limits {
            header_time: Duration::from_millis(500),
            ..Limits::DEFAULT
        });
        let mut s = std::net::TcpStream::connect(live.at).unwrap_or_else(|e| panic!("{e}"));
        s.set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            healthz(&mut s).starts_with("HTTP/1.1 200"),
            "kept alive after one request"
        );
        let started = Instant::now();
        assert!(closed(&mut s), "an idle connection is closed");
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn connections_beyond_the_limits_are_closed_unread() {
        let live = Live::start(Limits {
            connections: 2,
            connections_per_address: 2,
            ..Limits::DEFAULT
        });
        let open = |at| {
            let s = std::net::TcpStream::connect(at).unwrap_or_else(|e| panic!("{e}"));
            s.set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap_or_else(|e| panic!("{e}"));
            s
        };
        let mut a = open(live.at);
        let mut b = open(live.at);
        assert!(healthz(&mut a).starts_with("HTTP/1.1 200"));
        assert!(healthz(&mut b).starts_with("HTTP/1.1 200"));
        let mut c = open(live.at);
        assert!(closed(&mut c), "a third connection, over the limit of two");
        drop(a);
        std::thread::sleep(Duration::from_millis(200));
        let mut d = open(live.at);
        assert!(
            healthz(&mut d).starts_with("HTTP/1.1 200"),
            "a place given back"
        );
        // Per address: from one address, one connection only.
        let live = Live::start(Limits {
            connections_per_address: 1,
            ..Limits::DEFAULT
        });
        let mut a = open(live.at);
        assert!(healthz(&mut a).starts_with("HTTP/1.1 200"));
        let mut b = open(live.at);
        assert!(
            closed(&mut b),
            "a second from one address, over the limit of one"
        );
    }

    #[test]
    fn a_request_that_takes_too_long_is_answered_503() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap_or_else(|e| panic!("{e}"));
        let slow = runtime.block_on(in_time(Duration::from_millis(100), async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            text(StatusCode::OK, "late")
        }));
        assert_eq!(slow.status(), StatusCode::SERVICE_UNAVAILABLE);
        let quick = runtime.block_on(in_time(Duration::from_secs(5), async {
            text(StatusCode::OK, "")
        }));
        assert_eq!(quick.status(), StatusCode::OK);
    }

    #[test]
    fn stopping_finishes_within_the_stop_time_even_with_a_connection_open() {
        let live = Live::start(Limits {
            stop_time: Duration::from_millis(500),
            ..Limits::DEFAULT
        });
        let _idle = std::net::TcpStream::connect(live.at).unwrap_or_else(|e| panic!("{e}"));
        let started = Instant::now();
        drop(live);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
    }

    // ─── Signed in, by the store's own way in: a code, then its exchange ───

    /// A new token for the listed account at this place, made at `when`.
    fn sign_in(door: &Door, account: usize, when: Instant) -> String {
        let mut sign_ins = door.sign_ins.lock().unwrap_or_else(PoisonError::into_inner);
        for_tests::sign_in(&mut sign_ins, &door.settings.accounts[account], when).access
    }

    /// One request to the door, and its whole answer.
    pub(super) fn send(
        at: SocketAddr,
        method: &str,
        path: &str,
        headers: &[&str],
        body: &str,
    ) -> String {
        String::from_utf8_lossy(&send_bytes(at, method, path, headers, body)).into_owned()
    }

    /// The same, for an answer that is not text.
    pub(super) fn send_bytes(
        at: SocketAddr,
        method: &str,
        path: &str,
        headers: &[&str],
        body: &str,
    ) -> Vec<u8> {
        use std::io::{Read, Write};
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: door.example.com\r\nConnection: close\r\n\
             Content-Length: {}\r\n",
            body.len()
        );
        for h in headers {
            request.push_str(h);
            request.push_str("\r\n");
        }
        request.push_str("\r\n");
        request.push_str(body);
        let mut stream = std::net::TcpStream::connect(at).unwrap_or_else(|e| panic!("{e}"));
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap_or_else(|e| panic!("{e}"));
        stream
            .write_all(request.as_bytes())
            .unwrap_or_else(|e| panic!("{e}"));
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        answer
    }

    fn status(answer: &str) -> u16 {
        answer
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0)
    }

    pub(super) const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
    const POSTING: [&str; 2] = [
        "Content-Type: application/json",
        "Accept: application/json, text/event-stream",
    ];

    /// A POST to `/mcp` with a token and these headers more.
    pub(super) fn post(at: SocketAddr, token: &str, more: &[&str], body: &str) -> String {
        let authorization = format!("Authorization: Bearer {token}");
        let mut headers = vec![authorization.as_str()];
        headers.extend(POSTING);
        headers.extend_from_slice(more);
        send(at, "POST", "/mcp", &headers, body)
    }

    #[test]
    fn strangers_fill_the_shared_count_and_a_signed_in_caller_is_still_answered() {
        let door = Arc::new(quiet_door(
            settings(&[]),
            Limits {
                per_address_per_minute: 4,
                all_per_minute: 4,
                ..Limits::DEFAULT
            },
        ));
        let token = sign_in(&door, 0, Instant::now());
        let at = Live::serving(Arc::clone(&door));
        let healthz = || status(&send(at.at, "GET", "/healthz", &[], ""));
        for _ in 0..4 {
            assert_eq!(healthz(), 200);
        }
        assert_eq!(healthz(), 429);
        // No token, or a wrong one, is counted with everyone else.
        assert_eq!(status(&send(at.at, "POST", "/mcp", &[], "")), 429);
        assert_eq!(status(&post(at.at, &"A".repeat(43), &[], INITIALIZE)), 429);
        assert_eq!(status(&post(at.at, &token, &[], INITIALIZE)), 200);
    }

    #[test]
    fn an_account_has_one_limit_over_all_its_tokens_and_slows_nobody_else() {
        let door = Arc::new(quiet_door(
            settings(&[]),
            Limits {
                per_address_per_minute: 1,
                per_account_per_minute: 3,
                ..Limits::DEFAULT
            },
        ));
        let (first, second) = (
            sign_in(&door, 0, Instant::now()),
            sign_in(&door, 0, Instant::now()),
        );
        let other = sign_in(&door, 1, Instant::now());
        let live = Live::serving(Arc::clone(&door));
        for token in [&first, &second, &first] {
            assert_eq!(status(&post(live.at, token, &[], INITIALIZE)), 200);
        }
        let over = post(live.at, &second, &[], INITIALIZE);
        assert_eq!(status(&over), 429);
        assert!(over.to_ascii_lowercase().contains("retry-after:"), "{over}");
        assert_eq!(status(&post(live.at, &other, &[], INITIALIZE)), 200);
        // None of those spent anything of the address's allowance of one.
        assert_eq!(status(&send(live.at, "GET", "/healthz", &[], "")), 200);
        assert_eq!(status(&send(live.at, "GET", "/healthz", &[], "")), 429);
    }

    #[test]
    fn where_a_request_comes_from_is_looked_at_before_its_token() {
        // 127.0.0.1 is outside these ranges.
        let door = Arc::new(quiet_door(
            settings(&[("AGENT_TALE_DOOR_ALLOW", "10.0.0.0/8")]),
            Limits::DEFAULT,
        ));
        let token = sign_in(&door, 0, Instant::now());
        let live = Live::serving(Arc::clone(&door));
        assert_eq!(status(&post(live.at, &token, &[], INITIALIZE)), 403);
        let door = Arc::new(quiet_door(settings(&[]), Limits::DEFAULT));
        let token = sign_in(&door, 0, Instant::now());
        let live = Live::serving(Arc::clone(&door));
        let elsewhere = ["Origin: https://evil.example"];
        assert_eq!(status(&post(live.at, &token, &elsewhere, INITIALIZE)), 403);
    }

    #[test]
    fn a_token_that_has_ended_or_comes_twice_is_no_token() {
        let door = Arc::new(quiet_door(settings(&[]), Limits::DEFAULT));
        let now = Instant::now();
        let ended = sign_in(&door, 0, now.checked_sub(TOKEN_TIME).unwrap_or(now));
        let good = sign_in(&door, 1, now);
        let live = Live::serving(Arc::clone(&door));
        assert_eq!(status(&post(live.at, &ended, &[], INITIALIZE)), 401);
        let again = [format!("Authorization: Bearer {good}")];
        let again: Vec<&str> = again.iter().map(String::as_str).collect();
        assert_eq!(status(&post(live.at, &good, &again, INITIALIZE)), 401);
        assert_eq!(status(&post(live.at, &good, &[], INITIALIZE)), 200);
    }

    #[test]
    fn both_revisions_are_answered_with_no_session() {
        let door = Arc::new(quiet_door(settings(&[]), Limits::DEFAULT));
        let token = sign_in(&door, 0, Instant::now());
        let live = Live::serving(Arc::clone(&door));
        let ask = |more: &[&str], body: &str| {
            let answer = post(live.at, &token, more, body);
            assert!(
                !answer.to_ascii_lowercase().contains("mcp-session-id"),
                "a session: {answer}"
            );
            eprintln!("{body}\n  -> {answer}\n");
            answer
        };
        // 2025-11-25: initialize, then the tools it offers, each a request on its own.
        let answer = ask(&[], INITIALIZE);
        assert_eq!(status(&answer), 200, "{answer}");
        assert!(
            answer.contains(r#""protocolVersion":"2025-11-25""#),
            "{answer}"
        );
        let version = ["MCP-Protocol-Version: 2025-11-25"];
        let told = ask(
            &version,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        assert_eq!(status(&told), 202, "{told}");
        let tools = ask(
            &version,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        );
        // The six that read and the five that send or show what waits: listing them asks GitHub
        // nothing.
        assert!(tools.contains(r#""name":"search_tales""#), "{tools}");
        assert!(tools.contains(r#""name":"write_tale""#), "{tools}");
        assert!(tools.contains(r#""name":"change_waiting""#), "{tools}");
        // A session id one makes up changes nothing: there are no sessions to take over.
        let made_up = [
            "MCP-Protocol-Version: 2025-11-25",
            "Mcp-Session-Id: 00000000-0000-0000-0000-000000000000",
        ];
        let tools = ask(
            &made_up,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
        );
        assert!(tools.contains(r#""name":"search_tales""#), "{tools}");
        // 2026-07-28.
        let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"t","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}}"#;
        for (method, wanted) in [
            ("server/discover", r#""supportedVersions""#),
            ("tools/list", r#""name":"search_tales""#),
        ] {
            let named = format!("Mcp-Method: {method}");
            let answer = ask(
                &["MCP-Protocol-Version: 2026-07-28", &named],
                &format!(r#"{{"jsonrpc":"2.0","id":4,"method":"{method}","params":{{{meta}}}}}"#),
            );
            assert!(answer.contains(wanted), "{method}: {answer}");
        }
        // With a token there is nothing to GET or DELETE; without one, sign in first.
        let authorization = format!("Authorization: Bearer {token}");
        for method in ["GET", "DELETE", "PUT"] {
            let with = send(live.at, method, "/mcp", &[&authorization], "");
            assert_eq!(status(&with), 405, "{method}: {with}");
            assert_eq!(status(&send(live.at, method, "/mcp", &[], "")), 401);
        }
    }
}
