//! Heading ids.

use std::collections::HashSet;

/// The `id` for a heading with this text: lowercase; letters, digits and marks of any language
/// kept (so Thai keeps its vowels and tone marks), and `-` and `_`; each space a `-`; everything
/// else dropped; then hyphens trimmed from both ends. Nothing left gives `section`.
///
/// ```
/// use agent_tale_render::heading_id;
/// assert_eq!(heading_id("Why we built it!"), "why-we-built-it");
/// assert_eq!(heading_id("ภาษาไทย ที่นี่"), "ภาษาไทย-ที่นี่");
/// assert_eq!(heading_id("🌱 Growing 🌱"), "growing");
/// assert_eq!(heading_id("🌱"), "section");
/// ```
pub fn heading_id(text: &str) -> String {
    let id: String = text
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            if c.is_whitespace() {
                Some('-')
            } else if c == '-' || c == '_' || markdown::id_cont(c, false) {
                // Unicode's identifier characters: letters, digits, combining marks and `_`.
                Some(c)
            } else {
                None
            }
        })
        .collect();
    let id = id.trim_matches('-');
    if id.is_empty() {
        "section".to_owned()
    } else {
        id.to_owned()
    }
}

/// Ids given so far in one page: a repeat gets `-1`, then `-2`, and so on.
#[derive(Default)]
pub(crate) struct Ids {
    used: HashSet<String>,
}

impl Ids {
    pub(crate) fn unique(&mut self, text: &str) -> String {
        let base = heading_id(text);
        let mut id = base.clone();
        let mut n = 0;
        while self.used.contains(&id) {
            n += 1;
            id = format!("{base}-{n}");
        }
        self.used.insert(id.clone());
        id
    }
}
