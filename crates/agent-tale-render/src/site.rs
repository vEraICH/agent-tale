//! A journal's settings. Filled by the caller for now; a settings file comes in stage 4.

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
    /// The journal's name, in the header and every page title: `VRA Lab`.
    pub title: String,
    /// The site's address, with no `/` at the end: `https://www.vra-lab.tech`.
    pub url: String,
    /// The pages' language, for `<html lang>`: `en`.
    pub language: String,
    /// The header's links.
    pub menu: Vec<Link>,
    /// The footer's link groups.
    pub footer_groups: Vec<LinkGroup>,
    /// The footer's licence line.
    pub licence: String,
    /// The build label in the lab readout. `None` leaves that line out.
    pub build: Option<String>,
    /// Where "See Sathana" goes. Used by the home page (not built yet).
    pub sathana: String,
}
