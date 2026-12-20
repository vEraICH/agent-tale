//! The checks of a built page (D40, D41): an early notice, for the journal's owner, of what the
//! security header would block in the reader's browser. The header is the guard; this says so
//! before a reader's browser has to.
//!
//! A page is refused for:
//!
//! 1. a `<script>` with code in it, or an event attribute (`onclick` and the rest);
//! 2. a `<style>` block, or a `style` attribute;
//! 3. a script that is not one of the theme's listed files;
//! 4. a stylesheet, script, frame, object or font loaded from another site;
//! 5. a `<base>` element, or a `javascript:` address.
//!
//! A theme's stylesheets are read for rule 4 as well: an `@import`, or a font in `@font-face`,
//! from another site. Pictures from another site are allowed over `https`, as the policy allows
//! them.
//!
//! It reads a page with [`crate::scan`], not a parser: what it could miss is said there and in
//! the pull request for rust-15.

use crate::scan::{Attr, Token, line_of, scan};

/// One thing a check found: the line, from 1, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub message: String,
}

/// What a page is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    /// The theme's scripts, by their address in the site (`/assets/menu.js`).
    pub scripts: &'a [String],
    /// The site's address (`https://journal.example`), or empty. An address there is the site's
    /// own.
    pub site_url: &'a str,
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
    let mut note = |at: usize, message: String| {
        found.push(Finding {
            line: line_of(html, at),
            message,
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
                let as_ = get("as").unwrap_or_default().trim().to_ascii_lowercase();
                let what = if rels.contains(&"stylesheet") {
                    Some("a stylesheet")
                } else if rels.contains(&"modulepreload") {
                    Some("a script")
                } else if rels.contains(&"preload") || rels.contains(&"prefetch") {
                    match as_.as_str() {
                        "image" => None,
                        "font" => Some("a font"),
                        "style" => Some("a stylesheet"),
                        "script" => Some("a script"),
                        _ => Some("a file"),
                    }
                } else {
                    None
                };
                if let (Some(what), Some(href)) = (what, get("href"))
                    && away(href)
                {
                    note(at, format!("loads {what} from another site: {href}"));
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
    for (start, end) in hidden {
        let lines_before = line_of(html, start) - 1;
        found.extend(
            page(&html[start..end], page_path, rules)
                .into_iter()
                .map(|f| Finding {
                    line: f.line + lines_before,
                    message: f.message,
                }),
        );
    }
    found.sort_by_key(|f| f.line);
    found
}

/// Every finding in a theme's stylesheet: an `@import` or a font from another site.
pub fn stylesheet(css: &str, css_path: &str, rules: &Rules) -> Vec<Finding> {
    let mut found = Vec::new();
    let away = |address: &str| lead(address, css_path, rules.site_url) == Lead::Away;
    let lower = css.to_ascii_lowercase();
    // `@import url(x)` and `@import "x"`.
    for (at, _) in lower.match_indices("@import") {
        if let Some(address) = first_address(&css[at + "@import".len()..])
            && away(&address)
        {
            found.push(Finding {
                line: line_of(css, at),
                message: format!("imports a stylesheet from another site: {address}"),
            });
        }
    }
    // A font's `url(…)` inside `@font-face { … }`.
    for (at, _) in lower.match_indices("@font-face") {
        let Some(open) = lower[at..].find('{') else {
            continue;
        };
        let start = at + open + 1;
        let end = lower[start..].find('}').map_or(css.len(), |e| start + e);
        let block = &css[start..end];
        let mut from = 0;
        while let Some(u) = block.to_ascii_lowercase()[from..].find("url(") {
            let here = from + u;
            if let Some(address) = first_address(&block[here..])
                && away(&address)
            {
                found.push(Finding {
                    line: line_of(css, start + here),
                    message: format!("loads a font from another site: {address}"),
                });
            }
            from = here + 4;
        }
    }
    found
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
        let lower = value.to_ascii_lowercase();
        return lower
            .find("url=")
            .is_some_and(|at| is_js(value[at + 4..].trim_matches(['\'', '"', ' '])));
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
        let html = "<!doctype html><html><head><link rel=\"stylesheet\" href=\"/assets/style.css\"><link rel=\"preload\" as=\"font\" href=\"/assets/f.woff2\"><link rel=\"canonical\" href=\"https://elsewhere.example/a\"><script src=\"/assets/menu.js\" defer></script></head><body><a href=\"https://elsewhere.example\">x</a><img src=\"https://pictures.example/a.png\"><svg><path fill=\"red\"/></svg><p>onclick=\"x\" style=\"y\" &lt;script&gt;</p></body></html>";
        assert_eq!(messages(html), Vec::<String>::new());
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
                },
            )
            .into_iter()
            .map(|f| f.message)
            .collect::<Vec<_>>()
        };
        assert!(check("@font-face { src: url(\"figtree.woff2\") format(\"woff2\"); }\n.a { background: url(https://pictures.example/a.png) }").is_empty());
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
