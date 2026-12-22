//! What a person's browser is given while signing in (rust-07c2): plain HTML, with no script, no
//! style and nothing from anywhere else, and the redirects between the steps. Every value put in a
//! page is escaped.

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::header::{self, HeaderValue};
use hyper::{Response, StatusCode};

use super::Body;
use crate::wire;

/// The headers every sign-in page has. `form_action` is where a form on it may lead, redirects
/// included: a browser holds the whole chain after a form to it.
fn page(status: StatusCode, title: &str, main: &str, form_action: &str) -> Response<Body> {
    let body = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n</head>\n<body>\n<main>\n<h1>{title}</h1>\n{main}</main>\n\
         </body>\n</html>\n",
        title = wire::html(title)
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
        "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action {form_action}"
    );
    if let Ok(policy) = HeaderValue::from_str(&policy) {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    if !status.is_success() {
        headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    response
}

/// Sign-in cannot go on. `why` is one or two sentences of fixed text: nothing a request said is
/// ever repeated here.
pub fn stopped(status: StatusCode, why: &'static str) -> Response<Body> {
    let main = format!("<p>{why}</p>\n<p>Go back to Claude and start again.</p>\n");
    page(status, "Sign-in stopped", &main, "'none'")
}

/// The account GitHub named is not on the owner's list. The page says nothing of who is.
pub fn not_listed() -> Response<Body> {
    page(
        StatusCode::FORBIDDEN,
        "Not on this door's list",
        "<p>You signed in on GitHub, but this account is not on this door's list, so nothing was \
         allowed.</p>\n<p>To ask to be added, give the door's owner your GitHub username. When the \
         owner has added you, go back to Claude and start again.</p>\n",
        "'none'",
    )
}

/// What the consent page tells a person.
pub struct Consent<'a> {
    /// The host of the app's `client_id`.
    pub app: &'a str,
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

/// "Allow this app?" It names no account, author or journal: a stranger can open it.
pub fn consent(page_for: &Consent<'_>) -> Response<Body> {
    let careful = if page_for.loopback {
        "This answer goes to a program on this computer. Any program on this computer could be \
         asking, so go on only if you just started this yourself."
    } else {
        "Go on only if you just started this yourself, in your own Claude. Someone else can send \
         you a link to this page."
    };
    let main = format!(
        "<p>An app from <strong>{app}</strong> asks to use this door.</p>\n\
         <ul>\n<li>The answer goes to <strong>{answer}</strong></li>\n\
         <li>This door is <strong>{door}</strong></li>\n</ul>\n\
         <p>If you allow it, the app can read and write tales in this journal, as the authors its \
         owner listed for you.</p>\n\
         <p>Next, GitHub's own page asks you to sign in.</p>\n\
         <p><strong>{careful}</strong></p>\n\
         <form method=\"post\" action=\"/authorize\">\n\
         <input type=\"hidden\" name=\"form\" value=\"{form}\">\n\
         <p><button type=\"submit\" name=\"action\" value=\"allow\">Allow</button>\n\
         <button type=\"submit\" name=\"action\" value=\"cancel\">Cancel</button></p>\n</form>\n",
        app = wire::html(page_for.app),
        answer = wire::html(page_for.answer),
        door = wire::html(page_for.door),
        form = wire::html(page_for.form),
    );
    page(
        StatusCode::OK,
        "Allow this app?",
        &main,
        page_for.form_action,
    )
}

/// Send the browser on. `303`, so that a form's `POST` is not sent again where it goes.
pub fn redirect(to: &str) -> Response<Body> {
    let Ok(to) = HeaderValue::from_str(to) else {
        return stopped(
            StatusCode::BAD_REQUEST,
            "That address cannot be sent to a browser.",
        );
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
