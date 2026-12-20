//! The security header, owned by the engine (D40, D41). The engine writes it into every HTML
//! page a build makes, itself: the pages from a theme's templates, the not-found page among
//! them, and the redirects' pages. One fixed policy for every theme, kept here and nowhere
//! else; nothing a theme or a journal sets can change it.
//!
//! Where it goes: at the start of `<head>`, before anything that could load or run. When the
//! head starts with `<meta charset>` it goes just after that, so the page's encoding is still
//! the first thing said. A page must have a `<head>`, and nothing but its doctype, comments and
//! `<html>` may come before it; a page that writes its own `Content-Security-Policy` is refused.

use crate::scan::{Attr, Token, scan};

/// The policy: a page loads only from its own site, pictures included (and `data:` pictures,
/// written into the page); no inline script or style; no `<base>` elsewhere; no form sends
/// anything. Nothing is loaded from another site, so a theme or a tale cannot carry a tracking
/// picture (rust-15a).
pub const SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'";

/// The header as the engine writes it.
pub(crate) fn header_tag() -> String {
    format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{SECURITY_POLICY}\">")
}

/// Whether this tag sets a security policy (`Content-Security-Policy`, or its report-only
/// kind), which only the engine may.
pub(crate) fn is_policy(name: &str, attrs: &[Attr]) -> bool {
    name == "meta"
        && Attr::find(attrs, "http-equiv").is_some_and(|v| {
            v.trim()
                .to_ascii_lowercase()
                .starts_with("content-security-policy")
        })
}

/// Whether a page sets a policy of its own anywhere, a `<noscript>`'s content included (markup
/// to a browser that runs no scripts).
fn has_policy(html: &str) -> bool {
    scan(html).iter().any(|t| match t {
        Token::Start { name, attrs, .. } if is_policy(name, attrs) => true,
        Token::Start {
            name,
            text: Some((a, b)),
            ..
        } if name == "noscript" => has_policy(&html[*a..*b]),
        _ => false,
    })
}

/// `html` with the header written into its head. `Err` says what is wrong with the page, for a
/// message that names its template.
pub(crate) fn with_header(html: &str) -> Result<String, String> {
    let tokens = scan(html);
    if has_policy(html) {
        return Err(
            "writes its own Content-Security-Policy; the engine writes the security header into every page, so a theme must not (remove it from the template, or from one it extends or includes)"
                .to_owned(),
        );
    }
    let blank = |at: usize, end: usize| html[at..end].trim().is_empty();
    let mut head_end = None;
    let mut rest = tokens.iter().enumerate();
    for (_, token) in rest.by_ref() {
        match token {
            Token::Other { .. } => {}
            Token::Text { at, end } if blank(*at, *end) => {}
            Token::Start { name, .. } if name == "html" => {}
            Token::Start { name, end, .. } if name == "head" => {
                head_end = Some(*end);
                break;
            }
            Token::Start { name, .. } | Token::End { name, .. } => {
                return Err(format!(
                    "writes <{name}> before <head>; the security header must come first in the page, so only the doctype, comments and <html> may come before <head>"
                ));
            }
            Token::Text { .. } => {
                return Err(
                    "writes text before <head>; the security header must come first in the page, so only the doctype, comments and <html> may come before <head>"
                        .to_owned(),
                );
            }
        }
    }
    let Some(head_end) = head_end else {
        return Err(
            "has no <head>; the engine writes the security header at the start of <head>, so every page needs one"
                .to_owned(),
        );
    };
    // Just after `<meta charset>` when the head starts with it.
    let mut at = head_end;
    for (_, token) in rest {
        match token {
            Token::Text { at: a, end } if blank(*a, *end) => {}
            Token::Start {
                name, attrs, end, ..
            } if name == "meta" && Attr::find(attrs, "charset").is_some() => {
                at = *end;
                break;
            }
            _ => break,
        }
    }
    let tag = header_tag();
    let mut out = String::with_capacity(html.len() + tag.len() + 1);
    out.push_str(&html[..at]);
    out.push('\n');
    out.push_str(&tag);
    out.push_str(&html[at..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag() -> String {
        header_tag()
    }

    #[test]
    fn the_policy_needs_no_escaping() {
        assert_eq!(
            crate::theme::escape_html(SECURITY_POLICY).replace("&#39;", "'"),
            SECURITY_POLICY
        );
    }

    #[test]
    fn it_goes_after_the_charset_or_at_the_start_of_the_head() {
        let page = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>T</title>\n</head>\n<body></body>\n</html>\n";
        assert_eq!(
            with_header(page).as_deref(),
            Ok(format!("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n{}\n<title>T</title>\n</head>\n<body></body>\n</html>\n", tag()).as_str())
        );
        let page = "<!-- hi --><html><HEAD><title>T</title><meta charset=\"utf-8\"></head>";
        assert_eq!(
            with_header(page),
            Ok(format!(
                "<!-- hi --><html><HEAD>\n{}<title>T</title><meta charset=\"utf-8\"></head>",
                tag()
            ))
        );
    }

    #[test]
    fn a_page_without_a_head_or_with_something_before_it_is_refused() {
        for page in [
            "<html><title>T</title></html>",
            "<html><body><head></head></body></html>",
            "<html><script src=\"/x.js\"></script><head></head>",
            "hello<head></head>",
            "<!-- <head> --><p>",
        ] {
            assert!(with_header(page).is_err(), "{page}");
        }
    }

    #[test]
    fn a_page_with_its_own_policy_is_refused() {
        for page in [
            "<html><head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\"></head>",
            "<html><head></head><body><META HTTP-EQUIV=content-security-policy content=x></body>",
            "<html><head><meta http-equiv=\" Content-Security-Policy-Report-Only\" content=x>",
            "<html><head><noscript><meta http-equiv=Content-Security-Policy content=x></noscript></head>",
        ] {
            let e = with_header(page).err().unwrap_or_default();
            assert!(
                e.starts_with("writes its own Content-Security-Policy"),
                "{page}: {e}"
            );
        }
        // Words about the header in a tale are not a header.
        let page = "<html><head></head><body><p>&lt;meta http-equiv=\"Content-Security-Policy\"&gt;</p></body>";
        assert!(with_header(page).is_ok());
    }
}
