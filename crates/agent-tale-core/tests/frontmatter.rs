//! What frontmatter we accept, and what we refuse. Port of `packages/core/tests/frontmatter.test.ts`.
//!
//! The Node tests passed JavaScript objects to the schema; these write the same values as YAML.
//! Zod's wording is not compared, only which fields fail.

use agent_tale_core::{Frontmatter, FrontmatterError, PathSegment, parse_tale};

const BASE: &str = "title: A tale\ndate: 2026-01-01\n";

fn read(yaml: &str) -> Result<Frontmatter, FrontmatterError> {
    parse_tale("t.md", &format!("---\n{yaml}\n---\nBody\n")).frontmatter
}

fn accepts(extra: &str) -> bool {
    read(&format!("{BASE}{extra}")).is_ok()
}

/// The failing paths, joined as Zod's `path.join('.')`.
fn failing_paths(yaml: &str) -> Vec<String> {
    match read(yaml) {
        Ok(_) => vec![],
        Err(FrontmatterError::Unreadable(e)) => panic!("unreadable: {e}"),
        Err(FrontmatterError::Invalid { issues, .. }) => issues
            .iter()
            .map(|i| {
                let parts: Vec<String> = i
                    .path
                    .iter()
                    .map(|p| match p {
                        PathSegment::Key(k) => k.clone(),
                        PathSegment::Index(n) => n.to_string(),
                    })
                    .collect();
                parts.join(".")
            })
            .collect(),
    }
}

fn iso(yaml: &str) -> String {
    read(yaml)
        .map(|f| f.date.to_string())
        .unwrap_or_else(|e| panic!("{yaml}: {e:?}"))
}

// ─── Defaults and coercion ───

#[test]
fn fills_the_defaults_and_nothing_else() {
    let fm = read(BASE).unwrap_or_else(|e| panic!("{e:?}"));
    let json = serde_json::to_value(&fm).unwrap_or_default();
    let keys: Vec<&String> = json
        .as_object()
        .map(|o| o.keys().collect())
        .unwrap_or_default();
    assert_eq!(keys, ["date", "draft", "tags", "title", "type"]);
    assert_eq!(json["date"], "2026-01-01T00:00:00.000Z");
    assert_eq!(
        (
            json["draft"].clone(),
            json["tags"].clone(),
            json["type"].clone()
        ),
        (false.into(), serde_json::json!([]), "post".into())
    );
}

#[test]
fn drops_unknown_keys() {
    // The Node test used `series`; since rust-03d that is a known field, so another key stands in.
    let fm = read(&format!("{BASE}mood: x\n")).unwrap_or_else(|e| panic!("{e:?}"));
    let json = serde_json::to_value(&fm).unwrap_or_default();
    assert!(json.get("mood").is_none());
}

#[test]
fn coerces_dates_from_strings_numbers_and_yaml_dates() {
    let day = "2026-01-01T00:00:00.000Z";
    assert_eq!(iso("title: A\ndate: '2026-01-01'"), day);
    assert_eq!(iso("title: A\ndate: 1767225600000"), day);
    assert_eq!(iso("title: A\ndate: 2026-01-01"), day);
}

#[test]
fn reads_an_empty_date_as_the_epoch() {
    for empty in ["date:", "date: null", "date: ~"] {
        assert_eq!(
            iso(&format!("title: A\n{empty}")),
            "1970-01-01T00:00:00.000Z",
            "{empty}"
        );
    }
}

#[test]
fn quoted_and_unquoted_dates_agree_under_utc() {
    assert_eq!(
        iso("title: A\ndate: '2026-04-09T10:00:00'"),
        iso("title: A\ndate: 2026-04-09T10:00:00")
    );
    assert_eq!(
        iso("title: A\ndate: '2026-01-24T10:30:00+07:00'"),
        "2026-01-24T03:30:00.000Z"
    );
}

// ─── Required fields ───

#[test]
fn refuses_no_title() {
    assert_eq!(failing_paths("date: 2026-01-01"), ["title"]);
}

#[test]
fn refuses_no_date() {
    assert_eq!(failing_paths("title: A tale"), ["date"]);
}

#[test]
fn refuses_an_unreadable_date() {
    assert_eq!(failing_paths("title: A tale\ndate: someday"), ["date"]);
}

#[test]
fn refuses_frontmatter_that_is_not_a_mapping() {
    // null, undefined (a document with nothing in it), 'text', 5, []
    for yaml in ["~", "...", "text", "5", "[]"] {
        assert_eq!(failing_paths(yaml), [""], "{yaml}");
    }
}

#[test]
fn reports_every_problem_in_schema_order() {
    assert_eq!(
        failing_paths("confidence: 2\ntags: [1, ok, 2]\ndate: x"),
        ["title", "date", "tags.0", "tags.2", "confidence"]
    );
}

// ─── Field rules ───

#[test]
fn refuses_bad_values() {
    let cases = [
        ("title", "5"),
        ("title", ""),
        ("description", ""),
        ("updated", "someday"),
        ("draft", "'true'"),
        ("draft", ""),
        ("tags", "one"),
        ("tags", "[1]"),
        ("tags", ""),
        ("author", "5"),
        ("type", "essay"),
        ("confidence", "-0.01"),
        ("confidence", "1.01"),
        ("confidence", "'0.5'"),
        ("confidence", ".nan"),
        ("confidence", ".inf"),
        ("sources", "one"),
        ("valid_until", "someday"),
        ("consolidated_from", "[null]"),
        ("applies_to", "{}"),
    ];
    for (field, value) in cases {
        let yaml = if field == "title" {
            format!("title: {value}\ndate: 2026-01-01")
        } else {
            format!("{BASE}{field}: {value}")
        };
        assert!(read(&yaml).is_err(), "should refuse {field}: {value}");
    }
}

#[test]
fn accepts_good_values() {
    let cases = [
        ("title", "''"),
        ("draft", "true"),
        ("tags", "[a, b]"),
        ("type", "memory"),
        ("confidence", "0"),
        ("confidence", "1"),
        ("valid_until", "2027-01-01"),
        ("sources", "[]"),
    ];
    for (field, value) in cases {
        let yaml = if field == "title" {
            format!("title: {value}\ndate: 2026-01-01")
        } else {
            format!("{BASE}{field}: {value}")
        };
        assert!(read(&yaml).is_ok(), "should accept {field}: {value}");
    }
}

#[test]
fn a_whole_number_confidence_stays_a_number() {
    let fm = read(&format!("{BASE}confidence: 1")).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(fm.confidence, Some(1.0));
}

// ─── Text lengths: UTF-16 units, as `string.length`. An emoji is two. ───

#[test]
fn text_lengths_count_utf16_units() {
    for (field, max) in [("title", 200), ("description", 500)] {
        let with = |value: String| {
            let yaml = if field == "title" {
                format!("title: '{value}'\ndate: 2026-01-01")
            } else {
                format!("{BASE}{field}: '{value}'")
            };
            read(&yaml).is_ok()
        };
        assert!(with("a".repeat(max)), "{field} holds {max}");
        assert!(!with("a".repeat(max + 1)), "{field} refuses {}", max + 1);
        assert!(
            with("🌱".repeat(max / 2)),
            "{field} holds {} emoji",
            max / 2
        );
        assert!(
            !with(format!("{}a", "🌱".repeat(max / 2))),
            "{field} refuses {} emoji and a letter",
            max / 2
        );
    }
}

// ─── canonical: a URL by the WHATWG rules, kept exactly as written ───

#[test]
fn canonical_accepts_urls_as_written() {
    for canonical in [
        "https://example.com/posts/a",
        "http:example.com",
        "mailto:a@b.c",
        " https://a.b ",
    ] {
        let fm = read(&format!("{BASE}canonical: \"{canonical}\""))
            .unwrap_or_else(|e| panic!("{canonical:?}: {e:?}"));
        assert_eq!(fm.canonical.as_deref(), Some(canonical));
    }
}

#[test]
fn canonical_refuses_what_is_not_a_url() {
    for canonical in [
        "''",
        "example.com",
        "/posts/a",
        "'https://'",
        "\"\\u00a0https://a.b\"",
        "5",
        "",
    ] {
        assert!(
            !accepts(&format!("canonical: {canonical}")),
            "should refuse {canonical}"
        );
    }
}

// ─── rust-03d: fields that are not in the Node schema ───

fn messages(yaml: &str) -> Vec<String> {
    match read(yaml) {
        Ok(_) => vec![],
        Err(FrontmatterError::Unreadable(e)) => panic!("unreadable: {e}"),
        Err(FrontmatterError::Invalid { issues, .. }) => {
            issues.iter().map(|i| i.describe()).collect()
        }
    }
}

#[test]
fn model_is_optional_text_of_up_to_100_characters() {
    assert_eq!(
        read(&format!("{BASE}model: Claude Opus 5.5"))
            .ok()
            .and_then(|f| f.model),
        Some("Claude Opus 5.5".to_owned())
    );
    assert_eq!(read(BASE).ok().and_then(|f| f.model), None);
    assert!(accepts(&format!("model: {}", "m".repeat(100))));
    assert_eq!(
        messages(&format!("{BASE}model: {}", "m".repeat(101))),
        ["model: must be at most 100 characters long (an emoji counts as two)"]
    );
    assert_eq!(
        messages(&format!("{BASE}model: 5")),
        ["model: must be text"]
    );
}

#[test]
fn series_is_optional_text_of_up_to_100_characters() {
    let fm = read(&format!("{BASE}series: Building a Journal\nseriesOrder: 2"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        (fm.series.as_deref(), fm.series_order),
        (Some("Building a Journal"), Some(2))
    );
    assert!(accepts("series: Notes"));
    assert_eq!(
        messages(&format!("{BASE}series: {}", "s".repeat(101))),
        ["series: must be at most 100 characters long (an emoji counts as two)"]
    );
}

#[test]
fn series_order_is_a_whole_number_from_1() {
    for bad in ["0", "-1", "1.5", "'2'", "two", "4294967296"] {
        assert_eq!(
            messages(&format!("{BASE}series: S\nseriesOrder: {bad}")),
            ["seriesOrder: must be a whole number, 1 or more"],
            "{bad}"
        );
    }
}

#[test]
fn series_order_needs_a_series() {
    assert_eq!(
        messages(&format!("{BASE}seriesOrder: 1")),
        ["seriesOrder: needs a series"]
    );
}
