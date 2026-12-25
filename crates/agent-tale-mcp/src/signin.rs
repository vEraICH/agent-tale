//! The store of sign-ins (rust-07c1, rust-07c2, D54, D55): the door's codes and tokens, in memory
//! only. A restart forgets them all, so no token is ever written anywhere and there is no key to
//! guard. Only hashes of the door's codes and access tokens are kept, with one exception: the
//! newest access token itself, for the [`GRACE`] after a refresh, so that it can be given again.
//! No networking here, and no clock: the time is passed in.
//!
//! **One way in.** A sign-in is made only by [`SignIns::exchange`], from a code that
//! [`SignIns::code_for`] made, for an account on the owner's list: `add` is private.
//!
//! It is bounded: at most [`PER_ACCOUNT`] codes and [`PER_ACCOUNT`] sign-ins for each listed
//! account, and ended ones are cleared as it is used. A refresh token is not kept at all: it is
//! sealed (`seal.rs`) and names its sign-in and its turn, so an old one is known without being
//! remembered.

use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

use crate::accounts::Account;
use crate::remote::giveback::Access;
use crate::seal::{self, Secret};

/// How long an access token works.
pub const TOKEN_TIME: Duration = Duration::from_secs(60 * 60);
/// How long a sign-in lasts from GitHub's page, however often it is refreshed.
pub const SIGN_IN_TIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How long the door's code works.
pub const CODE_TIME: Duration = Duration::from_secs(60);
/// How long a person has from the consent page to the end of GitHub's page.
pub const PAGE_TIME: Duration = Duration::from_secs(10 * 60);
/// How long after a refresh the refresh token just replaced gets the same new pair again; later,
/// it ends the sign-in.
pub const GRACE: Duration = Duration::from_secs(30);
/// The most codes, and the most sign-ins, one account holds; one more ends the oldest.
pub const PER_ACCOUNT: usize = 8;
/// A token as text: 32 bytes in base64url, with no padding.
const TOKEN_TEXT: usize = 43;

/// Someone signed in, as a request's token shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    /// Their GitHub account's number.
    pub account: u64,
    /// Which of the door's sign-ins the token is of.
    pub sign_in: u64,
}

/// GitHub's tokens for one person, kept to read the journal as them. Never sent to an app.
#[derive(Debug, Clone)]
pub struct GitHubTokens {
    /// Shared with the calls that use it; it goes back to GitHub when the last of them and the
    /// store have let go.
    pub access: Access,
    pub access_ends: Instant,
    /// GitHub takes it once.
    pub refresh: Secret,
}

/// What a good return from GitHub found: a listed account, and what the app asked for.
#[derive(Debug)]
pub struct Grant<'a> {
    pub account: &'a Account,
    /// The app's place in `apps::APPS`.
    pub app: usize,
    pub redirect: String,
    /// The app's PKCE challenge.
    pub challenge: String,
    pub github: GitHubTokens,
    /// The id of the cookie that carried this sign-in: it signs in once.
    pub cookie: [u8; 16],
}

/// A new pair for the app: the access token, and what the refresh token must name.
pub struct Issued {
    pub access: String,
    pub id: u64,
    pub turn: u64,
    pub expires_in: u64,
}

// Without the token: it is never printed.
impl fmt::Debug for Issued {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Issued")
            .field("id", &self.id)
            .field("turn", &self.turn)
            .finish_non_exhaustive()
    }
}

/// What a refresh token leads to.
#[derive(Debug)]
pub enum Refresh {
    /// Give a new pair now.
    Ready,
    /// Give the pair the last refresh gave, once more: its answer may not have arrived.
    Again(Issued),
    /// GitHub's token runs out first: refresh it with this, then give the new pair.
    AskGitHub(Secret),
    /// This sign-in is asking GitHub already.
    Busy,
    /// Too many refreshes this minute: seconds until the next.
    TooMany(u64),
    /// Not a refresh token that works.
    Invalid,
}

struct Person {
    account: u64,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "GitHub names the person: a commit names no one itself"
        )
    )]
    login: String,
    /// The authors this account writes as; the first when a tale names none.
    authors: Vec<String>,
}

// Without the login: it is never printed.
impl fmt::Debug for Person {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Person")
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Code {
    person: Person,
    app: usize,
    redirect: String,
    challenge: String,
    github: GitHubTokens,
    /// When GitHub's page said who this is.
    authorized: Instant,
    order: u64,
}

#[derive(Debug)]
struct SignIn {
    person: Person,
    app: usize,
    ends: Instant,
    access: [u8; 32],
    access_ends: Instant,
    /// The access token itself, for the [`GRACE`] after a refresh and no longer.
    again: Option<Secret>,
    /// How many times it has been refreshed: the turn the newest refresh token names.
    turn: u64,
    /// When the turn last changed.
    turned: Instant,
    /// The code that made it: seen again, it ends.
    code: [u8; 32],
    github: GitHubTokens,
    /// GitHub is being asked with its refresh token, which it takes once.
    asking: bool,
    /// The minute in which its refreshes are counted, and the count.
    window: Instant,
    refreshes: u32,
    order: u64,
}

#[derive(Debug, Default)]
pub struct SignIns {
    /// By the hash of the code.
    codes: HashMap<[u8; 32], Code>,
    held: HashMap<u64, SignIn>,
    /// By the hash of the access token.
    by_access: HashMap<[u8; 32], u64>,
    /// Cookies that have signed someone in, until they would end.
    used: HashMap<[u8; 16], Instant>,
    made: u64,
}

impl SignIns {
    /// Whose access token is this, if it is one and still works? A hash and two lookups.
    pub fn whose(&self, token: &str, now: Instant) -> Option<Caller> {
        // Nothing to hash for what cannot be a token.
        if token.len() != TOKEN_TEXT {
            return None;
        }
        let id = *self.by_access.get(&seal::hash(token))?;
        let held = self.held.get(&id)?;
        (now < held.access_ends).then_some(Caller {
            account: held.person.account,
            sign_in: id,
        })
    }

    /// GitHub's access token for a sign-in that is held, and whether it is being renewed now.
    pub fn github_access(&self, id: u64) -> Option<(Access, bool)> {
        let held = self.held.get(&id)?;
        Some((held.github.access.clone(), held.asking))
    }

    /// The authors a sign-in that is held writes as.
    pub fn authors(&self, id: u64) -> Option<Vec<String>> {
        Some(self.held.get(&id)?.person.authors.clone())
    }

    /// Has this cookie signed someone in already?
    pub fn used(&self, cookie: &[u8; 16]) -> bool {
        self.used.contains_key(cookie)
    }

    /// The door's code for a listed account that GitHub has just proven. `None` when the cookie
    /// has signed in already, or there is no randomness.
    pub fn code_for(&mut self, grant: Grant<'_>, now: Instant) -> Option<String> {
        self.clear(now);
        if self.used.contains_key(&grant.cookie) {
            return None;
        }
        let code = seal::token()?;
        let number = grant.account.number;
        loop {
            let held = self
                .codes
                .iter()
                .filter(|(_, c)| c.person.account == number);
            if held.clone().count() < PER_ACCOUNT {
                break;
            }
            let oldest = held.min_by_key(|(_, c)| c.order).map(|(hash, _)| *hash)?;
            self.codes.remove(&oldest);
        }
        self.made += 1;
        self.used.insert(grant.cookie, now + PAGE_TIME);
        self.codes.insert(
            seal::hash(&code),
            Code {
                person: Person {
                    account: number,
                    login: grant.account.login.clone(),
                    authors: grant.account.authors.clone(),
                },
                app: grant.app,
                redirect: grant.redirect,
                challenge: grant.challenge,
                github: grant.github,
                authorized: now,
                order: self.made,
            },
        );
        Some(code)
    }

    /// Swap the door's code for tokens. Any try with a real code uses it up, and a code seen a
    /// second time ends the sign-in it made: two hands have held it.
    pub fn exchange(
        &mut self,
        code: &str,
        app: Option<usize>,
        redirect: &str,
        verifier: &str,
        now: Instant,
    ) -> Option<Issued> {
        self.clear(now);
        let hash = seal::hash(code);
        let Some(found) = self.codes.remove(&hash) else {
            let made = self.held.iter().find(|(_, s)| s.code == hash);
            if let Some(id) = made.map(|(&id, _)| id) {
                self.end(id);
            }
            return None;
        };
        // RFC 7636: 43 to 128 unreserved characters.
        let verifier_is_one = (43..=128).contains(&verifier.len())
            && verifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'));
        let right = app == Some(found.app)
            && found.redirect == redirect
            && verifier_is_one
            && seal::same(&seal::challenge(verifier), &found.challenge);
        if !right {
            return None;
        }
        self.add(found, hash, now)
    }

    /// Make the sign-in. Private: [`SignIns::exchange`] is the one caller.
    fn add(&mut self, code: Code, hash: [u8; 32], now: Instant) -> Option<Issued> {
        let number = code.person.account;
        loop {
            let held = self.held.iter().filter(|(_, s)| s.person.account == number);
            if held.clone().count() < PER_ACCOUNT {
                break;
            }
            let oldest = held.min_by_key(|(_, s)| s.order).map(|(&id, _)| id)?;
            self.end(oldest);
        }
        let access = seal::token()?;
        self.made += 1;
        let id = self.made;
        let ends = code.authorized + SIGN_IN_TIME;
        let access_ends = ends.min(now + TOKEN_TIME);
        self.by_access.insert(seal::hash(&access), id);
        self.held.insert(
            id,
            SignIn {
                person: code.person,
                app: code.app,
                ends,
                access: seal::hash(&access),
                access_ends,
                again: None,
                turn: 0,
                turned: now,
                code: hash,
                github: code.github,
                asking: false,
                window: now,
                refreshes: 0,
                order: id,
            },
        );
        Some(Issued {
            access,
            id,
            turn: 0,
            expires_in: access_ends.saturating_duration_since(now).as_secs(),
        })
    }

    /// Look at a refresh token the door sealed: it names sign-in `id` at `turn`.
    pub fn begin_refresh(
        &mut self,
        id: u64,
        turn: u64,
        app: usize,
        most_a_minute: u32,
        now: Instant,
    ) -> Refresh {
        self.clear(now);
        let Some(held) = self.held.get_mut(&id) else {
            return Refresh::Invalid;
        };
        if turn != held.turn {
            // The one just replaced may be an answer that was lost on the way, or two requests
            // that crossed: the same app gets the same pair, and nothing moves on. Any older,
            // or that one later, means someone has a copy.
            let just_replaced =
                turn + 1 == held.turn && now.saturating_duration_since(held.turned) <= GRACE;
            if just_replaced {
                return match &held.again {
                    Some(access) if held.app == app => Refresh::Again(Issued {
                        access: access.expose().to_owned(),
                        id,
                        turn: held.turn,
                        expires_in: held.access_ends.saturating_duration_since(now).as_secs(),
                    }),
                    _ => Refresh::Invalid,
                };
            }
            if turn < held.turn {
                self.end(id);
            }
            return Refresh::Invalid;
        }
        if held.app != app {
            return Refresh::Invalid;
        }
        if held.asking {
            return Refresh::Busy;
        }
        let minute = Duration::from_secs(60);
        if now.saturating_duration_since(held.window) >= minute {
            held.window = now;
            held.refreshes = 0;
        }
        if held.refreshes >= most_a_minute {
            let left = minute.saturating_sub(now.saturating_duration_since(held.window));
            return Refresh::TooMany(left.as_secs().max(1));
        }
        held.refreshes += 1;
        // Would GitHub's token end before the one the door is about to give?
        if held.github.access_ends < held.ends.min(now + TOKEN_TIME) {
            held.asking = true;
            Refresh::AskGitHub(held.github.refresh.clone())
        } else {
            Refresh::Ready
        }
    }

    /// GitHub gave new tokens: they are kept whether or not the app still waits. A sign-in that
    /// has ended meanwhile keeps nothing, and they go back.
    pub fn github_gave(&mut self, id: u64, tokens: GitHubTokens) {
        if let Some(held) = self.held.get_mut(&id) {
            held.github = tokens;
            held.asking = false;
        }
    }

    /// GitHub did not answer: the door's refresh token is not used up, and GitHub's is kept to
    /// try again. If GitHub took it all the same, the next try ends the sign-in.
    pub fn github_was_silent(&mut self, id: u64) {
        if let Some(held) = self.held.get_mut(&id) {
            held.asking = false;
        }
    }

    /// A new pair for the sign-in: the old access token stops, and the turn moves on.
    pub fn rotate(&mut self, id: u64, now: Instant) -> Option<Issued> {
        let access = seal::token()?;
        let held = self.held.get_mut(&id)?;
        self.by_access.remove(&held.access);
        held.access = seal::hash(&access);
        held.access_ends = held.ends.min(now + TOKEN_TIME);
        held.again = Some(Secret::new(access.clone()));
        held.turn += 1;
        held.turned = now;
        self.by_access.insert(held.access, id);
        Some(Issued {
            access,
            id,
            turn: held.turn,
            expires_in: held.access_ends.saturating_duration_since(now).as_secs(),
        })
    }

    /// End a sign-in: its tokens, and GitHub's, are forgotten.
    pub fn end(&mut self, id: u64) {
        if let Some(held) = self.held.remove(&id) {
            self.by_access.remove(&held.access);
        }
    }

    /// Forget everyone, as the door does when it stops, so that GitHub's tokens go back.
    pub fn forget_all(&mut self) {
        self.codes.clear();
        self.held.clear();
        self.by_access.clear();
        self.used.clear();
    }

    /// Forget what has run out. The door does this on a timer as well as when it is used.
    pub fn clear(&mut self, now: Instant) {
        self.codes
            .retain(|_, c| now.saturating_duration_since(c.authorized) < CODE_TIME);
        let by_access = &mut self.by_access;
        self.held.retain(|_, s| {
            let goes_on = now < s.ends;
            if !goes_on {
                by_access.remove(&s.access);
            }
            goes_on
        });
        self.used.retain(|_, until| now < *until);
        for held in self.held.values_mut() {
            if now.saturating_duration_since(held.turned) > GRACE {
                held.again = None;
            }
        }
    }
}

#[cfg(test)]
pub mod for_tests {
    use super::*;

    pub const VERIFIER: &str = "a-verifier-of-at-least-forty-three-characters";

    /// Let this much time seem to have passed for everything the store holds.
    pub fn age(store: &mut SignIns, by: Duration) {
        let earlier = |at: &mut Instant| *at = at.checked_sub(by).unwrap_or(*at);
        for code in store.codes.values_mut() {
            earlier(&mut code.authorized);
        }
        for held in store.held.values_mut() {
            earlier(&mut held.ends);
            earlier(&mut held.access_ends);
            earlier(&mut held.turned);
            earlier(&mut held.window);
            earlier(&mut held.github.access_ends);
        }
    }

    /// How much is held: codes, sign-ins, access tokens and used cookies.
    pub fn sizes(store: &SignIns) -> (usize, usize, usize, usize) {
        (
            store.codes.len(),
            store.held.len(),
            store.by_access.len(),
            store.used.len(),
        )
    }

    /// When each of GitHub's access tokens held will end.
    pub fn github_ends(store: &SignIns) -> Vec<Instant> {
        let codes = store.codes.values().map(|c| c.github.access_ends);
        let held = store.held.values().map(|s| s.github.access_ends);
        codes.chain(held).collect()
    }

    /// What a good return from GitHub at `now` would grant this account.
    pub fn grant(account: &Account, now: Instant) -> Grant<'_> {
        Grant {
            account,
            app: 0,
            redirect: "https://claude.ai/api/mcp/auth_callback".into(),
            challenge: seal::challenge(VERIFIER),
            github: GitHubTokens {
                access: Access::new(Secret::new("ghu_made-up".into()), None, None),
                access_ends: now + Duration::from_secs(8 * 60 * 60),
                refresh: Secret::new("ghr_made-up".into()),
            },
            cookie: seal::random().unwrap_or_default(),
        }
    }

    /// Sign an account in, by the only way there is.
    pub fn sign_in(store: &mut SignIns, account: &Account, now: Instant) -> Issued {
        let code = store
            .code_for(grant(account, now), now)
            .unwrap_or_else(|| panic!("no code"));
        let redirect = "https://claude.ai/api/mcp/auth_callback";
        store
            .exchange(&code, Some(0), redirect, VERIFIER, now)
            .unwrap_or_else(|| panic!("no sign-in"))
    }
}

#[cfg(test)]
mod tests {
    use super::for_tests::*;
    use super::*;

    const REDIRECT: &str = "https://claude.ai/api/mcp/auth_callback";
    const SECOND: Duration = Duration::from_secs(1);
    const HOUR: Duration = TOKEN_TIME;

    fn account(number: u64) -> Account {
        Account {
            number,
            login: format!("u{number}"),
            authors: vec!["ann".into(), "assistant".into()],
        }
    }

    #[test]
    fn a_code_is_swapped_once_and_only_hashes_are_kept() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let code = store
            .code_for(grant(&account(5), now), now)
            .unwrap_or_default();
        assert_eq!(code.len(), TOKEN_TEXT);
        assert_eq!(store.whose(&code, now), None, "a code is not a token");
        let issued = store
            .exchange(&code, Some(0), REDIRECT, VERIFIER, now)
            .unwrap_or_else(|| panic!("no sign-in"));
        assert_eq!((issued.expires_in, issued.turn), (3600, 0));
        assert_eq!(
            store.whose(&issued.access, now),
            Some(Caller {
                account: 5,
                sign_in: issued.id
            })
        );
        let printed = format!("{store:?} {:?}", account(5));
        for secret in [&code, &issued.access, "ghu_made-up", "ghr_made-up", "u5"] {
            assert!(!printed.contains(secret), "{secret} is kept or printed");
        }
        let held = store.held.values().next();
        assert!(held.is_some_and(|s| s.person.login == "u5" && s.person.authors.len() == 2));
    }

    #[test]
    fn a_code_used_twice_ends_the_sign_in_it_made() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let code = store
            .code_for(grant(&account(5), now), now)
            .unwrap_or_default();
        let first = store.exchange(&code, Some(0), REDIRECT, VERIFIER, now);
        let access = first.map(|i| i.access).unwrap_or_default();
        assert!(store.whose(&access, now).is_some());
        // Much later than the code worked, too.
        let later = now + CODE_TIME + HOUR / 2;
        assert!(store.exchange(&code, Some(1), "x", "y", later).is_none());
        assert_eq!(store.whose(&access, later), None);
        assert!(store.held.is_empty() && store.by_access.is_empty());
    }

    #[test]
    fn a_wrong_try_with_a_real_code_uses_it_up() {
        let other = "another-verifier-of-at-least-forty-three-chars";
        for (app, redirect, verifier) in [
            (Some(1), REDIRECT, VERIFIER),
            (None, REDIRECT, VERIFIER),
            (Some(0), "http://localhost/callback", VERIFIER),
            (Some(0), "", VERIFIER),
            (Some(0), REDIRECT, other),
            (Some(0), REDIRECT, ""),
            (Some(0), REDIRECT, "short"),
        ] {
            let mut store = SignIns::default();
            let now = Instant::now();
            let code = store
                .code_for(grant(&account(5), now), now)
                .unwrap_or_default();
            assert!(
                store
                    .exchange(&code, app, redirect, verifier, now)
                    .is_none(),
                "{app:?} {redirect} {verifier}"
            );
            assert!(
                store
                    .exchange(&code, Some(0), REDIRECT, VERIFIER, now)
                    .is_none(),
                "used up"
            );
            assert!(store.held.is_empty());
        }
    }

    #[test]
    fn a_code_works_for_sixty_seconds() {
        for (after, works) in [(CODE_TIME - SECOND, true), (CODE_TIME, false)] {
            let mut store = SignIns::default();
            let now = Instant::now();
            let code = store
                .code_for(grant(&account(5), now), now)
                .unwrap_or_default();
            let got = store.exchange(&code, Some(0), REDIRECT, VERIFIER, now + after);
            assert_eq!(got.is_some(), works, "{after:?}");
        }
    }

    #[test]
    fn one_cookie_signs_in_once() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let listed = account(5);
        let mut first = grant(&listed, now);
        first.cookie = [7; 16];
        assert!(store.code_for(first, now).is_some());
        let mut again = grant(&listed, now);
        again.cookie = [7; 16];
        assert!(store.used(&[7; 16]));
        assert!(store.code_for(again, now + PAGE_TIME - SECOND).is_none());
    }

    #[test]
    fn a_new_pair_stops_the_old_access_token() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        let Refresh::Ready = store.begin_refresh(first.id, 0, 0, 10, now) else {
            panic!("not ready");
        };
        let next = store
            .rotate(first.id, now)
            .unwrap_or_else(|| panic!("no pair"));
        assert_eq!(next.turn, 1);
        assert_eq!(store.whose(&first.access, now), None);
        assert!(store.whose(&next.access, now).is_some());
        assert_eq!(store.by_access.len(), 1);
    }

    #[test]
    fn the_refresh_token_just_replaced_gets_the_same_pair_for_thirty_seconds() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        let next = store
            .rotate(first.id, now)
            .unwrap_or_else(|| panic!("no pair"));
        let Refresh::Again(again) = store.begin_refresh(first.id, 0, 0, 10, now + GRACE) else {
            panic!("not again");
        };
        assert_eq!(
            (again.access.as_str(), again.turn),
            (next.access.as_str(), 1)
        );
        assert_eq!(again.expires_in, (HOUR - GRACE).as_secs());
        assert!(!format!("{again:?} {store:?}").contains(&next.access));
        // After it: the token is kept no longer, and the old one means someone has a copy.
        store.clear(now + GRACE + SECOND);
        assert!(store.held.values().all(|s| s.again.is_none()));
        let late = store.begin_refresh(first.id, 0, 0, 10, now + GRACE + SECOND);
        assert!(matches!(late, Refresh::Invalid));
        assert_eq!(store.whose(&next.access, now), None);
        assert!(store.held.is_empty());
        // Two turns old is a copy at once, whatever the time.
        let first = sign_in(&mut store, &account(5), now);
        let _ = store.rotate(first.id, now);
        let _ = store.rotate(first.id, now);
        let old = store.begin_refresh(first.id, 0, 0, 10, now);
        assert!(matches!(old, Refresh::Invalid));
        assert!(store.held.is_empty());
    }

    #[test]
    fn another_app_s_name_on_a_refresh_token_is_refused() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        assert!(matches!(
            store.begin_refresh(first.id, 0, 1, 10, now),
            Refresh::Invalid
        ));
        assert!(store.whose(&first.access, now).is_some());
    }

    #[test]
    fn github_is_asked_only_when_its_token_would_end_first_and_only_once_at_a_time() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        // GitHub's token has eight hours; at seven it still outlasts a new one.
        let at_seven = now + 7 * HOUR;
        assert!(matches!(
            store.begin_refresh(first.id, 0, 0, 10, at_seven),
            Refresh::Ready
        ));
        let later = at_seven + SECOND;
        let asked = store.begin_refresh(first.id, 0, 0, 10, later);
        assert!(matches!(asked, Refresh::AskGitHub(ref t) if t.expose() == "ghr_made-up"));
        assert!(matches!(
            store.begin_refresh(first.id, 0, 0, 10, later),
            Refresh::Busy
        ));
        // Silent: the sign-in is as it was, and it may be asked again.
        store.github_was_silent(first.id);
        assert!(matches!(
            store.begin_refresh(first.id, 0, 0, 10, later),
            Refresh::AskGitHub(_)
        ));
    }

    #[test]
    fn refreshes_of_one_sign_in_are_counted() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        for turn in 0..10 {
            assert!(matches!(
                store.begin_refresh(first.id, turn, 0, 10, now),
                Refresh::Ready
            ));
            let _ = store.rotate(first.id, now);
        }
        assert!(matches!(
            store.begin_refresh(first.id, 10, 0, 10, now),
            Refresh::TooMany(60)
        ));
        assert!(matches!(
            store.begin_refresh(first.id, 10, 0, 10, now + 60 * SECOND),
            Refresh::Ready
        ));
    }

    #[test]
    fn a_token_works_for_an_hour_and_a_sign_in_for_thirty_days() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let first = sign_in(&mut store, &account(5), now);
        assert!(store.whose(&first.access, now + HOUR - SECOND).is_some());
        assert_eq!(store.whose(&first.access, now + HOUR), None);
        // Refreshed near the end, a token is only good to the end.
        let near = now + SIGN_IN_TIME - 10 * SECOND;
        let next = store
            .rotate(first.id, near)
            .unwrap_or_else(|| panic!("no pair"));
        assert_eq!(next.expires_in, 10);
        assert_eq!(store.whose(&next.access, now + SIGN_IN_TIME), None);
        assert!(matches!(
            store.begin_refresh(first.id, 1, 0, 10, now + SIGN_IN_TIME),
            Refresh::Invalid
        ));
        assert!(store.held.is_empty() && store.by_access.is_empty());
    }

    #[test]
    fn only_the_very_token_is_accepted() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let token = sign_in(&mut store, &account(5), now).access;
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
    fn a_ninth_ends_the_account_s_oldest_and_no_other_account_s() {
        let mut store = SignIns::default();
        let now = Instant::now();
        let other = sign_in(&mut store, &account(6), now).access;
        // All made in the same instant: the order they came in still counts.
        let tokens: Vec<String> = (0..9)
            .map(|_| sign_in(&mut store, &account(5), now).access)
            .collect();
        assert_eq!(store.whose(&tokens[0], now), None, "the oldest");
        for token in &tokens[1..] {
            assert!(store.whose(token, now).is_some());
        }
        assert!(store.whose(&other, now).is_some());
        assert_eq!((store.held.len(), store.by_access.len()), (9, 9));
        // Codes too.
        let codes: Vec<String> = (0..9)
            .map(|_| {
                store
                    .code_for(grant(&account(5), now), now)
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(store.codes.len(), PER_ACCOUNT);
        assert!(!store.codes.contains_key(&seal::hash(&codes[0])));
    }

    #[test]
    fn it_cannot_grow_with_time_or_with_sign_ins() {
        let mut store = SignIns::default();
        let mut now = Instant::now();
        for i in 0..5_000u64 {
            now += Duration::from_secs(7);
            let _ = sign_in(&mut store, &account(i % 32), now);
            assert!(store.held.len() <= 32 * PER_ACCOUNT);
            assert_eq!(store.by_access.len(), store.held.len());
            assert!(store.codes.is_empty());
            // Cookies are remembered for ten minutes: at one each seven seconds, 86 of them.
            assert!(store.used.len() <= 86, "{}", store.used.len());
        }
        let _ = sign_in(&mut store, &account(1), now + SIGN_IN_TIME);
        assert_eq!((store.held.len(), store.used.len()), (1, 1));
    }
}
