//! The built-in assets, compiled into the crate and written to `/assets/` with every site.

/// Each asset: its path in the site, and its bytes.
pub const ASSETS: [(&str, &[u8]); 7] = [
    ("assets/style.css", include_bytes!("../assets/style.css")),
    ("assets/theme.js", include_bytes!("../assets/theme.js")),
    ("assets/menu.js", include_bytes!("../assets/menu.js")),
    (
        "assets/figtree-variable.woff2",
        include_bytes!("../assets/figtree-variable.woff2"),
    ),
    ("assets/OFL.txt", include_bytes!("../assets/OFL.txt")),
    (
        "assets/favicon.svg",
        include_bytes!("../assets/favicon.svg"),
    ),
    (
        "assets/apple-touch-icon.png",
        include_bytes!("../assets/apple-touch-icon.png"),
    ),
];
