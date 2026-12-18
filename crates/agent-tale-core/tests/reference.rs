//! The Rust core against what the Node core produced (`reference/outputs/`, board task rust-01).
//!
//! For each corpus this builds `graph.json`, `traverse.json` and `tales/<slug>.json` in memory,
//! the way `packages/core/scripts/export-reference.ts` wrote them, and compares them with the
//! committed files byte for byte. Only the three differences in [`forgive_allowed_differences`]
//! are forgiven. It never writes to `reference/`: Node made those files, and only Node remakes
//! them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use agent_tale_core::{FrontmatterError, Graph, Tale, read_tales};
use serde_json::{Map, Value, json};

/// The same folders as `CORPORA` in the Node export.
const CORPORA: [(&str, &str); 3] = [
    ("vra-lab", "sites/vra-lab/content/posts"),
    ("examples-blog", "examples/blog/content/posts"),
    ("edge-cases", "reference/corpora/edge-cases"),
];

const OUTPUT_DIR: &str = "reference/outputs";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn matches_the_node_reference() {
    let root = repo_root();
    let mut actual = BTreeMap::new();
    for (name, dir) in CORPORA {
        actual.extend(export_corpus(name, &root.join(dir)));
    }
    let expected = read_committed(&root.join(OUTPUT_DIR));

    let expected_paths: BTreeSet<&String> = expected.keys().collect();
    let actual_paths: BTreeSet<&String> = actual.keys().collect();
    let missing: Vec<_> = expected_paths.difference(&actual_paths).collect();
    let extra: Vec<_> = actual_paths.difference(&expected_paths).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "files differ: not made {missing:?}, not in the reference {extra:?}"
    );

    let mut forgiven = Forgiven::default();
    let mut failures = Vec::new();
    for ((path, mut value), expected_text) in actual.into_iter().zip(expected.values()) {
        let expected_value: Value =
            serde_json::from_str(expected_text).unwrap_or_else(|e| panic!("{path}: {e}"));
        forgive_allowed_differences(&path, &expected_value, &mut value, &mut forgiven);
        let actual_text = stable_json(&value);
        if &actual_text != expected_text {
            failures.push(first_difference(&path, expected_text, &actual_text));
        }
    }

    println!(
        "compared {} files; {} differ",
        expected.len(),
        failures.len()
    );
    println!("{forgiven}");
    assert!(
        failures.is_empty(),
        "{} of {} files differ:\n\n{}",
        failures.len(),
        expected.len(),
        failures.join("\n\n")
    );
}

// ─── The three allowed differences ───

/// How often each allowed difference was used.
#[derive(Default)]
struct Forgiven {
    now_dates: usize,
    tale_issue_messages: usize,
    graph_error_messages: usize,
}

impl std::fmt::Display for Forgiven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "forgiven: {} dates (\"<now>\" vs null), {} issue messages in tales/*.json, {} frontmatter error messages in graph.json",
            self.now_dates, self.tale_issue_messages, self.graph_error_messages
        )
    }
}

/// The only differences forgiven (rust-02, "Three differences that are allowed"). Each copies the
/// reference's value into ours at one exact place, and only where ours has the allowed shape;
/// everything else is then compared byte for byte.
///
/// 1. No clock in the core: a tale whose frontmatter failed has `date: null`; the reference has
///    `"<now>"`.
/// 2. Frontmatter messages are ours: in `tales/*.json`, an issue's `message`. Its `path` is still
///    compared.
/// 3. The same in `graph.json`, for errors of type `frontmatter`. Their `file`, `slug` and `type`
///    are still compared. Broken-link messages are not forgiven.
///
/// (The third allowed difference in the brief, UTC as a rule, needs no forgiving: the reference
/// was made in UTC.)
fn forgive_allowed_differences(
    path: &str,
    expected: &Value,
    actual: &mut Value,
    used: &mut Forgiven,
) {
    if path.ends_with("/graph.json") {
        let expected_nodes = expected["nodes"].as_array().cloned().unwrap_or_default();
        if let Some(nodes) = actual.get_mut("nodes").and_then(Value::as_array_mut) {
            for (node, expected_node) in nodes.iter_mut().zip(&expected_nodes) {
                if node["date"].is_null() && expected_node["date"] == "<now>" {
                    node["date"] = json!("<now>");
                    used.now_dates += 1;
                }
            }
        }
        let expected_errors = expected["errors"].as_array().cloned().unwrap_or_default();
        if let Some(errors) = actual.get_mut("errors").and_then(Value::as_array_mut) {
            for (error, expected_error) in errors.iter_mut().zip(&expected_errors) {
                let same_place = ["file", "slug", "type"]
                    .iter()
                    .all(|k| error[k] == expected_error[k]);
                if same_place && error["type"] == "frontmatter" {
                    error["message"] = expected_error["message"].clone();
                    used.graph_error_messages += 1;
                }
            }
        }
    } else if path.contains("/tales/") {
        let expected_issues = expected["frontmatter"]["issues"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        // `get_mut`, not `[]`: indexing a `Value` mutably would add a missing key as null.
        let issues = actual
            .get_mut("frontmatter")
            .and_then(|f| f.get_mut("issues"))
            .and_then(Value::as_array_mut);
        if let Some(issues) = issues {
            for (issue, expected_issue) in issues.iter_mut().zip(&expected_issues) {
                if issue["path"] == expected_issue["path"] {
                    issue["message"] = expected_issue["message"].clone();
                    used.tale_issue_messages += 1;
                }
            }
        }
    }
}

// ─── One corpus, as export-reference.ts wrote it ───

/// Output files for one corpus: (path from the repo root, contents as JSON).
fn export_corpus(name: &str, dir: &Path) -> Vec<(String, Value)> {
    let tales = read_tales(dir).unwrap_or_else(|e| panic!("{name}: {e}"));
    let graph = Graph::from_tales(&tales, "posts");
    let base = format!("{OUTPUT_DIR}/{name}");

    let mut nodes: Vec<_> = graph.nodes().iter().collect();
    nodes.sort_by(|a, b| a.slug.cmp(&b.slug));
    let graph_json = json!({
        "nodes": nodes.iter().map(|n| to_json(*n)).collect::<Vec<_>>(),
        "edges": graph.edges().iter().map(to_json).collect::<Vec<_>>(),
        "errors": graph.errors().iter().map(to_json).collect::<Vec<_>>(),
    });

    let mut slugs = Map::new();
    for node in &nodes {
        let slug = node.slug.as_str();
        let list = |found: Vec<&agent_tale_core::GraphNode>| {
            found.iter().map(|n| n.slug.clone()).collect::<Vec<_>>()
        };
        slugs.insert(
            slug.to_owned(),
            json!({
                "backlinks": list(graph.backlinks(slug)),
                "outlinks": list(graph.outlinks(slug)),
                "related": { "depth1": list(graph.related(slug, 1)), "depth2": list(graph.related(slug, 2)) },
            }),
        );
    }
    let traverse_json = json!({
        "slugs": slugs,
        "orphans": graph.orphans().iter().map(|n| n.slug.clone()).collect::<Vec<_>>(),
        "stats": to_json(&graph.stats()),
    });

    let mut out = vec![
        (format!("{base}/graph.json"), graph_json),
        (format!("{base}/traverse.json"), traverse_json),
    ];
    let mut seen = BTreeSet::new();
    for tale in &tales {
        assert!(
            seen.insert(&tale.slug),
            "{name}: two tales share the slug {:?}",
            tale.slug
        );
        out.push((
            format!("{base}/tales/{}.json", tale.slug),
            tale_record(&graph, tale),
        ));
    }
    out
}

/// One tale, as `recordTale` in the Node export wrote it.
fn tale_record(graph: &Graph, tale: &Tale) -> Value {
    // The export took the hash from the node read from this file; a tale with no node has none.
    let content_hash = graph
        .nodes()
        .iter()
        .find(|n| n.file_path == tale.file)
        .map(|n| n.content_hash.clone());
    let frontmatter = match &tale.frontmatter {
        Ok(fm) => to_json(fm),
        Err(FrontmatterError::Invalid { issues, .. }) => {
            json!({ "valid": false, "issues": to_json(issues) })
        }
        Err(FrontmatterError::Unreadable(message)) => {
            json!({ "valid": false, "parseError": message })
        }
    };
    json!({
        "file": tale.file,
        "contentHash": content_hash,
        "frontmatter": frontmatter,
        "wikilinks": tale.body.as_ref().map_or_else(|| json!([]), |b| to_json(&b.wikilinks)),
        "readingTime": tale.body.as_ref().map(|b| to_json(&b.reading_time)),
    })
}

/// The core's types are plain data, so this cannot fail.
fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or_else(|e| panic!("not JSON: {e}"))
}

// ─── The committed files ───

fn read_committed(dir: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .flatten()
            .collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                let rel = path.strip_prefix(root).unwrap_or(&path);
                let rel: Vec<_> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect();
                let text =
                    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                out.insert(rel.join("/"), text);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &repo_root(), &mut out);
    out
}

fn first_difference(path: &str, expected: &str, actual: &str) -> String {
    let mut exp = expected.lines();
    let mut act = actual.lines();
    let mut line = 1;
    loop {
        match (exp.next(), act.next()) {
            (Some(e), Some(a)) if e == a => line += 1,
            (e, a) => {
                return format!(
                    "{path}, line {line}\n  reference: {}\n  rust:      {}",
                    e.unwrap_or("<end of file>"),
                    a.unwrap_or("<end of file>")
                );
            }
        }
    }
}

// ─── JSON as the Node export wrote it ───

/// `JSON.stringify(value, null, 2)` with object keys in byte order, and a final newline.
fn stable_json(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out.push('\n');
    out
}

fn write_value(value: &Value, depth: usize, out: &mut String) {
    let pad = |d: usize| "  ".repeat(d);
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&js_number(n)),
        Value::String(s) => write_string(s, out),
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                write_value(item, depth + 1, out);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            out.push_str("{\n");
            for (i, key) in keys.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                write_string(key, out);
                out.push_str(": ");
                write_value(&map[*key], depth + 1, out);
                out.push_str(if i + 1 < keys.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A number as JavaScript prints it: `1`, not `1.0`; `1e-7`, not `0.0000001`.
fn js_number(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    js_float(n.as_f64().unwrap_or(f64::NAN))
}

/// `Number.prototype.toString()` for a finite number, from Rust's shortest round-trip digits.
fn js_float(x: f64) -> String {
    if x == 0.0 {
        return "0".to_owned();
    }
    if x < 0.0 {
        return format!("-{}", js_float(-x));
    }
    let sci = format!("{x:e}");
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let n = exponent.parse::<i64>().unwrap_or(0) + 1;
    let zeros = |count: i64| "0".repeat(usize::try_from(count).unwrap_or(0));
    if k <= n && n <= 21 {
        format!("{digits}{}", zeros(n - k))
    } else if 0 < n && n <= 21 {
        let (int, frac) = digits.split_at(usize::try_from(n).unwrap_or(0));
        format!("{int}.{frac}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", zeros(-n))
    } else {
        let sign = if n - 1 < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{rest}e{sign}{}", (n - 1).abs())
    }
}

#[test]
fn json_is_written_as_the_node_export_wrote_it() {
    let value = json!({ "b": [1, 0.5, 1.0, 0.95, 1e-7, 1e21, 123.456], "a": {}, "c": [], "d": "q\"\u{1}\n🌱" });
    assert_eq!(
        stable_json(&value),
        "{\n  \"a\": {},\n  \"b\": [\n    1,\n    0.5,\n    1,\n    0.95,\n    1e-7,\n    1e+21,\n    123.456\n  ],\n  \"c\": [],\n  \"d\": \"q\\\"\\u0001\\n🌱\"\n}\n"
    );
}
