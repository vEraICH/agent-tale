//! Ids made from text, for headings, series and topics.

/// The id for this text (a heading, a series name, a tag): lowercase; letters, digits and marks of any language
/// kept (so Thai keeps its vowels and tone marks), and `-` and `_`; each space a `-`; everything
/// else dropped; then hyphens trimmed from both ends. Nothing left gives `section`.
///
/// ```
/// use agent_tale_core::heading_id;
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
