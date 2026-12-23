//! Who may sign in to the remote door, and as which authors (rust-07c1, D54): the setting
//! `AGENT_TALE_DOOR_ACCOUNTS`, such as `ann-gh:12345=ann,assistant;bo-gh:678=bo`.
//!
//! Each entry is a GitHub login, that account's number, then its authors, the first being the
//! default. **The number is who the person is; the login is only a label.** A login can be
//! renamed, and someone else can then take the old name, so whatever decides anything compares
//! numbers.

use std::collections::HashSet;
use std::fmt;

/// The most accounts a door lists.
pub const MOST: usize = 32;

/// GitHub's longest login.
const LOGIN_BYTES: usize = 39;

/// One account that may sign in.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// GitHub's number for the account: who the person is.
    pub number: u64,
    /// Its login when the owner wrote it: a label only.
    pub login: String,
    /// The authors it may write as, the first being the default. Never empty.
    pub authors: Vec<String>,
}

/// An entry's login and number, as far as they could be read, for `--remote-check` to ask GitHub
/// about and to print. Only a login that passes GitHub's rule is ever here, and only from text
/// written as an account, with `=`: a value pasted into the setting by mistake goes nowhere.
#[derive(Clone, PartialEq, Eq)]
pub struct Named {
    pub login: String,
    pub number: Option<u64>,
}

// A login is never printed by `Debug` (rust-07c2): only the number says who.
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("number", &self.number)
            .field("authors", &self.authors)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Named {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Named")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

/// The setting, read.
#[derive(Debug, Default)]
pub struct Listed {
    /// Every account, when nothing is wrong.
    pub accounts: Vec<Account>,
    /// What is wrong, one sentence each, naming an entry by its place and never its text.
    pub wrong: Vec<String>,
    /// The entries whose login can be asked about, at most [`MOST`].
    pub named: Vec<Named>,
}

/// GitHub's rule for a login: letters, digits and single hyphens, none at either end, at most 39.
pub fn is_login(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LOGIN_BYTES
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--")
}

/// An account's number: digits only, and not 0.
fn number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|&n| n > 0)
}

/// An author is written as a slug, by the engine's own rule for one, in any script. So the text
/// is already what the engine would make of it: lowercase letters, digits, marks, `-` and `_`.
fn is_author(text: &str) -> bool {
    agent_tale_core::slug_from_title(text).as_deref() == Some(text)
}

/// Read the setting.
pub fn read(setting: &str) -> Listed {
    let mut listed = Listed::default();
    let entries: Vec<&str> = setting.split(';').map(str::trim).collect();
    if entries.len() > MOST {
        listed
            .wrong
            .push(format!("lists more than {MOST} accounts"));
    }
    let mut numbers = HashSet::new();
    let mut logins = HashSet::new();
    for (i, entry) in entries.iter().take(MOST).enumerate() {
        let at = i + 1;
        let mut wrong = |why: &str| listed.wrong.push(format!("its entry {at} {why}"));
        if entry.is_empty() {
            wrong("is empty");
            continue;
        }
        let (who, authors) = entry.split_once('=').unwrap_or((entry, ""));
        let (login, digits) = match who.split_once(':') {
            Some((l, n)) => (l.trim(), Some(n.trim())),
            None => (who.trim(), None),
        };
        let good_login = is_login(login);
        if !good_login {
            wrong(
                "does not start with a GitHub login (letters, digits and single hyphens, at most \
                 39)",
            );
        } else if !logins.insert(login.to_ascii_lowercase()) {
            wrong("names the same login as an entry before it");
        }
        let id = digits.and_then(number);
        match (digits, id) {
            (None, _) => wrong("has no account number (--remote-check says what to write)"),
            (Some(_), None) => wrong("has an account number that is not a number"),
            (Some(_), Some(n)) => {
                if !numbers.insert(n) {
                    wrong("has the same account number as an entry before it");
                }
            }
        }
        let authors: Vec<&str> = authors.split(',').map(str::trim).collect();
        if authors == [""] {
            wrong("has no author");
        } else if authors.iter().any(|a| !is_author(a)) {
            wrong(
                "has an author that is not a slug: write the name of its file in authors/, in \
                 lowercase, with no spaces or dots",
            );
        } else if authors.iter().collect::<HashSet<_>>().len() != authors.len() {
            wrong("names the same author twice");
        }
        if good_login {
            if entry.contains('=') {
                listed.named.push(Named {
                    login: login.to_owned(),
                    number: id,
                });
            }
            if let Some(n) = id {
                listed.accounts.push(Account {
                    number: n,
                    login: login.to_owned(),
                    authors: authors.iter().map(|&a| a.to_owned()).collect(),
                });
            }
        }
    }
    if !listed.wrong.is_empty() {
        listed.accounts.clear();
    }
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_are_read_with_their_authors_in_order_in_any_script() {
        let listed = read(" ann-gh:12345=ann,assistant ; bo-gh:678 = สมชาย-ใจดี , ann ");
        assert!(listed.wrong.is_empty(), "{:?}", listed.wrong);
        assert_eq!(
            listed.accounts,
            [
                Account {
                    number: 12345,
                    login: "ann-gh".into(),
                    authors: vec!["ann".into(), "assistant".into()],
                },
                // The same author in two accounts is fine.
                Account {
                    number: 678,
                    login: "bo-gh".into(),
                    authors: vec!["สมชาย-ใจดี".into(), "ann".into()],
                },
            ]
        );
    }

    #[test]
    fn each_wrong_entry_is_named_by_its_place_and_no_account_is_kept() {
        let thirty_three = (1..=33)
            .map(|i| format!("u{i}:{i}=a"))
            .collect::<Vec<_>>()
            .join(";");
        for (setting, wrong) in [
            ("ann=ann", "its entry 1 has no account number"),
            (
                "ann:=ann",
                "its entry 1 has an account number that is not a number",
            ),
            (
                "ann:+5=ann",
                "its entry 1 has an account number that is not a number",
            ),
            (
                "ann:0=ann",
                "its entry 1 has an account number that is not a number",
            ),
            (
                "ann:99999999999999999999=ann",
                "its entry 1 has an account number that is not a number",
            ),
            (
                "ann:5=ann;bo:05=bo",
                "its entry 2 has the same account number",
            ),
            (
                "ann:5=ann;ANN:6=bo",
                "its entry 2 names the same login as an entry before it",
            ),
            ("ann:5", "its entry 1 has no author"),
            ("ann:5=", "its entry 1 has no author"),
            ("ann:5=ann,", "its entry 1 has an author that is not a slug"),
            ("ann:5=Ann", "its entry 1 has an author that is not a slug"),
            ("ann:5=../x", "its entry 1 has an author that is not a slug"),
            ("ann:5=a=b", "its entry 1 has an author that is not a slug"),
            ("ann:5=ann,ann", "its entry 1 names the same author twice"),
            ("", "its entry 1 is empty"),
            ("ann:5=ann;", "its entry 2 is empty"),
            (
                "-ann:5=ann",
                "its entry 1 does not start with a GitHub login",
            ),
            (
                "an--n:5=ann",
                "its entry 1 does not start with a GitHub login",
            ),
            (
                "ann/../x:5=ann",
                "its entry 1 does not start with a GitHub login",
            ),
            (
                &"a".repeat(40),
                "its entry 1 does not start with a GitHub login",
            ),
            (&thirty_three, "lists more than 32 accounts"),
        ] {
            let listed = read(setting);
            assert!(
                listed.wrong.iter().any(|w| w.contains(wrong)),
                "{setting:?}: {wrong:?} missing from {:?}",
                listed.wrong
            );
            assert!(listed.accounts.is_empty(), "{setting:?}");
            assert!(listed.named.len() <= MOST, "{setting:?}");
        }
        assert!(
            read(&thirty_three[..thirty_three.rfind(';').unwrap_or(0)])
                .wrong
                .is_empty()
        );
    }

    #[test]
    fn only_a_github_login_is_ever_asked_about() {
        // A client secret pasted here by mistake is 40 characters: too long to be a login. And
        // text with no `=` is not written as an account, whatever it looks like.
        let listed = read(&format!(
            "{}=x;looks-like-a-login;a b=x;ann=ann;bo:7=bo",
            "f".repeat(40)
        ));
        assert_eq!(
            listed.named,
            [
                Named {
                    login: "ann".into(),
                    number: None
                },
                Named {
                    login: "bo".into(),
                    number: Some(7)
                },
            ]
        );
        assert!(is_login("a") && is_login("A-b-9") && is_login(&"a".repeat(39)));
    }
}
