//! The apps that may ask to sign in (D54): Claude's, and no other. Each app's `client_id` is the
//! address of a document about it. **The door never fetches them:** what they held is written
//! here, as read on 22 Dec 2026 from:
//!
//! - <https://claude.ai/oauth/mcp-oauth-client-metadata> (the Claude apps)
//! - <https://claude.ai/oauth/claude-code-client-metadata> (Claude Code)

/// Where an app may be answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Redirects {
    /// This address and no other.
    Exactly(&'static str),
    /// A program on the person's own computer: `http://localhost/callback` or
    /// `http://127.0.0.1/callback`, with any port (RFC 8252).
    Loopback,
}

#[derive(Debug)]
pub struct App {
    pub client_id: &'static str,
    /// What the consent page calls it. The door's own word for it, never the request's.
    pub name: &'static str,
    /// The host of the `client_id`, which the consent page shows.
    pub host: &'static str,
    redirects: Redirects,
}

pub const APPS: [App; 2] = [
    App {
        client_id: "https://claude.ai/oauth/mcp-oauth-client-metadata",
        name: "claude.ai",
        host: "claude.ai",
        redirects: Redirects::Exactly("https://claude.ai/api/mcp/auth_callback"),
    },
    App {
        client_id: "https://claude.ai/oauth/claude-code-client-metadata",
        name: "Claude Code",
        host: "claude.ai",
        redirects: Redirects::Loopback,
    },
];

/// The app with exactly this `client_id`: its place in [`APPS`].
pub fn find(client_id: &str) -> Option<usize> {
    APPS.iter().position(|app| app.client_id == client_id)
}

/// What the app may be answered at, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Scheme, host and port: what `form-action` must allow.
    pub origin: String,
    /// Host and port, to show the person.
    pub host: String,
    /// A program on this computer.
    pub loopback: bool,
}

/// May this app be answered at this address? Nothing is parsed that need not be: an exact address
/// is compared whole, and a loopback one has its fixed start and end taken off, which leaves
/// nothing, or `:` and a port.
pub fn answer_at(app: usize, redirect_uri: &str) -> Option<Answer> {
    match APPS.get(app)?.redirects {
        Redirects::Exactly(address) => {
            if redirect_uri != address {
                return None;
            }
            let host = address.strip_prefix("https://")?.split('/').next()?;
            Some(Answer {
                origin: format!("https://{host}"),
                host: host.to_owned(),
                loopback: false,
            })
        }
        Redirects::Loopback => ["localhost", "127.0.0.1"].iter().find_map(|name| {
            let port = redirect_uri
                .strip_prefix("http://")?
                .strip_prefix(name)?
                .strip_suffix("/callback")?;
            if !port.is_empty() && !is_port(port.strip_prefix(':')?) {
                return None;
            }
            Some(Answer {
                origin: format!("http://{name}{port}"),
                host: format!("{name}{port}"),
                loopback: true,
            })
        }),
    }
}

/// 1 to 65535, in digits, with no leading zero.
fn is_port(text: &str) -> bool {
    !text.starts_with('0')
        && text.bytes().all(|b| b.is_ascii_digit())
        && text.parse::<u16>().is_ok_and(|port| port > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: usize = 0;
    const CODE: usize = 1;

    #[test]
    fn the_two_apps_and_no_other() {
        assert_eq!(
            find("https://claude.ai/oauth/mcp-oauth-client-metadata"),
            Some(WEB)
        );
        assert_eq!(
            find("https://claude.ai/oauth/claude-code-client-metadata"),
            Some(CODE)
        );
        for other in [
            "",
            "https://claude.ai/oauth/mcp-oauth-client-metadata/",
            "https://claude.ai/oauth/mcp-oauth-client-metadata?x",
            "https://CLAUDE.ai/oauth/mcp-oauth-client-metadata",
            "http://claude.ai/oauth/mcp-oauth-client-metadata",
            "https://claude.ai.evil.example/oauth/mcp-oauth-client-metadata",
            "Claude",
        ] {
            assert_eq!(find(other), None, "{other}");
        }
    }

    #[test]
    fn each_app_is_answered_at_its_own_addresses() {
        let web = answer_at(WEB, "https://claude.ai/api/mcp/auth_callback");
        assert_eq!(
            web.as_ref().map(|a| (a.origin.as_str(), a.loopback)),
            Some(("https://claude.ai", false))
        );
        for (address, origin) in [
            ("http://localhost/callback", "http://localhost"),
            ("http://127.0.0.1/callback", "http://127.0.0.1"),
            ("http://localhost:1/callback", "http://localhost:1"),
            ("http://127.0.0.1:65535/callback", "http://127.0.0.1:65535"),
        ] {
            let answer = answer_at(CODE, address);
            assert_eq!(
                answer.as_ref().map(|a| (a.origin.as_str(), a.loopback)),
                Some((origin, true)),
                "{address}"
            );
        }
    }

    #[test]
    fn nothing_near_an_address_is_the_address() {
        for wrong in [
            "",
            "https://claude.ai/api/mcp/auth_callback/",
            "https://claude.ai/api/mcp/auth_callback?x=1",
            "https://claude.ai/api/mcp/auth_callback#x",
            "https://claude.ai:443/api/mcp/auth_callback",
            "https://user@claude.ai/api/mcp/auth_callback",
            "https://claude.ai.evil.example/api/mcp/auth_callback",
            "https://claude.ai/api/mcp/auth_callback2",
            "http://claude.ai/api/mcp/auth_callback",
            "http://localhost/callback",
        ] {
            assert_eq!(answer_at(WEB, wrong), None, "{wrong}");
        }
        for wrong in [
            "https://claude.ai/api/mcp/auth_callback",
            "https://localhost/callback",
            "http://localhost/callback/",
            "http://localhost/callback?x=1",
            "http://localhost/callback#x",
            "http://localhost/other",
            "http://localhost//callback",
            "http://localhost:/callback",
            "http://localhost:0/callback",
            "http://localhost:080/callback",
            "http://localhost:65536/callback",
            "http://localhost:+80/callback",
            "http://localhost:80x/callback",
            "http://localhost:80@evil.example/callback",
            "http://user@localhost/callback",
            "http://localhost.evil.example/callback",
            "http://localhostx/callback",
            "http://127.0.0.1.evil.example/callback",
            "http://127.0.0.2/callback",
            "http://[::1]/callback",
            "http://0.0.0.0/callback",
            "HTTP://localhost/callback",
            "http://localhost:80/x/callback",
        ] {
            assert_eq!(answer_at(CODE, wrong), None, "{wrong}");
        }
        assert_eq!(answer_at(2, "http://localhost/callback"), None);
    }
}
