//! The remote door (rust-07b): `agent-tale-mcp --remote`. It listens, it limits, and it lets no
//! one in. Nobody can sign in yet (rust-07c brings the way in), so nothing behind sign-in is
//! reachable.
//!
//! - Plain HTTP/1.1 only, on 127.0.0.1 unless all addresses are asked for in words. The host in
//!   front gives HTTPS: the program never holds a certificate (D49).
//! - Three paths and nothing else: `GET /healthz`; the MCP endpoint, `/mcp`, served by rmcp's
//!   Streamable HTTP service **behind the sign-in check, which runs before any MCP code**; and
//!   the protected resource metadata (RFC 9728). Everything else: 404 or 405.
//! - Sign-in is one seam, [`who`]: "is this token valid, and whose is it?". Its only answer here
//!   is no. Nothing switches it off.
//! - Limits on size, time, connections and rate, with counters in a bounded amount of memory.
//! - It writes one line per request to standard error: method, path, status. No address, header,
//!   token or body, unless an address is asked for.
//!
//! `--remote-check` reads the settings, checks the chip, and makes one HTTPS request to
//! <https://api.github.com/zen>, with no token. It listens on nothing.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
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
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

/// The one MCP path. The public address must end in it.
pub const MCP_PATH: &str = "/mcp";
/// The protected resource metadata, at the well-known path and with the MCP path added.
pub const METADATA_PATH: &str = "/.well-known/oauth-protected-resource";
/// The one address `--remote-check` asks.
pub const CHECK_URL: &str = "https://api.github.com/zen";
/// The settings' prefix; `PORT` is the host's own, and has none.
pub const PREFIX: &str = "AGENT_TALE_DOOR_";

// ─── The settings ───

/// The remote door's settings, from the environment, where a container host sets them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The door's public address, exactly as the owner set it: `https://<host>/mcp`.
    pub url: String,
    /// `https://<host>`: the door's own origin, and (in rust-07c) its issuer.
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
}

const KNOWN: [&str; 5] = ["URL", "LISTEN", "PROXIES", "ALLOW", "LOG_ADDRESSES"];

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
                Ok(origin) => (u, origin),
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
        if wrong.is_empty() {
            Ok(Self {
                url,
                origin,
                port,
                all_addresses,
                proxies,
                allow,
                log_addresses,
            })
        } else {
            Err(wrong)
        }
    }

    pub fn from_env() -> Result<Self, Vec<String>> {
        Self::read(&std::env::vars().collect::<Vec<_>>())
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
    Ok(match port {
        Some(p) if p != "443" => format!("https://{host}:{p}"),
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
    /// The most addresses counted at once; beyond it, new addresses share one count.
    pub addresses_counted: usize,
    /// How long requests in hand may take to finish when the host asks the door to stop.
    pub stop_time: Duration,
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
        addresses_counted: 4096,
        stop_time: Duration::from_secs(5),
    };
}

/// Requests per minute, per address and in all, in fixed windows of a minute. Its memory is
/// bounded: at most `addresses_counted` addresses, and the rest share one count. The door has two:
/// with allowed ranges set, the addresses outside them are counted apart.
struct Rate {
    limits: Limits,
    state: Mutex<RateState>,
}

struct RateState {
    window: Instant,
    all: u32,
    per: HashMap<IpAddr, u32>,
    others: u32,
}

impl Rate {
    fn new(limits: Limits) -> Self {
        Self {
            limits,
            state: Mutex::new(RateState {
                window: Instant::now(),
                all: 0,
                per: HashMap::new(),
                others: 0,
            }),
        }
    }

    /// Count one request from `ip`; `Err(seconds)` until the window ends when over a limit.
    fn take(&self, ip: IpAddr) -> Result<(), u64> {
        let minute = Duration::from_secs(60);
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if now.duration_since(s.window) >= minute {
            s.window = now;
            s.all = 0;
            s.per.clear();
            s.others = 0;
        }
        let wait = (minute
            .saturating_sub(now.duration_since(s.window))
            .as_secs())
        .max(1);
        if s.all >= self.limits.all_per_minute {
            return Err(wait);
        }
        let full = s.per.len() >= self.limits.addresses_counted;
        let count = match s.per.get_mut(&ip) {
            Some(c) => c,
            None if full => &mut s.others,
            None => s.per.entry(ip).or_insert(0),
        };
        if *count >= self.limits.per_address_per_minute {
            return Err(wait);
        }
        *count += 1;
        s.all += 1;
        Ok(())
    }
}

/// Connections open now, in all and per address. An entry goes when its count reaches 0, so the
/// map holds at most `connections` addresses.
struct Open {
    limits: Limits,
    per_address: bool,
    state: Mutex<(usize, HashMap<IpAddr, usize>)>,
}

/// One connection's place; it is given back when dropped.
struct Place {
    open: Arc<Open>,
    ip: IpAddr,
}

impl Open {
    fn take(self: &Arc<Self>, ip: IpAddr) -> Option<Place> {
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

/// Someone signed in: who they are. Nothing makes one yet; rust-07c does.
#[derive(Debug)]
pub struct Caller {
    #[expect(dead_code, reason = "rust-07c fills it, when a token can be valid")]
    login: String,
}

/// Is this token valid, and whose is it? The one place it is decided, before any MCP code.
/// Nobody can sign in yet, so the answer is always no: there is no setting, flag or build
/// feature that skips it.
fn who(_token: Option<&str>) -> Option<Caller> {
    None
}

/// The bearer token of a request, if it has one in the `Authorization` header (the only place a
/// token is read: not a query, a cookie or any other header).
fn bearer(request: &Request<Incoming>) -> Option<&str> {
    let value = request
        .headers()
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, token) = value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

// ─── The door ───

type Body = BoxBody<Bytes, Infallible>;

/// The MCP server behind sign-in: it offers nothing (no tool, no prompt) until rust-07d.
#[derive(Clone)]
struct Nothing;

impl rmcp::ServerHandler for Nothing {}

struct Door {
    settings: Settings,
    limits: Limits,
    /// The count of those who may call: every address, or those in the allowed ranges.
    rate: Rate,
    /// The count of the addresses outside the allowed ranges, on the paths open to them.
    outside: Rate,
    mcp: StreamableHttpService<Nothing, LocalSessionManager>,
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

fn not_allowed(allow: &'static str) -> Response<Body> {
    let mut r = text(StatusCode::METHOD_NOT_ALLOWED, "");
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(allow));
    r
}

impl Door {
    fn new(settings: Settings, limits: Limits) -> Self {
        let host = settings.origin.trim_start_matches("https://").to_owned();
        let config = StreamableHttpServerConfig::default()
            .with_allowed_hosts([host])
            .with_allowed_origins([settings.origin.clone()])
            .with_max_request_body_bytes(limits.body_bytes)
            .with_json_response(true);
        let mcp = StreamableHttpService::new(
            || Ok(Nothing),
            Arc::new(LocalSessionManager::default()),
            config,
        );
        Self {
            rate: Rate::new(limits),
            outside: Rate::new(limits),
            settings,
            limits,
            mcp,
        }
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

    fn metadata(&self) -> Response<Body> {
        let body = serde_json::json!({
            "resource": self.settings.url,
            "authorization_servers": [self.settings.origin],
            "bearer_methods_supported": ["header"],
        })
        .to_string();
        let mut r = Response::new(Full::new(Bytes::from(body)).boxed());
        r.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        r
    }

    async fn answer(&self, peer: IpAddr, request: Request<Incoming>) -> Response<Body> {
        let Some(ip) = self.caller_address(peer, &request) else {
            return text(StatusCode::BAD_REQUEST, "");
        };
        // First, what is refused for where it comes from. It is refused before any count, so it
        // spends nothing of the allowance of those who may call.
        if let Some(origin) = request.headers().get(header::ORIGIN)
            && !origin
                .to_str()
                .is_ok_and(|o| o.eq_ignore_ascii_case(&self.settings.origin))
        {
            return text(StatusCode::FORBIDDEN, "");
        }
        let path = request.uri().path();
        let method = request.method();
        let outside =
            !self.settings.allow.is_empty() && !self.settings.allow.iter().any(|n| n.contains(ip));
        if outside && path == MCP_PATH {
            return text(StatusCode::FORBIDDEN, "");
        }
        // The other paths are open to every address. Those outside the ranges share a count of
        // their own, so a crowd of them cannot fill the count of those inside.
        let rate = if outside { &self.outside } else { &self.rate };
        if let Err(seconds) = rate.take(ip) {
            let mut r = text(StatusCode::TOO_MANY_REQUESTS, "");
            r.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
            return r;
        }
        if path == "/healthz" {
            return if method == Method::GET {
                text(StatusCode::OK, "ok\n")
            } else {
                not_allowed("GET")
            };
        }
        if path == METADATA_PATH || path == format!("{METADATA_PATH}{MCP_PATH}") {
            return if method == Method::GET {
                self.metadata()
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
        let Some(_caller) = who(bearer(&request)) else {
            let mut r = text(StatusCode::UNAUTHORIZED, "");
            let challenge = format!(
                "Bearer resource_metadata=\"{}\"",
                self.settings.metadata_url()
            );
            if let Ok(v) = HeaderValue::from_str(&challenge) {
                r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
            }
            return r;
        };
        // Signed in (rust-07c): the request goes on to rmcp, its body read to its limit only.
        let (parts, body) = request.into_parts();
        let limited = Request::from_parts(parts, Limited::new(body, self.limits.body_bytes));
        self.mcp.handle(limited).await
    }
}

/// One line per request: method, path (no query), status; the address only if asked for.
fn log(door: &Door, method: &Method, path: &str, status: StatusCode, ip: IpAddr) {
    let path: String = path.chars().take(200).collect();
    if door.settings.log_addresses {
        eprintln!("agent-tale-mcp: {method} {path} {} {ip}", status.as_u16());
    } else {
        eprintln!("agent-tale-mcp: {method} {path} {}", status.as_u16());
    }
}

/// Serve on `listener` until `stop` says so; then finish what is in hand within the stop time.
pub async fn serve(
    listener: tokio::net::TcpListener,
    settings: Settings,
    limits: Limits,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let open = Arc::new(Open {
        limits,
        per_address: settings.proxies == 0,
        state: Mutex::new((0, HashMap::new())),
    });
    let door = Arc::new(Door::new(settings, limits));
    let mut connections = tokio::task::JoinSet::new();
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            // Let go of each connection that has ended: the set keeps a finished task until it
            // is joined, so without this the door grows with every connection, for ever.
            Some(_) = connections.join_next() => continue,
            _ = stop.changed() => break,
        };
        let Ok((stream, peer)) = accepted else {
            continue;
        };
        // Too many open, in all or from this address: closed at once, unread.
        let Some(place) = open.take(plain(peer.ip())) else {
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
                    let response =
                        in_time(door.limits.request_time, door.answer(peer.ip(), request)).await;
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
                    let _ = tokio::time::timeout(limits.stop_time, connection).await;
                }
            }
        });
    }
    // Stopping: no new connection; those in hand finish within the stop time.
    let _ = tokio::time::timeout(limits.stop_time + Duration::from_secs(1), async {
        while connections.join_next().await.is_some() {}
    })
    .await;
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

// ─── The two modes ───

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
    runtime.block_on(async move {
        let at = settings.listen_on();
        let listener = match tokio::net::TcpListener::bind(at).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("agent-tale-mcp: cannot listen on {at}: {e}");
                return ExitCode::from(1);
            }
        };
        let bound = listener.local_addr().unwrap_or(at);
        eprintln!(
            "agent-tale-mcp: the remote door listens on http://{bound}, for {}. Sign-in is \
             required, and nobody can sign in yet.",
            settings.url
        );
        let (tell, stop) = tokio::sync::watch::channel(false);
        tokio::spawn(async move {
            stopped().await;
            eprintln!("agent-tale-mcp: asked to stop: finishing the requests in hand.");
            let _ = tell.send(true);
        });
        serve(listener, settings, Limits::DEFAULT, stop).await;
        eprintln!("agent-tale-mcp: stopped.");
        ExitCode::SUCCESS
    })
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

/// `--remote-check`: what is right and what is wrong, one line each. It listens on nothing.
pub fn check() -> ExitCode {
    let mut good = true;
    match Settings::from_env() {
        Ok(s) => {
            say_check(
                true,
                &format!("the settings: the door's address is {}", s.url),
            );
            say_check(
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
            good = false;
            for w in wrong {
                say_check(false, &w);
            }
        }
    }
    match secure_connections_here() {
        Ok(()) => say_check(true, "this processor can make secure connections"),
        Err(why) => {
            say_check(false, &why);
            eprintln!("agent-tale-mcp: the check is not complete: GitHub was not asked.");
            return ExitCode::from(1);
        }
    }
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(Arc::new(rustls_graviola::default_provider()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .build()
        .into();
    match agent.get(CHECK_URL).call() {
        Ok(r) if r.status().is_success() => say_check(
            true,
            &format!(
                "GitHub answered: {} {} from {CHECK_URL}, over rustls with graviola and \
                 Mozilla's roots",
                r.status().as_u16(),
                r.status().canonical_reason().unwrap_or("")
            ),
        ),
        Ok(r) => {
            good = false;
            say_check(
                false,
                &format!("GitHub answered {} from {CHECK_URL}", r.status().as_u16()),
            );
        }
        Err(e) => {
            good = false;
            say_check(false, &format!("GitHub did not answer {CHECK_URL}: {e}"));
        }
    }
    if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// A line of the check, on standard error as everything this program says.
fn say_check(ok: bool, line: &str) {
    eprintln!("{}  {line}", if ok { "ok   " } else { "WRONG" });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_settings_are_read_and_each_wrong_one_is_named_without_its_value() {
        let s = Settings::read(&vars(&[(
            "AGENT_TALE_DOOR_URL",
            "https://Door.Example.com/mcp",
        )]))
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(s.url, "https://Door.Example.com/mcp");
        assert_eq!(s.origin, "https://door.example.com");
        assert_eq!(s.port, 8787);
        assert!(!s.all_addresses && s.proxies == 0 && s.allow.is_empty() && !s.log_addresses);
        assert_eq!(
            s.metadata_url(),
            "https://door.example.com/.well-known/oauth-protected-resource/mcp"
        );
        let s = Settings::read(&vars(&[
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
        for (list, wrong) in [
            (vec![], "AGENT_TALE_DOOR_URL is not set"),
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
        ] {
            let mut all = vars(&list);
            if !list.iter().any(|(k, _)| *k == "AGENT_TALE_DOOR_URL")
                && wrong != "AGENT_TALE_DOOR_URL is not set"
            {
                all.push((
                    "AGENT_TALE_DOOR_URL".into(),
                    "https://door.example.com/mcp".into(),
                ));
            }
            let e = Settings::read(&all).err().unwrap_or_default().join(" | ");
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
        let limits = Limits {
            per_address_per_minute: 3,
            all_per_minute: 5,
            addresses_counted: 2,
            ..Limits::DEFAULT
        };
        let rate = Rate::new(limits);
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
        let rate = Rate::new(Limits {
            all_per_minute: 1000,
            ..limits
        });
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
        let a: IpAddr = "10.0.0.1".parse().unwrap_or_else(|_| panic!());
        let b: IpAddr = "10.0.0.2".parse().unwrap_or_else(|_| panic!());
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

    #[test]
    fn sign_in_says_no_to_every_token() {
        for token in [
            None,
            Some(""),
            Some("x"),
            Some("ghp_0000"),
            Some("admin"),
            Some("Bearer"),
        ] {
            assert!(who(token).is_none(), "{token:?}");
        }
    }

    // ─── Live, in this process, with small limits ───

    /// A door on 127.0.0.1, served on its own thread; dropping the handle stops it.
    struct Live {
        at: SocketAddr,
        stop: Option<tokio::sync::watch::Sender<bool>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Live {
        fn start(limits: Limits) -> Self {
            let settings = Settings::read(&vars(&[(
                "AGENT_TALE_DOOR_URL",
                "https://door.example.com/mcp",
            )]))
            .unwrap_or_else(|e| panic!("{e:?}"));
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
                    serve(listener, settings, limits, stop).await;
                });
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

    /// What rmcp's service behind sign-in answers, for the two revisions Claude may speak. Only
    /// a test reaches it: in the program, nothing gets past [`who`]. Its handler offers nothing.
    #[test]
    fn behind_sign_in_rmcp_answers_both_revisions_and_offers_nothing() {
        let settings = Settings::read(&vars(&[(
            "AGENT_TALE_DOOR_URL",
            "https://door.example.com/mcp",
        )]))
        .unwrap_or_else(|e| panic!("{e:?}"));
        let door = Door::new(settings, Limits::DEFAULT);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap_or_else(|e| panic!("{e}"));
        let ask =
            |body: serde_json::Value, extra: &[(&str, &str)]| -> (u16, serde_json::Value, String) {
                let mut request = Request::builder()
                    .method(Method::POST)
                    .uri("/mcp")
                    .header(header::HOST, "door.example.com")
                    .header(header::ORIGIN, "https://door.example.com")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::ACCEPT, "application/json, text/event-stream");
                for (k, v) in extra {
                    request = request.header(*k, *v);
                }
                let request = request
                    .body(Full::new(Bytes::from(body.to_string())))
                    .unwrap_or_else(|e| panic!("{e}"));
                runtime.block_on(async {
                    let response = door.mcp.handle(request).await;
                    let status = response.status().as_u16();
                    let session = response
                        .headers()
                        .get("mcp-session-id")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    let bytes = response
                        .into_body()
                        .collect()
                        .await
                        .map(|b| b.to_bytes())
                        .unwrap_or_default();
                    let raw = String::from_utf8_lossy(&bytes).into_owned();
                    // A JSON answer, or the data line of a one-event stream.
                    let json = serde_json::from_str(&raw)
                        .or_else(|_| {
                            raw.lines()
                                .filter_map(|l| l.strip_prefix("data:"))
                                .find_map(|d| serde_json::from_str(d.trim()).ok())
                                .ok_or(())
                        })
                        .unwrap_or_else(|_| serde_json::json!({ "raw": raw }));
                    (status, json, session)
                })
            };
        // 2025-11-25: initialize, then the tools and prompts it offers.
        let (status, answer, session) = ask(
            serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}),
            &[],
        );
        assert_eq!(status, 200, "{answer}");
        assert_eq!(
            answer["result"]["protocolVersion"], "2025-11-25",
            "{answer}"
        );
        assert!(!session.is_empty(), "a session for 2025-11-25");
        let (_, tools, _) = ask(
            serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            &[
                ("mcp-session-id", &session),
                ("mcp-protocol-version", "2025-11-25"),
            ],
        );
        eprintln!("2025-11-25 tools/list: {tools}");
        assert!(tools.get("result").is_none(), "it offers no tools: {tools}");
        // 2026-07-28: the stateless form, with no handshake.
        let meta = serde_json::json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "t", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}
        });
        let (status, discover, _) = ask(
            serde_json::json!({"jsonrpc":"2.0","id":3,"method":"server/discover","params":{"_meta": meta}}),
            &[
                ("mcp-protocol-version", "2026-07-28"),
                ("mcp-method", "server/discover"),
            ],
        );
        eprintln!("2026-07-28 server/discover: {status} {discover}");
        assert_eq!(status, 200, "{discover}");
        assert!(discover.get("result").is_some(), "{discover}");
        assert!(
            discover.to_string().contains("2026-07-28"),
            "it speaks 2026-07-28: {discover}"
        );
    }
}
