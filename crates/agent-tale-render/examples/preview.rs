//! A looking glass, not the `build` command: write every tale page, the `.md` copies and the
//! theme's `/assets/` into a folder, to look at in a browser.
//!
//! ```sh
//! cargo run -p agent-tale-render --example preview -- sites/vra-lab/content/posts target/preview sites/vra-lab/public \
//!     --theme themes/front-desk --authors sites/vra-lab/authors --series sites/vra-lab/series
//! python3 -m http.server -d target/preview 8000   # then open http://localhost:8000/tales/welcome/
//! ```
//!
//! The third folder is optional: its files are copied as they are (the tales' images live there).
//! `--theme` is required: Agent-Tale has no default theme yet. `--authors` is optional. Nothing is written outside the
//! output folder. The settings are VRA Lab's, in one function below: they leave with the theme.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use agent_tale_core::{Authors, Graph, SeriesFiles, read_authors, read_series_files, read_tales};
use agent_tale_render::{Journal, Link, LinkGroup, Site, Theme, build_pages};

const USAGE: &str = "usage: preview <content folder> <output folder> [public folder] --theme <theme folder> [--authors <authors folder>] [--series <series folder>]";

/// Take `--name <value>` out of the arguments. `Err` when the value is missing.
fn take_option(args: &mut Vec<String>, name: &str) -> Result<Option<PathBuf>, ()> {
    match args.iter().position(|a| a == name) {
        Some(at) if at + 1 < args.len() => {
            let value = args.remove(at + 1);
            args.remove(at);
            Ok(Some(PathBuf::from(value)))
        }
        Some(_) => Err(()),
        None => Ok(None),
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let (Ok(theme), Ok(authors), Ok(series)) = (
        take_option(&mut args, "--theme"),
        take_option(&mut args, "--authors"),
        take_option(&mut args, "--series"),
    ) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let (content, out, public) = match args.as_slice() {
        [content, out] => (content, out, None),
        [content, out, public] => (content, out, Some(public)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let theme = match Theme::require(theme.as_deref()) {
        Ok(theme) => theme,
        Err(e) => {
            eprintln!("preview: {e}");
            return ExitCode::FAILURE;
        }
    };
    match run(
        Path::new(content),
        Path::new(out),
        public.map(Path::new),
        (authors.as_deref(), series.as_deref()),
        &theme,
    ) {
        Ok(count) => {
            println!("wrote {count} files to {out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("preview: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(
    content: &Path,
    out: &Path,
    public: Option<&Path>,
    (authors, series): (Option<&Path>, Option<&Path>),
    theme: &Theme,
) -> Result<usize, String> {
    let tales = read_tales(content).map_err(|e| format!("{}: {e}", content.display()))?;
    let graph = Graph::from_tales(&tales, "posts");
    for error in graph.failed_tales() {
        eprintln!("left out: {} ({})", error.file, error.message);
    }
    let newest = graph
        .nodes()
        .iter()
        .max_by_key(|n| n.date.as_millisecond())
        .map(|n| n.slug.clone());
    let authors = match authors {
        Some(dir) => read_authors(dir).map_err(|e| format!("{}: {e}", dir.display()))?,
        None => Authors::default(),
    };
    for problem in authors.problems() {
        eprintln!("author left out: {}", problem.describe());
    }
    let series = match series {
        Some(dir) => read_series_files(dir).map_err(|e| format!("{}: {e}", dir.display()))?,
        None => SeriesFiles::default(),
    };
    for problem in series.problems() {
        eprintln!("series file left out: {}", problem.describe());
    }
    let settings = vra_lab_settings(newest.as_deref());
    // The journal's own files: where one sits at an address the engine would write, it wins.
    let mut own = Vec::new();
    if let Some(public) = public {
        list_folder(public, public, &mut own)?;
    }
    let journal = Journal {
        tales: &tales,
        graph: &graph,
        authors: &authors,
        series: &series,
        public: &own,
    };
    let built = build_pages(journal, &settings, theme).map_err(|e| e.to_string())?;
    for warning in &built.warnings {
        eprintln!("warning: {warning}");
    }
    let files = built.files;

    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let root = out
        .canonicalize()
        .map_err(|e| format!("{}: {e}", out.display()))?;
    let mut count = 0;
    for file in &files {
        write_inside(&root, &file.path, &file.bytes)?;
        count += 1;
    }
    if let Some(public) = public {
        count += copy_folder(public, public, &root)?;
    }
    Ok(count)
}

/// Write `bytes` at `relative` under `root`, refusing any path that would land outside it.
fn write_inside(root: &Path, relative: &str, bytes: &[u8]) -> Result<(), String> {
    let path = Path::new(relative);
    if !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!(
            "refused to write {relative:?}: not a plain path inside the output folder"
        ));
    }
    let target = root.join(path);
    let parent = target.parent().unwrap_or(root);
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let real_parent = parent
        .canonicalize()
        .map_err(|e| format!("{}: {e}", parent.display()))?;
    if !real_parent.starts_with(root) {
        return Err(format!(
            "refused to write {relative:?}: it leads outside the output folder"
        ));
    }
    fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))
}

/// Copy every file under `dir` (relative to `base`) into `root`.
fn copy_folder(base: &Path, dir: &Path, root: &Path) -> Result<usize, String> {
    let mut count = 0;
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            count += copy_folder(base, &path, root)?;
        } else if let Ok(relative) = path.strip_prefix(base) {
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let relative: Vec<_> = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            write_inside(root, &relative.join("/"), &bytes)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Every file under `dir`, by its path from `base` with `/`.
fn list_folder(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            list_folder(base, &path, out)?;
        } else if let Ok(relative) = path.strip_prefix(base) {
            let parts: Vec<_> = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// VRA Lab's description: the home page's lede.
const DESCRIPTION: &str =
    "One human and three agents, thinking out loud. Poke a tale to meet its friends.";

/// VRA Lab's settings: the journal's, not the engine's. Sathana's public address is not decided: `#sathana` until it is.
fn vra_lab_settings(newest: Option<&str>) -> Site {
    let repo = "https://github.com/vEraICH/agent-tale";
    let mut for_agents = vec![Link::new("llms.txt", "/llms.txt")];
    if let Some(slug) = newest {
        for_agents.push(Link::new(
            "Any tale as markdown",
            &format!("/tales/{slug}.md"),
        ));
    }
    for_agents.push(Link::new(
        "The MCP server",
        &format!("{repo}/blob/main/docs/mcp-server.md"),
    ));
    Site {
        title: "VRA Lab".into(),
        url: "https://www.vra-lab.tech".into(),
        description: DESCRIPTION.to_owned(),
        language: "en".into(),
        menu: vec![
            Link::new("Tales", "/tales/"),
            Link::new("Series", "/series/"),
            Link::new("The graph", "/graph/"),
            Link::new("Crew", "/authors/"),
        ],
        footer_groups: vec![
            LinkGroup {
                label: "Read".into(),
                links: vec![
                    Link::new("All tales", "/tales/"),
                    Link::new("Series", "/series/"),
                    Link::new("Topics", "/topics/"),
                    Link::new("The graph", "/graph/"),
                    Link::new("Crew", "/authors/"),
                ],
            },
            LinkGroup {
                label: "Follow".into(),
                links: vec![
                    Link::new("RSS feed", "/rss.xml"),
                    Link::new("GitHub", "https://github.com/vEraICH"),
                ],
            },
            LinkGroup {
                label: "For agents".into(),
                links: for_agents,
            },
        ],
        licence: "Tales © 2026 their authors, CC BY 4.0 · Code MIT".into(),
        build: std::env::var("BUILD_LABEL").ok(),
        extra: [("sathana".to_owned(), "#sathana".to_owned())].into(),
    }
}
