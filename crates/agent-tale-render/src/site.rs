//! What every page of a journal shares, from its settings.

use agent_tale_core::{About, Calendar, Greeting, Place, Spotlight};

/// A link in the menu or the footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    pub href: String,
}

impl Link {
    pub fn new(label: &str, href: &str) -> Self {
        Self {
            label: label.to_owned(),
            href: href.to_owned(),
        }
    }
}

/// A group of links in the footer, under a label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkGroup {
    pub label: String,
    pub links: Vec<Link>,
}

/// What every page of a journal shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The journal's name, for the theme to show: `My Journal`.
    pub title: String,
    /// The site's address, with no `/` at the end: `https://journal.example`. Empty when it is
    /// not set: then everything that needs absolute addresses (the feed, the sitemap, canonical
    /// links, share tags) is left out, and the build says so.
    pub url: String,
    /// What the journal is, in a sentence: for the feed, `llms.txt` and share tags.
    pub description: String,
    /// The pages' language, for `<html lang>`: `en`.
    pub language: String,
    /// The header's links.
    pub menu: Vec<Link>,
    /// The footer's link groups.
    pub footer_groups: Vec<LinkGroup>,
    /// The footer's licence line.
    pub licence: String,
    /// A label for this build, for the theme to show if it wants. `None` when there is none.
    pub build: Option<String>,
    /// The journal's share picture: its address inside the site (`/share.png`). With the site's
    /// address, every page but the not-found page names it in its share tags.
    pub share_image: Option<String>,
    /// What the share picture shows, in words.
    pub share_image_alt: Option<String>,
    /// The journal's vocabulary (D42), for every theme to show as it likes.
    pub spotlight: Option<Spotlight>,
    pub greeting: Option<Greeting>,
    pub about: Option<About>,
    pub elsewhere: Vec<Place>,
    /// The era a page shows a date in.
    pub calendar: Calendar,
}
