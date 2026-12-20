//! A redirect's page (D30): what the build writes at an old address so that a link to it keeps
//! working on a static host, which cannot answer "moved" and can only serve a file.
//!
//! The page is the engine's, not the theme's: the same for every journal, with no styling and no
//! script. It sends the browser on at once (`<meta http-equiv="refresh">`), names the new address
//! as the canonical one so search engines move their record, asks them not to index it, and
//! shows a plain link for a browser that does not follow the refresh. Its security header is the
//! one every page carries ([`crate::header`]), in the same place: just after `<meta charset>`. A
//! meta refresh is a navigation, which the policy does not block. The address is checked by the
//! settings and escaped here all the same, in the attributes and in the text.
//!
//! A redirect's page is not a page of the site: it is in no list, not in the sitemap, the feed,
//! `llms.txt` or `graph.json`, and the build counts it apart.

use crate::header::header_tag;
use crate::site::Site;
use crate::theme::escape_html;

/// Where a reader is sent: `to` as it is when it is a full address, and inside the site made
/// absolute when the site's address is set (`https://journal.example/tales/welcome/`).
pub fn redirect_href(to: &str, site: &Site) -> String {
    if to.starts_with('/') && !site.url.is_empty() {
        format!("{}{to}", site.url)
    } else {
        to.to_owned()
    }
}

/// The page written at an old address, sending the reader to `to`.
pub fn redirect_page(to: &str, site: &Site) -> String {
    let href = escape_html(&redirect_href(to, site));
    let lang = escape_html(&site.language);
    format!(
        "<!DOCTYPE html>
<html lang=\"{lang}\">
<head>
<meta charset=\"utf-8\">
{header}
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<meta name=\"robots\" content=\"noindex\">
<meta http-equiv=\"refresh\" content=\"0; url={href}\">
<link rel=\"canonical\" href=\"{href}\">
<title>This page has moved</title>
</head>
<body>
<p>This page has moved to <a href=\"{href}\">{href}</a>.</p>
</body>
</html>
",
        // The engine's own text, written as it is: it holds nothing to escape.
        header = header_tag(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(url: &str) -> Site {
        Site {
            title: "T".into(),
            url: url.into(),
            description: String::new(),
            language: "th".into(),
            menu: Vec::new(),
            footer_groups: Vec::new(),
            licence: String::new(),
            build: None,
            share_image: None,
            share_image_alt: None,
            spotlight: None,
            greeting: None,
            about: None,
            elsewhere: Vec::new(),
            calendar: agent_tale_core::Calendar::Gregorian,
        }
    }

    #[test]
    fn the_address_is_absolute_when_the_site_s_is_set() {
        let with = site("https://journal.example");
        assert_eq!(
            redirect_href("/tales/a/", &with),
            "https://journal.example/tales/a/"
        );
        assert_eq!(redirect_href("/tales/a/", &site("")), "/tales/a/");
        assert_eq!(
            redirect_href("https://elsewhere.example/x", &with),
            "https://elsewhere.example/x"
        );
    }

    /// The settings refuse every one of these. Written anyway, the page they make sends the
    /// reader nowhere harmful: every quote and angle bracket is an entity, so nothing leaves the
    /// attribute or the text, and no tag or script appears.
    #[test]
    fn an_address_built_to_break_out_stays_text() {
        let s = site("https://journal.example");
        for hostile in [
            "/tales/x/\"><script>alert(1)</script>",
            "/tales/x/'><script>alert(1)</script>",
            "/x\" http-equiv=\"refresh\" content=\"0; url=javascript:alert(1)",
            "https://e.example/</a><script>alert(1)</script>",
            "/x&quot;><b>",
        ] {
            let page = redirect_page(hostile, &s);
            let tags: Vec<&str> = page
                .match_indices('<')
                .map(|(at, _)| {
                    let rest = &page[at..];
                    &rest[..rest.find([' ', '>']).unwrap_or(rest.len())]
                })
                .collect();
            assert_eq!(
                tags,
                [
                    "<!DOCTYPE",
                    "<html",
                    "<head",
                    "<meta",
                    "<meta",
                    "<meta",
                    "<meta",
                    "<meta",
                    "<link",
                    "<title",
                    "</title",
                    "</head",
                    "<body",
                    "<p",
                    "<a",
                    "</a",
                    "</p",
                    "</body",
                    "</html"
                ],
                "{hostile}"
            );
            assert!(!page.contains("<script"), "{page}");
            assert_eq!(page.matches("http-equiv=\"refresh\"").count(), 1, "{page}");
            // Every `"` in the page is one the page itself wrote.
            assert_eq!(page.matches('"').count(), 26, "{hostile}: {page}");
        }
    }

    #[test]
    fn javascript_in_the_address_is_only_a_path_inside_the_site() {
        // `/javascript:alert(1)` passes the settings' shape (it is a path); the page makes it
        // an address inside the site, never a scheme.
        let page = redirect_page("/javascript:alert(1)", &site("https://journal.example"));
        assert!(page.contains("content=\"0; url=https://journal.example/javascript:alert(1)\""));
        let page = redirect_page("/javascript:alert(1)", &site(""));
        assert!(page.contains("content=\"0; url=/javascript:alert(1)\""));
    }
}
