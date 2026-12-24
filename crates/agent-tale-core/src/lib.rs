//! The Agent-Tale core: tales on disk, their frontmatter, wikilinks and reading time, and the
//! graph they make. A port of `packages/core` from the Node version. It matched Node's output
//! (rust-02; that record is kept at the tag `node-final`, in `reference/outputs/`), then fixed
//! six of its oddities on purpose (rust-02b): see the notes in `graph.rs` and `tale.rs`.
//! `tests/reference.rs` now checks it against its own expected files, `reference/expected/`,
//! byte for byte.
//!
//! ```no_run
//! let graph = agent_tale_core::build_graph(std::path::Path::new("content/posts"))?;
//! for node in graph.related("my-tale", 2) {
//!     println!("{}", node.title);
//! }
//! # Ok::<(), std::io::Error>(())
//! ```

#![forbid(unsafe_code)]

mod author;
mod date;
mod files;
mod frontmatter;
mod graph;
mod id;
pub mod journal;
mod js;
pub mod json;
pub mod layout;
mod matter;
mod reading_time;
mod secrets;
mod series;
mod series_file;
mod settings;
mod tale;
mod theme_file;
mod topics;
mod traverse;
mod wikilinks;

pub use author::{
    Author, AuthorError, AuthorKind, AuthorProblem, Authors, parse_author, read_authors,
};
pub use date::Date;
pub use files::{AuthorsRead, Found, find_files_inside, read_authors_inside, read_tales_inside};
pub use frontmatter::{
    Answers, Frontmatter, FrontmatterError, Issue, PathSegment, Revision, RevisionKind, TaleType,
};
pub use graph::{BuildError, ErrorKind, Graph, GraphEdge, GraphNode, LinkType, build_graph};
pub use id::{heading_id, slug_from_title};
pub use matter::frontmatter_without;
pub use reading_time::{ReadingTime, WORDS_PER_MINUTE, calculate_reading_time};
pub use secrets::{Secret, find_secrets};
pub use series::{Series, SeriesPart, SeriesSet, SeriesTie};
pub use series_file::{
    SeriesFile, SeriesFileProblem, SeriesFiles, parse_series_file, read_series_files,
};
pub use settings::{
    About, Calendar, ELSEWHERE_LIMIT, Folders, Greeting, Place, REDIRECTS_LIMIT, Redirect,
    SETTINGS_FILE, Settings, SettingsGroup, SettingsLink, SettingsRead, Spotlight, parse_settings,
    primary_language,
};
pub use tale::{
    Body, Tale, body_of, find_tales, is_tale_file, parse_options, parse_tale, read_body,
    read_tales, slug_from_path,
};
pub use theme_file::{
    CONTRACT, Chosen, OptionValue, Supports, THEME_FILE, ThemeDescription, ThemeFileRead,
    ThemeOption, parse_theme_file,
};
pub use topics::{Topic, TopicMerge, TopicSet};
pub use traverse::{GraphStats, RELATED_LIMIT};
pub use wikilinks::{Segment, WikilinkData, parse_wikilink, split_text};
