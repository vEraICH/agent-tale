//! Secrets stay out of tales (safety rule 5): find text that looks like a credential, so the
//! build can warn. Hand-written matchers for shapes that are unmistakable; no regular
//! expressions. A finding never carries the secret: only its first four characters and its
//! length.

/// Something that looks like a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secret {
    /// The line it is on, from 1.
    pub line: usize,
    /// What it looks like: "a private key", "an AWS access key id", …
    pub kind: &'static str,
    /// Its first four characters, safe to show.
    pub start: String,
    /// How many characters it has.
    pub length: usize,
}

impl Secret {
    /// `line 12: this looks like a GitHub token (ghp_…, 40 characters)`.
    pub fn describe(&self) -> String {
        format!(
            "this looks like {} ({}…, {} characters); keep secrets out of a journal",
            self.kind, self.start, self.length
        )
    }
}

/// Every place in `text` that looks like a secret, in order.
pub fn find_secrets(text: &str) -> Vec<Secret> {
    let mut found = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        // A private key block: from its BEGIN line to its END line.
        if line.contains("-----BEGIN ") && line.contains("PRIVATE KEY-----") {
            let end = lines[i..]
                .iter()
                .position(|l| l.contains("-----END ") && l.contains("PRIVATE KEY-----"))
                .map_or(i, |j| i + j);
            let length: usize = lines[i..=end]
                .iter()
                .map(|l| l.chars().count())
                .sum::<usize>()
                + (end - i);
            let start = line.trim_start();
            found.push(Secret {
                line: i + 1,
                kind: "a private key",
                start: start.chars().take(4).collect(),
                length,
            });
        }
        for (kind, token) in tokens(line) {
            found.push(Secret {
                line: i + 1,
                kind,
                start: token.chars().take(4).collect(),
                length: token.chars().count(),
            });
        }
    }
    found
}

/// The tokens on one line: each starts where the character before it is not a letter or digit.
fn tokens(line: &str) -> Vec<(&'static str, &str)> {
    let mut found = Vec::new();
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < line.len() {
        let boundary = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        if boundary
            && line.is_char_boundary(at)
            && let Some((kind, len)) = token_at(&line[at..])
        {
            found.push((kind, &line[at..at + len]));
            at += len;
            continue;
        }
        at += 1;
    }
    found
}

/// A run of characters from `rest`'s start that pass `ok`.
fn run(rest: &str, ok: impl Fn(u8) -> bool) -> usize {
    rest.bytes().take_while(|&b| ok(b)).count()
}

fn token_at(s: &str) -> Option<(&'static str, usize)> {
    let alnum = |b: u8| b.is_ascii_alphanumeric();
    let key = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    // AWS: AKIA and exactly 16 capital letters or digits, then no more.
    if let Some(rest) = s.strip_prefix("AKIA") {
        let n = run(rest, |b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if n == 16 && !rest.as_bytes().get(16).is_some_and(|&b| alnum(b)) {
            return Some(("an AWS access key id", 20));
        }
    }
    // GitHub: a fine-grained token, or a classic one with its prefix, then a long run.
    if let Some(rest) = s.strip_prefix("github_pat_") {
        let n = run(rest, word);
        if n >= 40 {
            return Some(("a GitHub token", 11 + n));
        }
    }
    for prefix in ["ghp_", "gho_", "ghs_"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let n = run(rest, alnum);
            if n >= 30 {
                return Some(("a GitHub token", 4 + n));
            }
        }
    }
    // Slack: xoxb-, xoxp- and their kin, then a long run of letters, digits and hyphens.
    for prefix in ["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-", "xoxe-"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let n = run(rest, |b| b.is_ascii_alphanumeric() || b == b'-');
            if n >= 20 {
                return Some(("a Slack token", 5 + n));
            }
        }
    }
    // sk-, as several AI providers write their keys (sk-ant-, sk-proj-), then at least 20 key
    // characters.
    if let Some(rest) = s.strip_prefix("sk-") {
        let n = run(rest, key);
        if n >= 20 {
            return Some(("an API key", 3 + n));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every value below is made up: none of them is, or was, a real credential. Each is put
    // together from pieces when the test runs, so no key-shaped value is written whole in the
    // source, where a secret scanner would take it for a real one.
    /// An AWS key id's shape: `AKIA` (or `ASIA`, a temporary one) and sixteen letters.
    fn fake_aws(prefix: &str) -> String {
        format!("{prefix}{}", "FAKE".repeat(4))
    }
    /// A private key block's first and last lines, around a made-up body.
    fn fake_private_key() -> String {
        let block = "OPENSSH PRIVATE KEY";
        format!("-----BEGIN {block}-----\nFAKE\n-----END {block}-----")
    }
    fn fake(prefix: &str, n: usize) -> String {
        format!(
            "{prefix}{}",
            "FAKE0".repeat(n).chars().take(n).collect::<String>()
        )
    }

    #[test]
    fn each_shape_is_found_with_its_line() {
        let gh = fake("ghp_", 36);
        let pat = fake("github_pat_", 60);
        let slack = format!("xoxb-{}", "1234567890-fake".repeat(2));
        let sk = fake("sk-ant-", 30);
        let aws = fake_aws("AKIA");
        let key = fake_private_key();
        let text =
            format!("Line one.\nkey: {aws}\ntoken {gh} and {pat}\n`{slack}`\n{sk}.\n{key}\n");
        let found = find_secrets(&text);
        let summary: Vec<(usize, &str, &str, usize)> = found
            .iter()
            .map(|s| (s.line, s.kind, s.start.as_str(), s.length))
            .collect();
        assert_eq!(
            summary,
            [
                (2, "an AWS access key id", "AKIA", 20),
                (3, "a GitHub token", "ghp_", 40),
                (3, "a GitHub token", "gith", 71),
                (4, "a Slack token", "xoxb", 35),
                (5, "an API key", "sk-a", 37),
                (6, "a private key", "----", 74),
            ]
        );
        // The description never holds the secret.
        for s in &found {
            let d = s.describe();
            assert!(
                !d.contains(&aws) && !d.contains(&gh) && !d.contains(&sk),
                "{d}"
            );
        }
    }

    #[test]
    fn what_each_matcher_leaves_alone() {
        let aws = format!("{}X {}", fake_aws("AKIA"), fake_aws("ASIA"));
        for text in [
            "A tale with no secrets, and words like task-oriented and disk-backed.",
            // AWS: a 17th character, or a temporary ASIA key.
            aws.as_str(),
            // GitHub: a prefix with a short run, as prose names the format.
            "Classic tokens start with ghp_ and github_pat_ for fine-grained ones.",
            // Slack: a webhook address has no token prefix.
            "https://hooks.slack.com/services/T000/B000/XXXX xoxb-1234",
            // sk-: too short, or inside a word.
            "sk-1234 and risk-assessment-framework-for-teams-2026",
            // A public key block.
            "-----BEGIN PUBLIC KEY-----",
        ] {
            assert!(
                find_secrets(text).is_empty(),
                "{text}: {:?}",
                find_secrets(text)
            );
        }
    }
}
