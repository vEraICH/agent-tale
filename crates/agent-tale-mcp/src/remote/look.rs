//! The look of the sign-in pages: the one place a colour, a font or a measure lives. The pages
//! (`pages.rs`) hold the words and the classes; this holds the stylesheet and the files it needs.
//! A look changes how a page appears, never what it says: what a consent page tells a person is a
//! safety matter, and stays the engine's.
//!
//! The files are served by the door itself, from one folder whose name is a hash of all of them,
//! so a browser may keep them for a year: change any file and every address changes. The
//! stylesheet asks for its font by name, beside itself.

use crate::seal;

/// Where the files are served from.
pub const PREFIX: &str = "/look/";
const STYLESHEET: &str = "sign-in.css";

/// The door's own look, the default theme's `modern` style. The font and its licence are that
/// theme's own files, so the repo keeps one copy.
const CSS: &[u8] = include_bytes!("look/sign-in.css");
const FONT: &[u8] = include_bytes!(
    "../../../agent-tale-render/themes/default/assets/style-modern/instrument-sans.woff2"
);
const FONT_LICENCE: &[u8] =
    include_bytes!("../../../agent-tale-render/themes/default/assets/style-modern/OFL.txt");

/// One file of a look.
#[derive(Debug, Clone, Copy)]
pub struct File {
    pub name: &'static str,
    pub content_type: &'static str,
    pub body: &'static [u8],
}

pub struct Look {
    /// `/look/<hash of the files>/`.
    folder: String,
    files: [File; 3],
}

impl Look {
    pub fn built_in() -> Self {
        Self::of(CSS, FONT, FONT_LICENCE)
    }

    fn of(css: &'static [u8], font: &'static [u8], licence: &'static [u8]) -> Self {
        let files = [
            File {
                name: STYLESHEET,
                content_type: "text/css; charset=utf-8",
                body: css,
            },
            File {
                name: "instrument-sans.woff2",
                content_type: "font/woff2",
                body: font,
            },
            File {
                name: "OFL.txt",
                content_type: "text/plain; charset=utf-8",
                body: licence,
            },
        ];
        // The files' own hashes, side by side, so no byte can move from one file to the next.
        let hashes: Vec<u8> = files.iter().flat_map(|f| seal::hash(f.body)).collect();
        let folder = format!("{PREFIX}{}/", seal::text(&seal::hash(hashes)[..12]));
        Self { folder, files }
    }

    /// The address a page links to.
    pub fn stylesheet(&self) -> String {
        format!("{}{STYLESHEET}", self.folder)
    }

    /// The file at this address, if it is one.
    pub fn file(&self, path: &str) -> Option<File> {
        let name = path.strip_prefix(&self.folder)?;
        self.files.iter().find(|f| f.name == name).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_s_address_changes_when_its_content_does() {
        let built = Look::built_in();
        for other in [
            Look::of(b"a{}", FONT, FONT_LICENCE),
            Look::of(CSS, b"another font", FONT_LICENCE),
            Look::of(CSS, FONT, b"another licence"),
        ] {
            assert_ne!(built.stylesheet(), other.stylesheet());
            let old = built.stylesheet().replace(STYLESHEET, "");
            for file in other.files {
                assert!(built.file(&format!("{old}{}", file.name)).is_some());
                assert!(other.file(&format!("{old}{}", file.name)).is_none());
            }
        }
        assert_eq!(built.stylesheet(), Look::built_in().stylesheet());
        // A byte moved from one file to the next is another look.
        assert_ne!(
            Look::of(b"ab", b"c", b"").stylesheet(),
            Look::of(b"a", b"bc", b"").stylesheet()
        );
    }

    #[test]
    fn only_its_own_files_are_served() {
        let look = Look::built_in();
        let css = look.stylesheet();
        let folder = css.strip_suffix(STYLESHEET).unwrap_or_default();
        assert!(folder.starts_with(PREFIX) && folder.len() == PREFIX.len() + 17);
        assert!(look.file(&css).is_some());
        for wrong in [
            "",
            PREFIX,
            folder,
            "/look/sign-in.css",
            &format!("{folder}../sign-in.css"),
            &format!("{folder}sign-in.css/"),
            &format!("{folder}pages.rs"),
            "/look/AAAAAAAAAAAAAAAA/sign-in.css",
        ] {
            assert!(look.file(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn the_stylesheet_asks_only_for_the_file_beside_it() {
        let css = String::from_utf8_lossy(CSS);
        assert_eq!(css.matches("url(").count(), 1);
        assert!(css.contains("url(\"instrument-sans.woff2\")"));
        assert!(!css.contains("//") && !css.contains("data:") && !css.contains("@import"));
    }

    /// The colours `name: #rrggbb;` of one `:root` block.
    fn colours(block: &str) -> impl Fn(&str) -> [f64; 3] + '_ {
        move |name| {
            let hex = block
                .split_once(&format!("--{name}: #"))
                .and_then(|(_, rest)| rest.get(..6))
                .unwrap_or_else(|| panic!("no --{name}"));
            [0, 2, 4].map(|at| {
                let byte = u8::from_str_radix(&hex[at..at + 2], 16).unwrap_or_default();
                let c = f64::from(byte) / 255.0;
                if c <= 0.040_45 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })
        }
    }

    /// Every pair of colours the stylesheet sets text in passes 4.5:1, light and dark (WCAG AA).
    #[test]
    fn every_text_colour_can_be_read() {
        let css = String::from_utf8_lossy(CSS);
        let (light, dark) = css
            .split_once("prefers-color-scheme: dark")
            .unwrap_or_else(|| panic!("no dark"));
        for (scheme, block) in [("light", light), ("dark", dark)] {
            let colour = colours(block);
            for (text, on) in [
                ("text", "ground"),
                ("text", "soft"),
                ("quiet", "ground"),
                ("quiet", "soft"),
                // A step's number, in its panel.
                ("accent", "soft"),
                ("on-accent", "accent"),
                ("on-alert", "alert"),
            ] {
                let luminance = |name: &str| {
                    let [r, g, b] = colour(name);
                    0.2126 * r + 0.7152 * g + 0.0722 * b
                };
                let (a, b) = (luminance(text), luminance(on));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{scheme}: {text} on {on} is {ratio:.2}:1");
            }
        }
    }
}
