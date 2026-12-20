//! The checks of a built page (D40, D41): an early notice, for the journal's owner, of what the
//! security header would block in the reader's browser. The header is the guard; this says so
//! before a reader's browser has to.
//!
//! A page is refused for:
//!
//! 1. a `<script>` with code in it, or an event attribute (`onclick` and the rest);
//! 2. a `<style>` block, or a `style` attribute;
//! 3. a script that is not one of the theme's listed files;
//! 4. anything loaded from another site: a stylesheet, script, frame, object, font, picture,
//!    video or sound, a manifest, an SVG `<use>`; and what the header cannot block: a refresh
//!    that sends the reader to another site, `dns-prefetch` or `preconnect` to one, and `ping`;
//! 5. a `<base>` element, or a `javascript:` address.
//!
//! A theme's stylesheets are read for rule 4 as well: an `@import`, or any `url()`, that leads to
//! another site. A `data:` picture is the page's own, and passes. A link to another site
//! (`<a href>`) is not a load, and passes.
//!
//! It reads a page with [`crate::scan`], not a parser: what it could miss is said there and in
//! the pull request for rust-15.

use crate::scan::{Attr, Token, line_of, scan};

/// One thing a check found: the line, from 1, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub message: String,
    /// For a picture from another site: its address as the page writes it, so a caller can say
    /// which tale it came from.
    pub picture: Option<String>,
}

/// What a page is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    /// The theme's scripts, by their address in the site (`/assets/menu.js`).
    pub scripts: &'a [String],
    /// The site's address (`https://journal.example`), or empty. An address there is the site's
    /// own.
    pub site_url: &'a str,
    /// The page is a redirect's page the engine wrote: its refresh goes where the journal's
    /// settings say, which may be another site (D30).
    pub redirect: bool,
    /// The theme's files the site does not hold, by address (`/assets/style-news/a.woff2`): they
    /// go with a choice the journal did not make (D44). A page or stylesheet pointing at one is
    /// refused.
    pub unpublished: &'a [String],
}

/// Where an address leads.
#[derive(Debug, PartialEq, Eq)]
enum Lead {
    /// Inside the site: the path, from the root, without its query or fragment.
    Here(String),
    /// Anywhere else: another site, or a `data:` or other scheme.
    Away,
}

/// Every finding in the page at `page_path` (its path in the site: `tales/a/index.html`).
pub fn page(html: &str, page_path: &str, rules: &Rules) -> Vec<Finding> {
    let mut found = Vec::new();
    // What a `<noscript>` holds is text to a browser that runs scripts, and markup to one that
    // does not: it is read as both.
    let mut hidden: Vec<(usize, usize)> = Vec::new();
    let mut pictures: Vec<(usize, String)> = Vec::new();
    let mut note = |at: usize, message: String| {
        found.push(Finding {
            line: line_of(html, at),
            message,
            picture: None,
        });
    };
    for token in scan(html) {
        let Token::Start {
            name,
            attrs,
            at,
            text,
            ..
        } = token
        else {
            continue;
        };
        if name == "noscript"
            && let Some(range) = text
        {
            hidden.push(range);
        }
        let get = |key: &str| Attr::find(&attrs, key);
        let lead = |address: &str| lead(address, page_path, rules.site_url);
        let away = |address: &str| lead(address) == Lead::Away;

        // 1. Code in the page.
        for attr in &attrs {
            if is_event(&attr.name) {
                note(
                    at,
                    format!(
                        "<{name}> has an event attribute, {}; a page runs no code of its own: a theme's code is in its script files",
                        attr.name
                    ),
                );
            }
        }
        // 2. Style in the page.
        if attrs.iter().any(|a| a.name == "style") {
            note(
                at,
                format!(
                    "<{name}> has a style attribute; a page has no style of its own: a theme's style is in its stylesheets"
                ),
            );
        }
        // A picture in an old attribute: `<body background>`, `<td background>`.
        if let Some(address) = get("background") {
            pictures.push((at, address.to_owned()));
        }
        // A theme's file the site does not hold.
        for attr in &attrs {
            if !ADDRESSES.contains(&attr.name.as_str()) && attr.name != "imagesrcset" {
                continue;
            }
            let addresses = if attr.name.ends_with("srcset") {
                srcset(&attr.value)
            } else if attr.name == "ping" {
                attr.value
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect()
            } else {
                vec![attr.value.clone()]
            };
            for address in addresses {
                if let Lead::Here(path) = lead(&address)
                    && rules.unpublished.contains(&path)
                {
                    note(at, unpublished_message(&address));
                }
            }
        }
        // 5. Addresses that run code.
        for attr in &attrs {
            if runs_code(&name, &attr.name, &attr.value) {
                note(
                    at,
                    format!(
                        "<{name}> has a javascript: address in {}; an address leads somewhere, it does not run code",
                        attr.name
                    ),
                );
            }
        }
        match name.as_str() {
            "script" => {
                let code = text.is_some_and(|(a, b)| !html[a..b].trim().is_empty());
                if code {
                    note(
                        at,
                        "a <script> with code in it; a theme's code is in its script files, listed in theme.yaml"
                            .to_owned(),
                    );
                }
                // An SVG script names its file in `href`.
                let src = get("src").or_else(|| get("href")).or_else(|| get("xlink:href"));
                if let Some(src) = src {
                    match lead(src) {
                        Lead::Away => note(
                            at,
                            format!("loads a script from another site: {src}"),
                        ),
                        Lead::Here(path) if !rules.scripts.contains(&path) => note(
                            at,
                            format!(
                                "loads {src}, which is not one of the theme's scripts; every script a page runs is listed in theme.yaml"
                            ),
                        ),
                        Lead::Here(_) => {}
                    }
                }
            }
            "style" => note(
                at,
                "a <style> block; a page has no style of its own: a theme's style is in its stylesheets"
                    .to_owned(),
            ),
            "base" => note(
                at,
                "a <base> element; it would change where every address in the page leads".to_owned(),
            ),
            "link" => {
                let rel = get("rel").unwrap_or_default().to_ascii_lowercase();
                let rels: Vec<&str> = rel.split_ascii_whitespace().collect();
                let has = |r: &str| rels.contains(&r);
                let as_ = get("as").unwrap_or_default().trim().to_ascii_lowercase();
                let href = get("href").unwrap_or_default();
                if has("dns-prefetch") || has("preconnect") {
                    if away(href) {
                        note(
                            at,
                            format!(
                                "<link rel=\"{rel}\"> reaches out to another site, {href}: the header cannot stop it, and it tells that site a reader came"
                            ),
                        );
                    }
                } else if rels.iter().any(|r| r.contains("icon"))
                    || ((has("preload") || has("prefetch")) && as_ == "image")
                {
                    pictures.push((at, href.to_owned()));
                    if let Some(set) = get("imagesrcset") {
                        pictures.extend(srcset(set).into_iter().map(|a| (at, a)));
                    }
                } else {
                    let what = if has("stylesheet") {
                        Some("a stylesheet")
                    } else if has("modulepreload") {
                        Some("a script")
                    } else if has("manifest") {
                        Some("a manifest")
                    } else if has("preload") || has("prefetch") || has("prerender") {
                        match as_.as_str() {
                            "font" => Some("a font"),
                            "style" => Some("a stylesheet"),
                            "script" => Some("a script"),
                            "audio" | "video" | "track" => Some("a video or sound"),
                            _ => Some("a file"),
                        }
                    } else {
                        None
                    };
                    if let Some(what) = what
                        && away(href)
                    {
                        note(at, format!("loads {what} from another site: {href}"));
                    }
                }
            }
            "img" | "image" | "feimage" => {
                // Outside svg, a browser reads `<image>` as `<img>`.
                for key in ["src", "href", "xlink:href", "lowsrc", "dynsrc"] {
                    if let Some(address) = get(key) {
                        pictures.push((at, address.to_owned()));
                    }
                }
                if let Some(set) = get("srcset") {
                    pictures.extend(srcset(set).into_iter().map(|a| (at, a)));
                }
            }
            "input" => {
                let image = get("type").is_some_and(|t| t.trim().eq_ignore_ascii_case("image"));
                if image && let Some(address) = get("src") {
                    pictures.push((at, address.to_owned()));
                }
            }
            "video" | "audio" | "source" | "track" => {
                if let Some(address) = get("src").filter(|a| away(a)) {
                    note(
                        at,
                        format!("loads a video or sound from another site: {address}"),
                    );
                }
                if let Some(address) = get("poster") {
                    pictures.push((at, address.to_owned()));
                }
                // A `<picture>`'s sources.
                if let Some(set) = get("srcset") {
                    pictures.extend(srcset(set).into_iter().map(|a| (at, a)));
                }
            }
            "use" => {
                for key in ["href", "xlink:href"] {
                    if let Some(address) = get(key).filter(|a| away(a)) {
                        note(
                            at,
                            format!("uses a drawing from another site: {address}"),
                        );
                    }
                }
            }
            "a" | "area" => {
                if let Some(ping) = get("ping")
                    && let Some(address) = ping.split_ascii_whitespace().find(|a| away(a))
                {
                    note(
                        at,
                        format!(
                            "<{name}> pings another site when it is followed, {address}: the header cannot stop it"
                        ),
                    );
                }
            }
            "meta" => {
                let refresh = get("http-equiv")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("refresh"));
                if refresh
                    && !rules.redirect
                    && let Some(to) = get("content").and_then(refresh_target)
                    && away(&to)
                    && !clean(&to).to_ascii_lowercase().starts_with("javascript:")
                {
                    note(
                        at,
                        format!(
                            "a refresh sends the reader to another site, {to}: the header cannot stop it"
                        ),
                    );
                }
            }
            "iframe" | "frame" => {
                if let Some(src) = get("src").filter(|s| away(s)) {
                    note(at, format!("loads a frame from another site: {src}"));
                }
                if get("srcdoc").is_some() {
                    note(
                        at,
                        format!("<{name}> writes its page inline (srcdoc); a page brings no other page's code"),
                    );
                }
            }
            "object" | "embed" | "applet" => {
                for key in ["data", "src", "code", "archive", "codebase"] {
                    if let Some(address) = get(key).filter(|s| away(s)) {
                        note(at, format!("loads an object from another site: {address}"));
                    }
                }
            }
            _ => {}
        }
    }
    // Pictures from the site itself, and `data:` ones, pass.
    for (at, address) in pictures {
        if lead(&address, page_path, rules.site_url) == Lead::Away && !is_data(&address) {
            found.push(Finding {
                line: line_of(html, at),
                message: format!(
                    "shows a picture from another site, {address}; a page loads pictures only from the journal's own site"
                ),
                picture: Some(address),
            });
        }
    }
    for (start, end) in hidden {
        let lines_before = line_of(html, start) - 1;
        found.extend(
            page(&html[start..end], page_path, rules)
                .into_iter()
                .map(|f| Finding {
                    line: f.line + lines_before,
                    ..f
                }),
        );
    }
    found.sort_by_key(|f| f.line);
    found
}

/// Every finding in a theme's stylesheet: an `@import`, or any `url()`, that leads to another
/// site (a `data:` address is the stylesheet's own). Comments are not read.
pub fn stylesheet(css: &str, css_path: &str, rules: &Rules) -> Vec<Finding> {
    let css = &without_comments(css);
    let mut found = Vec::new();
    let away =
        |address: &str| lead(address, css_path, rules.site_url) == Lead::Away && !is_data(address);
    let mut note = |at: usize, message: String| {
        found.push(Finding {
            line: line_of(css, at),
            message,
            picture: None,
        });
    };
    let lower = css.to_ascii_lowercase();
    // `@import "x"`; `@import url(x)` is found below, as every `url()` is.
    for (at, _) in lower.match_indices("@import") {
        let rest = css[at + "@import".len()..].trim_start();
        if rest.starts_with(['"', '\''])
            && let Some(address) = first_address(rest).filter(|a| away(a))
        {
            note(
                at,
                format!("imports a stylesheet from another site: {address}"),
            );
        }
    }
    // The `@font-face` blocks, for the message.
    let fonts: Vec<(usize, usize)> = lower
        .match_indices("@font-face")
        .filter_map(|(at, _)| {
            let start = at + lower[at..].find('{')?;
            let end = lower[start..].find('}').map_or(css.len(), |e| start + e);
            Some((start, end))
        })
        .collect();
    // A theme's file the site does not hold, by `url()` or `@import "…"`.
    let here = |address: &str| match lead(address, css_path, rules.site_url) {
        Lead::Here(path) => rules.unpublished.contains(&path),
        Lead::Away => false,
    };
    for (at, _) in lower.match_indices("url(") {
        if let Some(address) = first_address(&css[at..]).filter(|a| here(a)) {
            note(at, unpublished_message(&address));
        }
    }
    for (at, _) in lower.match_indices("@import") {
        let rest = css[at + "@import".len()..].trim_start();
        if rest.starts_with(['"', '\''])
            && let Some(address) = first_address(rest).filter(|a| here(a))
        {
            note(at, unpublished_message(&address));
        }
    }
    for (at, _) in lower.match_indices("url(") {
        let Some(address) = first_address(&css[at..]).filter(|a| away(a)) else {
            continue;
        };
        let imported = lower[..at].trim_end().ends_with("@import");
        let what = if imported {
            "imports a stylesheet from another site"
        } else if fonts.iter().any(|&(a, b)| a < at && at < b) {
            "loads a font from another site"
        } else {
            "loads a picture or file from another site"
        };
        note(at, format!("{what}: {address}"));
    }
    found.sort_by_key(|f| f.line);
    found
}

/// The message for an address that points at a theme's file the site does not hold.
fn unpublished_message(address: &str) -> String {
    format!(
        "points at {address}, a file of the theme that this site does not hold: it goes with a choice the journal did not make (assets: in theme.yaml)"
    )
}

/// The stylesheet with its comments made spaces, line breaks kept, so lines still count.
fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let close = after.find("*/").map_or(after.len(), |c| c + 2);
        let comment = &rest[open..open + 2 + close];
        out.extend(comment.chars().map(|c| if c == '\n' { '\n' } else { ' ' }));
        rest = &rest[open + 2 + close..];
    }
    out.push_str(rest);
    out
}

/// A `data:` address: a picture written into the page itself.
fn is_data(address: &str) -> bool {
    clean(address).to_ascii_lowercase().starts_with("data:")
}

/// The addresses in a `srcset`: each candidate's address, before its width or density.
fn srcset(set: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = set;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if rest.is_empty() {
            return found;
        }
        let end = rest
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let address = &rest[..end];
        if let Some(trimmed) = address.strip_suffix(',') {
            // No descriptors: the comma ends the candidate.
            found.push(trimmed.trim_end_matches(',').to_owned());
            rest = &rest[end..];
            continue;
        }
        found.push(address.to_owned());
        rest = &rest[end..];
        // Skip the descriptors, up to the next comma outside brackets.
        let mut depth = 0usize;
        let mut cut = rest.len();
        for (i, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    cut = i + 1;
                    break;
                }
                _ => {}
            }
        }
        rest = &rest[cut..];
    }
}

/// Where a refresh's `content` sends the reader: `0; url=/x`, `5;URL='/x'`, `0, /x`.
fn refresh_target(content: &str) -> Option<String> {
    let rest = content.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let rest = rest.strip_prefix([';', ','])?;
    let mut rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case("url") {
        let after = rest[3..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        if let Some(value) = after.strip_prefix('=') {
            rest = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
        }
    }
    let target = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => {
            let inner = &rest[1..];
            inner.find(q).map_or(inner, |e| &inner[..e])
        }
        _ => rest,
    };
    let target = target.trim();
    (!target.is_empty()).then(|| target.to_owned())
}

/// The address at the start of `text` (after spaces): in `url(…)`, with or without quotes, or
/// in quotes.
fn first_address(text: &str) -> Option<String> {
    let text = text.trim_start();
    let inner = if text.len() >= 4 && text[..4].eq_ignore_ascii_case("url(") {
        let rest = &text[4..];
        let close = rest.find(')')?;
        rest[..close].trim()
    } else {
        let quote = text.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let rest = &text[1..];
        let close = rest.find(quote)?;
        return Some(rest[..close].to_owned());
    };
    let inner = inner
        .strip_prefix(['"', '\''])
        .and_then(|s| s.strip_suffix(['"', '\'']))
        .unwrap_or(inner);
    Some(inner.to_owned())
}

/// `onclick`, `onload`, `ONERROR`: an attribute that runs code.
fn is_event(name: &str) -> bool {
    name.len() > 2 && name.starts_with("on") && name[2..].bytes().all(|b| b.is_ascii_alphabetic())
}

/// An address as a browser reads it: without spaces and control characters around it, and with
/// no tab or line break inside it (a browser drops those), `\` read as `/`.
fn clean(address: &str) -> String {
    address
        .trim_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .map(|c| if c == '\\' { '/' } else { c })
        .collect()
}

/// Attributes that hold an address.
const ADDRESSES: [&str; 17] = [
    "href",
    "src",
    "action",
    "formaction",
    "xlink:href",
    "data",
    "poster",
    "cite",
    "background",
    "ping",
    "manifest",
    "codebase",
    "icon",
    "longdesc",
    "lowsrc",
    "dynsrc",
    "srcset",
];

/// Whether this attribute holds a `javascript:` address: an address attribute, a refresh's
/// `url=`, or what an SVG animation sets an attribute to.
fn runs_code(element: &str, attr: &str, value: &str) -> bool {
    let is_js = |v: &str| clean(v).to_ascii_lowercase().starts_with("javascript:");
    if ADDRESSES.contains(&attr) {
        return is_js(value);
    }
    let animates = matches!(
        element,
        "set" | "animate" | "animatemotion" | "animatetransform"
    );
    if animates && matches!(attr, "to" | "from" | "values" | "by") {
        return value.split(';').any(is_js);
    }
    if element == "meta" && attr == "content" {
        // `0; url=javascript:…` in a refresh.
        return refresh_target(value).is_some_and(|to| is_js(&to));
    }
    false
}

/// Where `address`, written in the file at `from` (its path in the site), leads.
fn lead(address: &str, from: &str, site_url: &str) -> Lead {
    let address = clean(address);
    let own = site_url.trim_end_matches('/');
    let lower = address.to_ascii_lowercase();
    let rest = if lower.starts_with("//") {
        // An address without a scheme: inside the site only if it names the site's own host.
        let host = own.split_once("://").map_or("", |(_, h)| h);
        match address[2..].split_once('/') {
            Some((h, path)) if !host.is_empty() && h.eq_ignore_ascii_case(host) => {
                format!("/{path}")
            }
            None if !host.is_empty() && address[2..].eq_ignore_ascii_case(host) => "/".to_owned(),
            _ => return Lead::Away,
        }
    } else if has_scheme(&address) {
        if !own.is_empty() && lower.starts_with(&own.to_ascii_lowercase()) {
            let after = &address[own.len()..];
            if after.is_empty() {
                "/".to_owned()
            } else if after.starts_with(['/', '?', '#']) {
                after.to_owned()
            } else {
                return Lead::Away;
            }
        } else {
            return Lead::Away;
        }
    } else {
        address
    };
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    if path.starts_with('/') {
        return Lead::Here(normal(path));
    }
    // Relative to the file's own folder.
    let folder = match from.rsplit_once('/') {
        Some((dir, _)) => format!("/{dir}/"),
        None => "/".to_owned(),
    };
    Lead::Here(normal(&format!("{folder}{path}")))
}

/// `scheme:` at the start of an address.
fn has_scheme(address: &str) -> bool {
    let Some(colon) = address.find(':') else {
        return false;
    };
    let scheme = &address[..colon];
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// A path with `.` and `..` worked out.
fn normal(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    let mut out = format!("/{}", parts.join("/"));
    if path.ends_with('/') && out.len() > 1 {
        out.push('/');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://journal.example";

    fn messages(html: &str) -> Vec<String> {
        let scripts = ["/assets/menu.js".to_owned()];
        page(
            html,
            "tales/a/index.html",
            &Rules {
                scripts: &scripts,
                site_url: SITE,
                redirect: false,
                unpublished: &[],
            },
        )
        .into_iter()
        .map(|f| f.message)
        .collect()
    }

    #[test]
    fn where_an_address_leads() {
        let at = |a: &str| lead(a, "tales/a/index.html", SITE);
        assert_eq!(at("/assets/x.js"), Lead::Here("/assets/x.js".into()));
        assert_eq!(at("/assets/x.js?v=2#y"), Lead::Here("/assets/x.js".into()));
        assert_eq!(at("x.js"), Lead::Here("/tales/a/x.js".into()));
        assert_eq!(at("../../assets/x.js"), Lead::Here("/assets/x.js".into()));
        assert_eq!(
            at("https://journal.example/assets/x.js"),
            Lead::Here("/assets/x.js".into())
        );
        assert_eq!(at("HTTPS://Journal.Example/"), Lead::Here("/".into()));
        assert_eq!(at("//journal.example/a"), Lead::Here("/a".into()));
        for away in [
            "https://cdn.example/x.js",
            "//cdn.example/x.js",
            "/\\cdn.example/x.js",
            " \t//cdn.example/x.js",
            "https://journal.example.evil.example/x.js",
            "https://journal.example@evil.example/x.js",
            "data:text/javascript,alert(1)",
            "http:x",
        ] {
            assert_eq!(at(away), Lead::Away, "{away}");
        }
        assert_eq!(lead("//journal.example/a", "index.html", ""), Lead::Away);
    }

    #[test]
    fn a_clean_page_has_no_findings() {
        let html = "<!doctype html><html><head><link rel=\"stylesheet\" href=\"/assets/style.css\"><link rel=\"preload\" as=\"font\" href=\"/assets/f.woff2\"><link rel=\"canonical\" href=\"https://elsewhere.example/a\"><script src=\"/assets/menu.js\" defer></script></head><body><a href=\"https://elsewhere.example\">x</a><img src=\"/images/a.png\" srcset=\"/images/a-2x.png 2x, data:image/png;base64,iVBOR= 3x\"><img src=\"data:image/gif;base64,R0lGOD==\"><link rel=\"icon\" href=\"/assets/favicon.svg\"><meta http-equiv=\"refresh\" content=\"30; url=/tales/\"><a href=\"/a\" ping=\"/count\">a</a><svg><use href=\"#mark\"/><path fill=\"red\"/></svg><p>onclick=\"x\" style=\"y\" &lt;script&gt;</p></body></html>";
        assert_eq!(messages(html), Vec::<String>::new());
    }

    #[test]
    fn a_preloaded_picture_and_its_srcset_are_pictures() {
        assert_eq!(
            messages(
                "<link rel=\"preload\" as=\"image\" href=\"/a.png\" imagesrcset=\"https://cdn.example/a.png 2x\">"
            ),
            [
                "shows a picture from another site, https://cdn.example/a.png; a page loads pictures only from the journal's own site"
            ]
        );
        assert_eq!(
            messages("<link rel=\"apple-touch-icon\" href=\"//cdn.example/i.png\">").len(),
            1
        );
    }

    #[test]
    fn the_addresses_of_a_srcset_and_of_a_refresh() {
        // An address is everything up to a space, commas included, as a browser reads it.
        assert_eq!(
            srcset(" /a.png 1x,https://x.example/b,c.png 2x , data:image/png;base64,AA== 3x"),
            [
                "/a.png",
                "https://x.example/b,c.png",
                "data:image/png;base64,AA=="
            ]
        );
        assert_eq!(srcset("a.png, b.png 2x"), ["a.png", "b.png"]);
        for (content, to) in [
            ("0; url=https://x.example/", Some("https://x.example/")),
            ("5;URL='/a'", Some("/a")),
            ("0 , https://x.example", Some("https://x.example")),
            ("0;url = \"//x.example\"", Some("//x.example")),
            ("30", None),
        ] {
            assert_eq!(refresh_target(content).as_deref(), to, "{content}");
        }
    }

    #[test]
    fn findings_name_their_line() {
        let scripts = Vec::new();
        let found = page(
            "<html>\n<head>\n</head>\n<body style=\"x\">",
            "index.html",
            &Rules {
                scripts: &scripts,
                site_url: "",
                redirect: false,
                unpublished: &[],
            },
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 4);
    }

    #[test]
    fn an_svg_script_s_file_and_what_a_noscript_holds_are_read() {
        assert_eq!(
            messages("<svg><script href=\"https://cdn.example/x.js\"/></svg>"),
            ["loads a script from another site: https://cdn.example/x.js"]
        );
        assert_eq!(
            messages("<svg><script xlink:href=\"/assets/other.js\"></script></svg>"),
            [
                "loads /assets/other.js, which is not one of the theme's scripts; every script a page runs is listed in theme.yaml"
            ]
        );
        let found = page(
            "<p>\n<noscript>\n<style>p{}</style><p style=\"x\"></noscript>",
            "index.html",
            &Rules {
                scripts: &[],
                site_url: SITE,
                redirect: false,
                unpublished: &[],
            },
        );
        let lines: Vec<usize> = found.iter().map(|f| f.line).collect();
        assert_eq!(lines, [3, 3], "{found:?}");
    }

    #[test]
    fn javascript_addresses_however_they_are_written() {
        for html in [
            "<a href=\"javascript:alert(1)\">",
            "<a href=\" JavaScript:alert(1)\">",
            "<a href=\"java\tscript:alert(1)\">",
            "<a href=\"&#106;avascript&colon;alert(1)\">",
            "<a href=\"&#x6A;avascript:alert(1)\">",
            "<form action=\"javascript:x\">",
            "<svg><a xlink:href=\"javascript:x\">",
            "<svg><set attributeName=\"href\" to=\"javascript:x\"/>",
            "<meta http-equiv=\"refresh\" content=\"0; url=javascript:x\">",
        ] {
            let found = messages(html);
            assert_eq!(found.len(), 1, "{html}: {found:?}");
            assert!(found[0].contains("javascript: address"), "{html}");
        }
        // Words, not an address.
        assert!(
            messages("<meta name=\"description\" content=\"javascript: the good parts\">")
                .is_empty()
        );
    }

    #[test]
    fn a_theme_s_stylesheet_loads_no_font_or_stylesheet_from_another_site() {
        let check = |css: &str| {
            stylesheet(
                css,
                "assets/style.css",
                &Rules {
                    scripts: &[],
                    site_url: SITE,
                    redirect: false,
                    unpublished: &[],
                },
            )
            .into_iter()
            .map(|f| f.message)
            .collect::<Vec<_>>()
        };
        assert!(check("@font-face { src: url(\"figtree.woff2\") format(\"woff2\"); }\n.a { background: url(/images/a.png), url(data:image/png;base64,iVBOR=) }\n/* url(https://pictures.example/old.png) */").is_empty());
        assert_eq!(
            check(".a {\n  background: url( 'https://pictures.example/a.png' );\n}"),
            ["loads a picture or file from another site: https://pictures.example/a.png"]
        );
        assert_eq!(
            check(
                "@import url(\"https://fonts.example/css\");\n@import 'https://fonts.example/b';\n@import \"own.css\";"
            ),
            [
                "imports a stylesheet from another site: https://fonts.example/css",
                "imports a stylesheet from another site: https://fonts.example/b",
            ]
        );
        assert_eq!(
            check(
                "@font-face {\n  font-family: X;\n  src: local(X), url(https://fonts.example/x.woff2);\n}"
            ),
            ["loads a font from another site: https://fonts.example/x.woff2"]
        );
    }
}
