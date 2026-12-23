//! What a person's browser is given while signing in (rust-07c2): the pages' words and their HTML,
//! and the redirects between the steps. There is no script and no inline style, and nothing comes
//! from anywhere else: the stylesheet and its files are served by the door itself (`look.rs`,
//! which holds every colour and measure). Every value put in a page is escaped.
//!
//! The words are the engine's and no theme's: what a page tells a person is a safety matter.

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::header::{self, HeaderValue};
use hyper::{Response, StatusCode};

use super::Body;
use super::look::{self, Look};
use crate::wire;

/// Why there is nothing to allow: one page each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The account GitHub named is not on the owner's list. The page says nothing of who is.
    NotListed,
    /// The form or the return from GitHub is too old, used, unreadable or from another browser.
    Expired,
    /// The app, or the address it would be answered at, is not one the door knows.
    UnknownLink,
    /// Too many requests, or too many sign-ins at once.
    TooMany,
    /// GitHub did not say in time who the person is.
    GitHubSilent,
    GitHubRefused,
    /// The GitHub App gives tokens that never run out.
    NoExpiry,
    /// The door itself cannot go on.
    DoorProblem,
}

struct Words {
    /// The browser tab's.
    tab: &'static str,
    title: &'static str,
    lead: &'static str,
    steps: [&'static str; 2],
    last: Option<&'static str>,
}

const NOT_YOUR_ACCOUNT: Option<&str> = Some("Nothing is wrong with your account.");

impl Message {
    fn words(self) -> Words {
        let words = |tab, title, lead, steps, last| Words {
            tab,
            title,
            lead,
            steps,
            last,
        };
        match self {
            Self::NotListed => words(
                "Not on the list",
                "This account is not on the list.",
                "GitHub knows you, but the owner of this door has not listed your account.",
                [
                    "Send the owner your GitHub username.",
                    "When they have added you, go back to Claude and connect again.",
                ],
                Some(
                    "Used the wrong GitHub account? Connect again from Claude and choose the \
                     other one.",
                ),
            ),
            Self::Expired => words(
                "Sign-in expired",
                "This sign-in has expired.",
                "A sign-in has to be finished within ten minutes, in the browser that started it.",
                ["Close this page.", "Go back to Claude and connect again."],
                NOT_YOUR_ACCOUNT,
            ),
            Self::UnknownLink => words(
                "Link cannot be used",
                "This link cannot be used.",
                "It does not name an app and an address this door knows. Nothing was sent \
                 anywhere.",
                [
                    "Close this page.",
                    "Connect from Claude itself, not from a link someone sent you.",
                ],
                None,
            ),
            Self::TooMany => words(
                "Too many tries",
                "Too many tries just now.",
                "This door answers only so many in a minute.",
                ["Wait a minute.", "Go back to Claude and connect again."],
                NOT_YOUR_ACCOUNT,
            ),
            Self::GitHubSilent => words(
                "GitHub did not answer",
                "GitHub did not answer.",
                "The door could not learn from GitHub who you are.",
                ["Wait a minute.", "Go back to Claude and connect again."],
                NOT_YOUR_ACCOUNT,
            ),
            Self::GitHubRefused => words(
                "Sign-in not accepted",
                "GitHub did not accept this sign-in.",
                "It gave this door no way to know who you are.",
                [
                    "Go back to Claude and connect again.",
                    "If it happens again, tell the owner of this door.",
                ],
                None,
            ),
            Self::NoExpiry => words(
                "One thing to fix",
                "The owner has one thing to fix.",
                "This door's GitHub App gives tokens that never run out, and the door does not \
                 take those.",
                [
                    "Tell the owner to turn on \"Expire user authorization tokens\" in the \
                     GitHub App.",
                    "When that is done, go back to Claude and connect again.",
                ],
                NOT_YOUR_ACCOUNT,
            ),
            Self::DoorProblem => words(
                "The door has a problem",
                "The door has a problem.",
                "It cannot go on with this sign-in now.",
                [
                    "Wait a minute, then connect again from Claude.",
                    "If it happens again, tell the owner of this door.",
                ],
                NOT_YOUR_ACCOUNT,
            ),
        }
    }
}

/// What the consent page tells a person.
pub struct Consent<'a> {
    /// The app's name, from the door's own table.
    pub name: &'a str,
    /// The host of its `client_id`.
    pub from: &'a str,
    /// The host the answer goes to.
    pub answer: &'a str,
    /// The answer goes to a program on this computer.
    pub loopback: bool,
    /// The door's address.
    pub door: &'a str,
    /// The sealed form.
    pub form: &'a str,
    /// Every place the form's redirects may lead.
    pub form_action: &'a str,
}

/// What every page has around its words: the door's host in the bar, and the look.
pub struct Frame {
    host: String,
    look: Look,
}

impl Frame {
    /// `origin` is the door's own, `https://<host>`.
    pub fn new(origin: &str, look: Look) -> Self {
        let host = origin.split_once("://").map_or(origin, |(_, host)| host);
        Self {
            host: host.to_owned(),
            look,
        }
    }

    /// The headers every sign-in page has. `form_action` is where a form on it may lead,
    /// redirects included: a browser holds the whole chain after a form to it.
    fn page(&self, status: StatusCode, tab: &str, main: &str, form_action: &str) -> Response<Body> {
        let body = format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <title>{tab}</title>\n<link rel=\"stylesheet\" href=\"{css}\">\n</head>\n<body>\n\
             <header class=\"bar\"><div class=\"in\">{host}</div></header>\n\
             <main class=\"page\">\n{main}</main>\n\
             <footer class=\"foot\"><div class=\"in\">Made with Agent-Tale</div></footer>\n\
             </body>\n</html>\n",
            tab = wire::html(tab),
            css = wire::html(&self.look.stylesheet()),
            host = wire::html(&self.host),
        );
        let mut response = Response::new(Full::new(Bytes::from(body)).boxed());
        *response.status_mut() = status;
        let headers = response.headers_mut();
        for (name, value) in [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_FRAME_OPTIONS, "DENY"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            // Not `no-referrer`: a browser would then send `Origin: null` with the form.
            (header::REFERRER_POLICY, "same-origin"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        let policy = format!(
            "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; \
             base-uri 'none'; frame-ancestors 'none'; form-action {form_action}"
        );
        if let Ok(policy) = HeaderValue::from_str(&policy) {
            headers.insert(header::CONTENT_SECURITY_POLICY, policy);
        }
        if !status.is_success() {
            headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
        }
        response
    }

    /// Sign-in cannot go on. Every word is fixed: nothing a request said is ever repeated here.
    pub fn stopped(&self, status: StatusCode, why: Message) -> Response<Body> {
        let words = why.words();
        let steps: String = words
            .steps
            .iter()
            .map(|step| format!("<li>{}</li>\n", wire::html(step)))
            .collect();
        let last = words.last.map_or_else(String::new, |last| {
            format!("<p class=\"quiet\">{}</p>\n", wire::html(last))
        });
        // An expired page can follow a sign-in that did go through: `/callback` loaded again.
        let label = match why {
            Message::Expired => "Nothing new was allowed",
            _ => "Nothing was allowed",
        };
        let main = format!(
            "<div>\n<p class=\"label\">{label}</p>\n<h1>{title}</h1>\n\
             <p class=\"lead\">{lead}</p>\n</div>\n<ol class=\"steps side\">\n{steps}</ol>\n{last}",
            title = wire::html(words.title),
            lead = wire::html(words.lead),
        );
        self.page(status, words.tab, &main, "'none'")
    }

    /// "Allow this app?" It names no account, author or journal: a stranger can open it.
    pub fn consent(&self, page_for: &Consent<'_>) -> Response<Body> {
        let name = wire::html(page_for.name);
        let (asking, answer, care) = if page_for.loopback {
            (
                wire::html(&format!("{}, from {}", page_for.name, page_for.from)),
                wire::html(&format!("{}, on this computer", page_for.answer)),
                "<p class=\"alert\"><strong>Only allow this if you just started it \
                 yourself.</strong> Any program on this computer could be asking.</p>",
            )
        } else {
            (
                wire::html(page_for.from),
                wire::html(page_for.answer),
                "<p class=\"care\"><strong>Only allow this if you just started it in your own \
                 Claude.</strong> <span class=\"quiet\">Anyone can send you a link to this \
                 page.</span></p>",
            )
        };
        let main = format!(
            "<div>\n<p class=\"label\">Step 1 of 2</p>\n<h1>Allow {name}?</h1>\n\
             <p class=\"lead\">It wants to read and write tales in this journal, as the authors \
             its owner listed for you.</p>\n</div>\n\
             <dl class=\"path side\">\n<div><dt>Asking</dt><dd>{asking}</dd></div>\n\
             <div class=\"door\"><dt>To use this door</dt><dd>{door}</dd></div>\n\
             <div><dt>The answer goes to</dt><dd>{answer}</dd></div>\n</dl>\n{care}\n\
             <form class=\"choose\" method=\"post\" action=\"/authorize\">\n\
             <input type=\"hidden\" name=\"form\" value=\"{form}\">\n\
             <button class=\"go\" type=\"submit\" name=\"action\" value=\"allow\">Allow, then sign \
             in on GitHub&nbsp;→</button>\n\
             <button type=\"submit\" name=\"action\" value=\"cancel\">Cancel</button>\n</form>\n\
             <p class=\"small\">You sign in on GitHub's own page. This door never sees your \
             password.</p>\n",
            door = wire::html(page_for.door),
            form = wire::html(page_for.form),
        );
        self.page(
            StatusCode::OK,
            &format!("Allow {}?", page_for.name),
            &main,
            page_for.form_action,
        )
    }

    /// Is this the address of a file big enough to have a count in all?
    pub fn is_big(&self, path: &str) -> bool {
        self.look.file(path).is_some_and(look::File::is_big)
    }

    /// A file of the look. It is named by a hash of its content, so it may be kept for a year.
    pub fn file(&self, path: &str) -> Option<Response<Body>> {
        let file = self.look.file(path)?;
        let mut response = Response::new(Full::new(file.body.clone()).boxed());
        let headers = response.headers_mut();
        for (name, value) in [
            (header::CONTENT_TYPE, file.content_type),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            // An SVG opened on its own is a page, at the address where the sign-in cookies
            // live: it may load nothing and run nothing.
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox",
            ),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        Some(response)
    }

    /// Send the browser on. `303`, so that a form's `POST` is not sent again where it goes.
    pub fn redirect(&self, to: &str) -> Response<Body> {
        let Ok(to) = HeaderValue::from_str(to) else {
            return self.stopped(StatusCode::BAD_REQUEST, Message::DoorProblem);
        };
        let mut response = Response::new(Full::new(Bytes::new()).boxed());
        *response.status_mut() = StatusCode::SEE_OTHER;
        let headers = response.headers_mut();
        headers.insert(header::LOCATION, to);
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Message; 8] = [
        Message::NotListed,
        Message::Expired,
        Message::UnknownLink,
        Message::TooMany,
        Message::GitHubSilent,
        Message::GitHubRefused,
        Message::NoExpiry,
        Message::DoorProblem,
    ];

    fn text(response: Response<Body>) -> (String, String) {
        let policy = response
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap_or_else(|e| panic!("{e}"));
        let body = runtime
            .block_on(response.into_body().collect())
            .unwrap_or_default()
            .to_bytes();
        (policy, String::from_utf8_lossy(&body).into_owned())
    }

    /// Every page there is: the two kinds of consent, and every message.
    fn every_page(frame: &Frame) -> Vec<(String, String)> {
        let mut pages: Vec<(String, String)> = ALL
            .into_iter()
            .map(|why| text(frame.stopped(StatusCode::FORBIDDEN, why)))
            .collect();
        for loopback in [false, true] {
            pages.push(text(frame.consent(&Consent {
                name: "<name>",
                from: "\"from\"",
                answer: "'answer'",
                loopback,
                door: "<script>",
                form: "\"><script>",
                form_action: "'self'",
            })));
        }
        pages
    }

    #[test]
    fn every_page_has_the_policy_no_inline_style_and_nothing_from_elsewhere() {
        let frame = Frame::new("https://door.example.com", Look::built_in());
        for (policy, body) in every_page(&frame) {
            let form_action = if body.contains("<form") {
                "'self'"
            } else {
                "'none'"
            };
            assert_eq!(
                policy,
                format!(
                    "default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; \
                     base-uri 'none'; frame-ancestors 'none'; form-action {form_action}"
                )
            );
            for never in [
                "style=",
                "<style",
                "<script",
                "src=",
                "@import",
                "http-equiv",
            ] {
                assert!(!body.contains(never), "{never}: {body}");
            }
            // The one address a page asks for is the door's own stylesheet.
            assert_eq!(body.matches("href=").count(), 1, "{body}");
            assert!(body.contains(&format!(
                "<link rel=\"stylesheet\" href=\"{}\">",
                frame.look.stylesheet()
            )));
            assert!(body.contains("<div class=\"in\">door.example.com</div>"));
            assert!(body.contains("Made with Agent-Tale"));
        }
    }

    #[test]
    fn each_message_says_that_nothing_was_allowed_and_what_to_do() {
        let frame = Frame::new("https://door.example.com", Look::built_in());
        for why in ALL {
            let (_, body) = text(frame.stopped(StatusCode::OK, why));
            let label = if why == Message::Expired {
                "Nothing new was allowed"
            } else {
                "Nothing was allowed"
            };
            assert!(body.contains(&format!("<p class=\"label\">{label}</p>")));
            assert_eq!(body.matches("<li>").count(), 2, "{body}");
            assert_eq!(
                body.matches("<p class=\"quiet\">").count(),
                usize::from(why.words().last.is_some())
            );
            assert!(!body.contains("<form"));
        }
    }
}
