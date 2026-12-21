//! rust-07a, a trial (Vashira, 21 Dec 2026): can this program gain an HTTP server and an HTTPS
//! client and stay pure Rust, static, and able to run in an empty root? Two modes, off unless
//! asked, and neither is the remote door:
//!
//! - `--trial-listen[=<address>]` listens on `PORT` (else 8787), on 127.0.0.1 unless an address
//!   is given. It answers `GET /healthz` with 200, and everything else with 401. No tool, no
//!   prompt and no file of a journal is reachable through it: it opens no journal at all.
//! - `--trial-check-https` makes one HTTPS GET to <https://api.github.com/zen>, with no token,
//!   through ureq, rustls, graviola and the roots that come with the program, prints the status
//!   and stops. It sends nothing else.
//!
//! Both first check that graviola can run on this processor: it panics on one that lacks the
//! instructions it needs, so the door says so and stops instead.
//!
//! Everything it says goes to standard error, as everywhere in this program.

use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;

/// The port when `PORT` is not set.
pub const DEFAULT_PORT: u16 = 8787;

/// The one address the check asks.
pub const CHECK_URL: &str = "https://api.github.com/zen";

/// What the processor must have for graviola, by its own check, and BMI2 and POPCNT on x86-64 as
/// well: graviola's `util::is_cpu_supported()` (0.4.6) leaves both out on x86-64 (its issue #252),
/// yet its X25519 and big-number code use `mulx`, a BMI2 instruction, without checking for it.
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
        "this processor lacks instructions its secure connections need ({needs}), so the door \
         cannot make secure connections here"
    ))
}

/// Where to listen: `PORT` if set, else 8787; on `host`, else 127.0.0.1.
pub fn address(host: Option<&str>, port: Option<&str>) -> Result<SocketAddr, String> {
    let ip: IpAddr = match host {
        None => IpAddr::V4(Ipv4Addr::LOCALHOST),
        Some(h) => h
            .parse()
            .map_err(|_| format!("--trial-listen: '{h}' is not an IP address"))?,
    };
    let port = match port.map(str::trim) {
        None | Some("") => DEFAULT_PORT,
        Some(p) => p
            .parse()
            .map_err(|_| format!("PORT is '{p}', not a port number"))?,
    };
    Ok(SocketAddr::new(ip, port))
}

/// The one answer the listener gives: 200 for `GET /healthz`, 401 for everything else.
fn answer(method: &Method, path: &str) -> Response<String> {
    let (status, body) = if method == Method::GET && path == "/healthz" {
        (StatusCode::OK, "ok\n")
    } else {
        (
            StatusCode::UNAUTHORIZED,
            "agent-tale-mcp: a trial (rust-07a), not the remote door: nothing here but /healthz\n",
        )
    };
    let mut response = Response::new(body.to_owned());
    *response.status_mut() = status;
    response
}

async fn handle(request: Request<Incoming>) -> Result<Response<String>, Infallible> {
    Ok(answer(request.method(), request.uri().path()))
}

/// `--trial-listen`: until the program is stopped.
pub fn listen(at: SocketAddr) -> ExitCode {
    if let Err(why) = secure_connections_here() {
        eprintln!("agent-tale-mcp: {why}.");
        return ExitCode::from(1);
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("agent-tale-mcp: cannot start: {e}");
            return ExitCode::from(1);
        }
    };
    runtime.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(at).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("agent-tale-mcp: cannot listen on {at}: {e}");
                return ExitCode::from(1);
            }
        };
        let bound = listener.local_addr().unwrap_or(at);
        eprintln!(
            "agent-tale-mcp: a trial (rust-07a), not the remote door: listening on http://{bound}, \
             GET /healthz only"
        );
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            tokio::spawn(async move {
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service_fn(handle))
                    .await;
            });
        }
    })
}

/// `--trial-check-https`: one request, its status, and stop.
pub fn check_https() -> ExitCode {
    if let Err(why) = secure_connections_here() {
        eprintln!("agent-tale-mcp: {why}.");
        return ExitCode::from(1);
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
        Ok(response) => {
            let status = response.status();
            eprintln!(
                "agent-tale-mcp: {CHECK_URL}: {} {} (over rustls, with graviola and Mozilla's roots)",
                status.as_u16(),
                status.canonical_reason().unwrap_or(""),
            );
            if status.is_success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("agent-tale-mcp: {CHECK_URL}: no answer: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_listens_on_port_else_8787_on_localhost_unless_told() {
        assert_eq!(
            address(None, None),
            Ok("127.0.0.1:8787".parse().unwrap_or_else(|_| unreachable!()))
        );
        assert_eq!(
            address(None, Some("9000")),
            Ok("127.0.0.1:9000".parse().unwrap_or_else(|_| unreachable!()))
        );
        assert_eq!(
            address(Some("0.0.0.0"), Some("8080")),
            Ok("0.0.0.0:8080".parse().unwrap_or_else(|_| unreachable!()))
        );
        assert!(address(None, Some("http")).is_err());
        assert!(address(Some("example.com"), None).is_err());
    }

    #[test]
    fn only_get_healthz_is_answered() {
        assert_eq!(answer(&Method::GET, "/healthz").status(), StatusCode::OK);
        for (m, p) in [
            (Method::GET, "/"),
            (Method::POST, "/healthz"),
            (Method::GET, "/healthz/"),
            (Method::POST, "/mcp"),
            (Method::GET, "/tales"),
        ] {
            assert_eq!(answer(&m, p).status(), StatusCode::UNAUTHORIZED, "{m} {p}");
        }
    }
}
