//! The store of sign-ins (rust-07c1, D54): who holds which token, in memory only. A restart
//! forgets them all, so no token is ever written anywhere and there is no key to guard. No
//! networking here, and no clock: the time is passed in.
//!
//! **Nobody can sign in yet.** Only [`SignIns::add`] puts anything in, and nothing outside the
//! tests calls it until rust-07c2. The compiler holds that promise: the `expect(dead_code)` on it
//! stops being met the day it is called, and clippy fails.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use graviola::hashing::{Hash as _, Sha256};

use crate::accounts::Account;

/// How long a token works.
pub const TOKEN_TIME: Duration = Duration::from_secs(60 * 60);
/// The most sign-ins one account holds; one more ends the oldest.
pub const PER_ACCOUNT: usize = 8;
/// A token's random bytes.
const TOKEN_BYTES: usize = 32;
/// A token as text: 32 bytes in base64url, with no padding.
const TOKEN_TEXT: usize = 43;

/// Someone signed in, as a request's token shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    /// Their GitHub account's number.
    pub account: u64,
}

/// One sign-in.
#[derive(Debug)]
struct SignIn {
    account: u64,
    #[cfg_attr(not(test), expect(dead_code, reason = "rust-07d names the person"))]
    login: String,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "rust-07d signs tales with them")
    )]
    authors: Vec<String>,
    #[cfg_attr(not(test), expect(dead_code, reason = "rust-07c2 may show it"))]
    made: Instant,
    ends: Instant,
    /// Which came first, when two are made in one instant.
    order: u64,
}

/// Every sign-in there is, by the SHA-256 of its token. The token itself is never kept.
///
/// It is bounded: at most [`PER_ACCOUNT`] for each listed account, and ended ones are cleared as
/// it is used.
#[derive(Debug, Default)]
pub struct SignIns {
    by_hash: HashMap<[u8; 32], SignIn>,
    #[cfg_attr(not(test), expect(dead_code, reason = "rust-07c2 adds sign-ins"))]
    made: u64,
}

impl SignIns {
    /// Sign a listed account in, and give its new token; `None` when there is no randomness.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "rust-07c2 calls it: until then nothing is put here, so nobody can sign in"
        )
    )]
    pub fn add(&mut self, account: &Account, now: Instant) -> Option<String> {
        let token = new_token(graviola::random::fill)?;
        self.by_hash.retain(|_, s| now < s.ends);
        while self.of(account.number) >= PER_ACCOUNT {
            let oldest = self
                .by_hash
                .iter()
                .filter(|(_, s)| s.account == account.number)
                .min_by_key(|(_, s)| s.order)
                .map(|(hash, _)| *hash)?;
            self.by_hash.remove(&oldest);
        }
        self.made += 1;
        self.by_hash.insert(
            hashed(&token)?,
            SignIn {
                account: account.number,
                login: account.login.clone(),
                authors: account.authors.clone(),
                made: now,
                ends: now + TOKEN_TIME,
                order: self.made,
            },
        );
        Some(token)
    }

    /// Whose token is this, if it is one and still works? A hash and one lookup.
    pub fn whose(&mut self, token: &str, now: Instant) -> Option<Caller> {
        // Nothing to hash for what cannot be a token.
        if token.len() != TOKEN_TEXT || self.by_hash.is_empty() {
            return None;
        }
        let hash = hashed(token)?;
        let found = self.by_hash.get(&hash)?;
        if now >= found.ends {
            self.by_hash.remove(&hash);
            return None;
        }
        Some(Caller {
            account: found.account,
        })
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "only `add` counts"))]
    fn of(&self, account: u64) -> usize {
        self.by_hash
            .values()
            .filter(|s| s.account == account)
            .count()
    }
}

fn hashed(token: &str) -> Option<[u8; 32]> {
    Sha256::hash(token.as_bytes()).as_ref().try_into().ok()
}

/// A new token from `fill`'s random bytes, or none at all when it fails.
#[cfg_attr(not(test), expect(dead_code, reason = "only `add` makes tokens"))]
fn new_token<E>(fill: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Option<String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    fill(&mut bytes).ok()?;
    Some(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(number: u64) -> Account {
        Account {
            number,
            login: format!("u{number}"),
            authors: vec!["ann".into(), "assistant".into()],
        }
    }

    #[test]
    fn a_token_is_32_random_bytes_and_only_its_hash_is_kept() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let token = store.add(&account(5), now).unwrap_or_default();
        let other = store.add(&account(5), now).unwrap_or_default();
        assert_eq!(token.len(), TOKEN_TEXT);
        assert_eq!(URL_SAFE_NO_PAD.decode(&token).map(|b| b.len()), Ok(32));
        assert_ne!(token, other);
        assert!(!format!("{store:?}").contains(&token), "the token is kept");
        assert_eq!(store.whose(&token, now), Some(Caller { account: 5 }));
        let held = store.by_hash.values().next();
        assert!(held.is_some_and(|s| s.login == "u5" && s.authors.len() == 2 && s.made == now));
    }

    #[test]
    fn no_randomness_means_no_token() {
        assert_eq!(new_token(|_| Err::<(), ()>(())), None);
    }

    #[test]
    fn only_the_very_token_is_accepted() {
        let mut store = SignIns::default();
        let now = Instant::now();
        assert_eq!(store.whose(&"A".repeat(TOKEN_TEXT), now), None, "empty");
        let token = store.add(&account(5), now).unwrap_or_default();
        let mut changed = token.clone();
        let last = if changed.pop() == Some('A') { 'B' } else { 'A' };
        changed.push(last);
        for wrong in [
            "",
            "x",
            &changed,
            &token[1..],
            &format!("{token}="),
            &"A".repeat(TOKEN_TEXT),
            &"A".repeat(100_000),
        ] {
            assert_eq!(store.whose(wrong, now), None, "{wrong:.50}");
        }
    }

    #[test]
    fn a_token_works_for_one_hour() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let token = store.add(&account(5), now).unwrap_or_default();
        let second = Duration::from_secs(1);
        assert!(store.whose(&token, now + TOKEN_TIME - second).is_some());
        assert_eq!(store.whose(&token, now + TOKEN_TIME), None);
        assert!(store.by_hash.is_empty(), "the ended one is cleared");
    }

    #[test]
    fn a_ninth_sign_in_ends_the_account_s_oldest_and_no_other_account_s() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let other = store.add(&account(6), now).unwrap_or_default();
        // All made in the same instant: the order they came in still counts.
        let tokens: Vec<String> = (0..9)
            .map(|_| store.add(&account(5), now).unwrap_or_default())
            .collect();
        assert_eq!(store.whose(&tokens[0], now), None, "the oldest");
        for token in &tokens[1..] {
            assert!(store.whose(token, now).is_some());
        }
        assert!(store.whose(&other, now).is_some());
        assert_eq!(store.by_hash.len(), 9);
    }

    #[test]
    fn it_cannot_grow_with_time_or_with_sign_ins() {
        let mut store = SignIns::default();
        let mut now = Instant::now();
        for i in 0..20_000u64 {
            now += Duration::from_secs(7);
            let _ = store.add(&account(i % 32), now);
            assert!(store.by_hash.len() <= 32 * PER_ACCOUNT);
        }
        // Long after, one more sign-in leaves only itself.
        let _ = store.add(&account(1), now + TOKEN_TIME);
        assert_eq!(store.by_hash.len(), 1);
    }
}
