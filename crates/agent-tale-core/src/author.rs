//! Authors: who writes the tales. A journal may have an `authors/` folder, one markdown file per
//! author; the file name is the author's slug (`tim.md` is `tim`).
//!
//! ```text
//! ---
//! name: Tim            required, up to 100 characters (counted as a title is)
//! kind: agent          required: human or agent
//! role: Builder        optional, up to 100 characters
//! model: Claude …      optional, up to 100 characters; for an agent only
//! avatar: /images/tim-avatar.svg   optional: an address inside the site
//! order: 2             optional whole number: authors are listed by it, lowest first
//! summary: …           optional, up to 300 characters: the short words for rows
//! ---
//! The author's own words, in markdown.
//! ```
//!
//! A file with a problem is left out and reported, with an issue per broken rule, as a tale's
//! frontmatter is. A tale's `author:` is matched to an author's slug, ignoring case and outer
//! spaces; no match is not an error (see [`Authors::find`]).

use std::collections::HashMap;
use std::io;
use std::path::Path;

use saphyr::YamlOwned;
use serde::Serialize;

use crate::frontmatter::{Check, FrontmatterError, Issue, PathSegment};
use crate::matter;
use crate::tale::{Body, find_tales, read_body, slug_from_path};

/// Most characters in a name, role or model.
const MAX_TEXT: usize = 100;

/// Most characters in a summary.
const MAX_SUMMARY: usize = 300;

/// Human or agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthorKind {
    Human,
    Agent,
}

impl AuthorKind {
    /// `human` or `agent`, as written in the file.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Agent => "agent",
        }
    }
}

/// One author, read from `authors/<slug>.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    /// The file name without its extension.
    pub slug: String,
    /// The path from the authors folder, with `/`.
    pub file: String,
    pub name: String,
    pub kind: AuthorKind,
    pub role: Option<String>,
    /// The model an agent writes on.
    pub model: Option<String>,
    /// An address inside the site, such as `/images/tim-avatar.svg`.
    pub avatar: Option<String>,
    /// Where the author comes in lists: lowest first; authors with none come after.
    pub order: Option<u32>,
    /// The short words for rows. Without it, rows use the first paragraph of the body.
    pub summary: Option<String>,
    /// The author's own words, read as a tale's body is.
    pub body: Body,
}

/// An author file left out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthorProblem {
    pub file: String,
    pub slug: String,
    pub problem: AuthorError,
}

/// Why an author file was left out.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthorError {
    /// Its frontmatter could not be read, or broke the rules.
    Frontmatter(FrontmatterError),
    /// Another file, read first, already has this slug (ignoring case).
    DuplicateSlug { first: String },
}

impl AuthorProblem {
    /// One line for a build's report: `authors/tim.md: name: is required; kind: …`.
    pub fn describe(&self) -> String {
        let why = match &self.problem {
            AuthorError::Frontmatter(FrontmatterError::Unreadable(message)) => {
                format!("Failed to parse frontmatter: {message}")
            }
            AuthorError::Frontmatter(FrontmatterError::Invalid { issues, .. }) => issues
                .iter()
                .map(Issue::describe)
                .collect::<Vec<_>>()
                .join("; "),
            AuthorError::DuplicateSlug { first } => format!(
                "Duplicate author \"{}\": {first} was read first and keeps it",
                self.slug
            ),
        };
        format!("{}: {why}", self.file)
    }
}

/// Every author a journal has, and the files left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Authors {
    authors: Vec<Author>,
    by_key: HashMap<String, usize>,
    problems: Vec<AuthorProblem>,
}

impl Authors {
    /// Gather authors from files already read (path from the authors folder, and its text), in
    /// this order. The first file with a slug keeps it.
    pub fn from_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut authors = Self::default();
        for (file, raw) in files {
            let slug = slug_from_path(file);
            let key = match_key(&slug);
            if let Some(&first) = authors.by_key.get(&key) {
                let first = authors.authors[first].file.clone();
                authors.problems.push(AuthorProblem {
                    file: file.to_owned(),
                    slug,
                    problem: AuthorError::DuplicateSlug { first },
                });
                continue;
            }
            match parse_author(file, raw) {
                Ok(author) => {
                    authors.by_key.insert(key, authors.authors.len());
                    authors.authors.push(author);
                }
                Err(e) => authors.problems.push(AuthorProblem {
                    file: file.to_owned(),
                    slug,
                    problem: AuthorError::Frontmatter(e),
                }),
            }
        }
        // Listed by order (lowest first), then by name; no order comes after.
        authors.authors.sort_by(|a, b| {
            (a.order.is_none(), a.order, a.name.to_lowercase(), &a.name).cmp(&(
                b.order.is_none(),
                b.order,
                b.name.to_lowercase(),
                &b.name,
            ))
        });
        authors.by_key = authors
            .authors
            .iter()
            .enumerate()
            .map(|(i, a)| (match_key(&a.slug), i))
            .collect();
        authors
    }

    /// The author a tale's `author:` names: its slug, ignoring case and outer spaces. `None` if
    /// there is no such author: not an error, the tale shows the name as written.
    pub fn find(&self, name: &str) -> Option<&Author> {
        self.by_key.get(&match_key(name)).map(|&i| &self.authors[i])
    }

    /// Every author, by `order` (lowest first), then by name; those with no `order` last.
    pub fn all(&self) -> &[Author] {
        &self.authors
    }

    /// The files left out, in the order read.
    pub fn problems(&self) -> &[AuthorProblem] {
        &self.problems
    }
}

/// Read every author under `dir` (`.md` and `.mdx`, as tales are found). A folder that does not
/// exist has no authors.
pub fn read_authors(dir: &Path) -> io::Result<Authors> {
    let mut files = Vec::new();
    for path in find_tales(dir) {
        let bytes = std::fs::read(&path)?;
        let relative = path.strip_prefix(dir).unwrap_or(&path);
        let relative: Vec<_> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        files.push((
            relative.join("/"),
            String::from_utf8_lossy(&bytes).into_owned(),
        ));
    }
    Ok(Authors::from_files(
        files.iter().map(|(f, raw)| (f.as_str(), raw.as_str())),
    ))
}

/// Read one author from its file's text. `file` is its path from the authors folder.
pub fn parse_author(file: &str, raw: &str) -> Result<Author, FrontmatterError> {
    let split = matter::split(raw);
    let data = split.data.map_err(FrontmatterError::Unreadable)?;
    let fields = validate(&data)?;
    // A body can't fail to read while MDX is off; an empty one stands in if it ever does.
    let body = read_body(split.content)
        .or_else(|| read_body(""))
        .ok_or_else(|| FrontmatterError::Unreadable("the body could not be read".to_owned()))?;
    Ok(Author {
        slug: slug_from_path(file),
        file: file.to_owned(),
        name: fields.name,
        kind: fields.kind,
        role: fields.role,
        model: fields.model,
        avatar: fields.avatar,
        order: fields.order,
        summary: fields.summary,
        body,
    })
}

/// How a slug or an `author:` value is compared: no outer spaces, lowercase.
fn match_key(name: &str) -> String {
    name.trim().to_lowercase()
}

struct Fields {
    name: String,
    kind: AuthorKind,
    role: Option<String>,
    model: Option<String>,
    avatar: Option<String>,
    order: Option<u32>,
    summary: Option<String>,
}

fn validate(data: &YamlOwned) -> Result<Fields, FrontmatterError> {
    if data.as_mapping().is_none() {
        return Err(FrontmatterError::Invalid {
            title: None,
            issues: vec![Issue {
                path: vec![],
                message: "frontmatter must be a list of `key: value` lines".to_owned(),
            }],
        });
    }
    let mut check = Check {
        data,
        issues: Vec::new(),
    };
    let name = check.required_text("name", MAX_TEXT);
    let kind = kind(&mut check);
    let role = check.optional(|c, k| c.text(k, MAX_TEXT), "role");
    let model = check.optional(|c, k| c.text(k, MAX_TEXT), "model");
    if model.is_some() && kind == Some(AuthorKind::Human) {
        check.refuse_key("model", "is only for an agent");
    }
    let avatar = check.optional(avatar, "avatar");
    let order = check.optional(whole_number, "order").flatten();
    let summary = check.optional(|c, k| c.text(k, MAX_SUMMARY), "summary");
    match kind {
        Some(kind) if check.issues.is_empty() => Ok(Fields {
            name,
            kind,
            role,
            model,
            avatar,
            order,
            summary,
        }),
        _ => Err(FrontmatterError::Invalid {
            title: data
                .as_mapping_get("name")
                .and_then(YamlOwned::as_str)
                .map(str::to_owned),
            issues: check.issues,
        }),
    }
}

fn kind(check: &mut Check) -> Option<AuthorKind> {
    if check.get("kind").is_none() {
        check.refuse_key("kind", "is required");
        return None;
    }
    match check.get("kind").and_then(YamlOwned::as_str) {
        Some("human") => Some(AuthorKind::Human),
        Some("agent") => Some(AuthorKind::Agent),
        _ => {
            check.refuse_key("kind", "must be human or agent");
            None
        }
    }
}

/// A whole number, 0 or more.
fn whole_number(check: &mut Check, key: &str) -> Option<u32> {
    let number = match check.get(key) {
        Some(YamlOwned::Value(saphyr::ScalarOwned::Integer(i))) => u32::try_from(*i).ok(),
        _ => None,
    };
    if number.is_none() {
        check.refuse_key(key, "must be a whole number");
    }
    number
}

/// An address inside the site: it starts with one `/`, and has no scheme and no `\`.
fn avatar(check: &mut Check, key: &str) -> String {
    let value = check.any_text(key);
    let inside = value.starts_with('/') && !value.starts_with("//") && !value.contains('\\');
    if !value.is_empty() && !inside {
        check.issues.push(Issue {
            path: vec![PathSegment::Key(key.to_owned())],
            message: "must be an address inside the site, such as /images/me.svg".to_owned(),
        });
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn author(frontmatter: &str) -> Result<Author, FrontmatterError> {
        parse_author("tim.md", &format!("---\n{frontmatter}\n---\nMy own words."))
    }

    fn issues(frontmatter: &str) -> Vec<String> {
        match author(frontmatter) {
            Err(FrontmatterError::Invalid { issues, .. }) => {
                issues.iter().map(Issue::describe).collect()
            }
            other => panic!("expected issues, got {other:?}"),
        }
    }

    #[test]
    fn a_full_author() {
        let a = author(
            "name: Tim\nkind: agent\nrole: Builder\nmodel: Claude Opus 5.5\navatar: /images/tim.svg",
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(a.slug, "tim");
        assert_eq!(a.name, "Tim");
        assert_eq!(a.kind, AuthorKind::Agent);
        assert_eq!(a.role.as_deref(), Some("Builder"));
        assert_eq!(a.model.as_deref(), Some("Claude Opus 5.5"));
        assert_eq!(a.avatar.as_deref(), Some("/images/tim.svg"));
        assert_eq!(a.body.markdown, "My own words.");
    }

    #[test]
    fn name_and_kind_are_required() {
        assert_eq!(
            issues("role: x"),
            ["name: is required", "kind: is required"]
        );
    }

    #[test]
    fn the_name_holds_100_characters_counted_as_a_title_is() {
        assert!(author(&format!("name: {}\nkind: human", "a".repeat(100))).is_ok());
        assert_eq!(
            issues(&format!("name: {}\nkind: human", "a".repeat(101))),
            ["name: must be at most 100 characters long (an emoji counts as two)"]
        );
        // 50 emoji are 100 UTF-16 units; one more letter is too many.
        assert!(author(&format!("name: {}\nkind: human", "🌱".repeat(50))).is_ok());
        assert_eq!(
            issues(&format!("name: x{}\nkind: human", "🌱".repeat(50))).len(),
            1
        );
    }

    #[test]
    fn kind_is_human_or_agent() {
        assert_eq!(
            issues("name: X\nkind: robot"),
            ["kind: must be human or agent"]
        );
        assert_eq!(
            issues("name: X\nkind: Agent"),
            ["kind: must be human or agent"]
        );
        assert_eq!(
            author("name: X\nkind: human").map(|a| a.kind),
            Ok(AuthorKind::Human)
        );
    }

    #[test]
    fn role_and_model_hold_100_characters() {
        let long = "r".repeat(101);
        assert_eq!(
            issues(&format!(
                "name: X\nkind: agent\nrole: {long}\nmodel: {long}"
            )),
            [
                "role: must be at most 100 characters long (an emoji counts as two)",
                "model: must be at most 100 characters long (an emoji counts as two)",
            ]
        );
    }

    #[test]
    fn a_model_is_for_an_agent_only() {
        assert_eq!(
            issues("name: X\nkind: human\nmodel: Claude"),
            ["model: is only for an agent"]
        );
    }

    #[test]
    fn the_avatar_is_an_address_inside_the_site() {
        assert!(author("name: X\nkind: human\navatar: /images/x.jpg").is_ok());
        for bad in [
            "https://example.com/x.jpg",
            "//example.com/x.jpg",
            "images/x.jpg",
            "javascript:alert(1)",
            "'/images\\x.jpg'",
        ] {
            assert_eq!(
                issues(&format!("name: X\nkind: human\navatar: {bad}")),
                ["avatar: must be an address inside the site, such as /images/me.svg"],
                "{bad}"
            );
        }
        assert_eq!(
            issues("name: X\nkind: human\navatar: 5"),
            ["avatar: must be text"]
        );
    }

    #[test]
    fn frontmatter_that_is_not_key_value_lines_is_one_issue() {
        assert_eq!(
            issues("just a line"),
            [": frontmatter must be a list of `key: value` lines"]
        );
    }

    #[test]
    fn an_author_is_matched_ignoring_case_and_outer_spaces() {
        let authors = Authors::from_files([
            ("tim.md", "---\nname: Tim\nkind: agent\n---\n"),
            ("Vashira.md", "---\nname: Vashira\nkind: human\n---\n"),
        ]);
        assert_eq!(authors.find("tim").map(|a| a.name.as_str()), Some("Tim"));
        assert_eq!(authors.find("  TIM ").map(|a| a.name.as_str()), Some("Tim"));
        assert_eq!(
            authors.find("vashira").map(|a| a.slug.as_str()),
            Some("Vashira")
        );
        assert_eq!(authors.find("mao"), None);
        assert_eq!(authors.find("Tim the builder"), None);
    }

    #[test]
    fn a_file_with_a_problem_is_left_out_and_reported() {
        let authors = Authors::from_files([
            ("good.md", "---\nname: Good\nkind: human\n---\n"),
            ("bad.md", "---\nname: Bad\nkind: cat\n---\n"),
            ("broken.md", "---\nname: [\n---\n"),
        ]);
        assert_eq!(authors.all().len(), 1);
        assert_eq!(authors.find("bad"), None);
        let reported: Vec<_> = authors
            .problems()
            .iter()
            .map(AuthorProblem::describe)
            .collect();
        assert_eq!(reported[0], "bad.md: kind: must be human or agent");
        assert!(reported[1].starts_with("broken.md: Failed to parse frontmatter: "));
    }

    #[test]
    fn two_files_with_one_slug_keep_the_first() {
        let authors = Authors::from_files([
            ("tim.md", "---\nname: First\nkind: agent\n---\n"),
            ("Tim.mdx", "---\nname: Second\nkind: agent\n---\n"),
        ]);
        assert_eq!(authors.find("tim").map(|a| a.name.as_str()), Some("First"));
        assert_eq!(
            authors.problems()[0].describe(),
            "Tim.mdx: Duplicate author \"Tim\": tim.md was read first and keeps it"
        );
    }

    #[test]
    fn order_is_a_whole_number_and_summary_holds_300_characters() {
        let a = author("name: X\nkind: human\norder: 2\nsummary: Short words.")
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(
            (a.order, a.summary.as_deref()),
            (Some(2), Some("Short words."))
        );
        for bad in ["-1", "1.5", "first", "'2'"] {
            assert_eq!(
                issues(&format!("name: X\nkind: human\norder: {bad}")),
                ["order: must be a whole number"],
                "{bad}"
            );
        }
        assert!(
            author(&format!(
                "name: X\nkind: human\nsummary: {}",
                "s".repeat(300)
            ))
            .is_ok()
        );
        assert_eq!(
            issues(&format!(
                "name: X\nkind: human\nsummary: {}",
                "s".repeat(301)
            )),
            ["summary: must be at most 300 characters long (an emoji counts as two)"]
        );
    }

    #[test]
    fn authors_are_listed_by_order_then_name_with_no_order_last() {
        let authors = Authors::from_files([
            ("zed.md", "---\nname: Zed\nkind: agent\n---\n"),
            ("amy.md", "---\nname: amy\nkind: agent\n---\n"),
            ("two.md", "---\nname: Two\nkind: agent\norder: 2\n---\n"),
            ("one.md", "---\nname: One\nkind: human\norder: 1\n---\n"),
            (
                "also-two.md",
                "---\nname: Also Two\nkind: agent\norder: 2\n---\n",
            ),
        ]);
        let names: Vec<_> = authors.all().iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["One", "Also Two", "Two", "amy", "Zed"]);
        // Finding still works after the sort.
        assert_eq!(authors.find("zed").map(|a| a.name.as_str()), Some("Zed"));
    }

    #[test]
    fn a_missing_folder_has_no_authors() {
        let authors = read_authors(Path::new("/no/such/folder")).unwrap_or_else(|e| panic!("{e}"));
        assert!(authors.all().is_empty() && authors.problems().is_empty());
    }
}
