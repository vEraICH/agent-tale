//! Secrets, random values and sealing (rust-07c2). Everything here comes from graviola, which the
//! door has checked the processor for before it starts (D52).
//!
//! **Sealing** lets the door hand something to a browser or an app and know, when it comes back,
//! that the door wrote it, that nobody changed it and that nobody could read it: XChaCha20-Poly1305
//! with a key made at random when the door starts, and a new random 24-byte nonce each time. The
//! door keeps nothing for it, and after a restart nothing sealed before can be opened.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use graviola::aead::XChaCha20Poly1305;
use graviola::hashing::{Hash as _, Sha256};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The longest sealed text that is opened.
const MOST_SEALED: usize = 8 * 1024;
const NONCE: usize = 24;
const TAG: usize = 16;

/// A value that is never printed: its `Debug` is a fixed word, and it has no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value itself, to send where it belongs. Never to a log, a page or an error.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

/// `N` random bytes, or none at all when there is no randomness.
pub fn random<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    graviola::random::fill(&mut bytes).ok()?;
    Some(bytes)
}

/// Bytes as text that is safe in an address, a header or a page.
pub fn text(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A new token: 32 random bytes as 43 characters.
pub fn token() -> Option<String> {
    random::<32>().map(|bytes| text(&bytes))
}

/// The SHA-256 of a text, or of bytes.
pub fn hash(value: impl AsRef<[u8]>) -> [u8; 32] {
    let mut out = [0u8; 32];
    // A SHA-256 output is always 32 bytes, so the lengths cannot differ.
    out.copy_from_slice(Sha256::hash(value.as_ref()).as_ref());
    out
}

/// PKCE's S256 (RFC 7636): the challenge of a verifier.
pub fn challenge(verifier: &str) -> String {
    text(&hash(verifier))
}

/// Are two secrets the same? Their hashes are compared, in constant time, so how long it takes
/// tells nothing about where they differ.
pub fn same(a: &str, b: &str) -> bool {
    Sha256::hash(a.as_bytes()) == Sha256::hash(b.as_bytes())
}

/// What a sealed text is for. It is sealed with its kind, so one can never be used as another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The consent page's form.
    Form,
    /// The cookie that carries a sign-in to GitHub and back.
    SignIn,
    /// A refresh token.
    Refresh,
}

impl Kind {
    fn name(self) -> &'static [u8] {
        match self {
            Self::Form => b"agent-tale form 1",
            Self::SignIn => b"agent-tale sign-in cookie 1",
            Self::Refresh => b"agent-tale refresh token 1",
        }
    }
}

pub struct Sealer(XChaCha20Poly1305);

impl Sealer {
    /// A sealer with a new random key; none when there is no randomness.
    pub fn new() -> Option<Self> {
        random::<32>().map(|key| Self(XChaCha20Poly1305::new(key)))
    }

    pub fn seal<T: Serialize>(&self, kind: Kind, value: &T) -> Option<String> {
        let mut body = serde_json::to_vec(value).ok()?;
        let nonce = random::<NONCE>()?;
        let mut tag = [0u8; TAG];
        self.0.encrypt(&nonce, kind.name(), &mut body, &mut tag);
        Some(text(&[&nonce[..], &body, &tag].concat()))
    }

    /// The value inside, if this door sealed this text as this kind.
    pub fn open<T: DeserializeOwned>(&self, kind: Kind, sealed: &str) -> Option<T> {
        if sealed.len() > MOST_SEALED {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(sealed).ok()?;
        let (nonce, rest) = bytes.split_first_chunk::<NONCE>()?;
        let (body, tag) = rest.split_last_chunk::<TAG>()?;
        let mut body = body.to_vec();
        self.0.decrypt(nonce, kind.name(), &mut body, tag).ok()?;
        serde_json::from_slice(&body).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_cannot_be_printed() {
        let secret = Secret::new("hunter2".into());
        for printed in [format!("{secret:?}"), format!("{secret:#?}")] {
            assert_eq!(printed, "[secret]");
        }
        assert_eq!(secret.expose(), "hunter2");
    }

    /// The test values of RFC 7636, appendix B.
    #[test]
    fn a_pkce_challenge_is_made_as_the_standard_says() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn what_is_sealed_opens_only_unchanged_as_its_own_kind_and_with_its_own_key() {
        let sealer = Sealer::new().unwrap_or_else(|| panic!("no key"));
        let value = ("state".to_owned(), 7u64);
        let sealed = sealer.seal(Kind::Form, &value).unwrap_or_default();
        assert_eq!(sealer.open(Kind::Form, &sealed), Some(value.clone()));
        assert!(!sealed.contains("state"));
        assert_ne!(sealer.seal(Kind::Form, &value), Some(sealed.clone()));
        for kind in [Kind::SignIn, Kind::Refresh] {
            assert_eq!(
                sealer.open::<(String, u64)>(kind, &sealed),
                None,
                "{kind:?}"
            );
        }
        let other = Sealer::new().unwrap_or_else(|| panic!("no key"));
        assert_eq!(other.open::<(String, u64)>(Kind::Form, &sealed), None);
        for at in 0..sealed.len() {
            let mut changed = sealed.clone().into_bytes();
            changed[at] = if changed[at] == b'A' { b'B' } else { b'A' };
            let changed = String::from_utf8(changed).unwrap_or_default();
            // The last character has spare bits, which the decoder refuses when they are set.
            assert_eq!(
                sealer.open::<(String, u64)>(Kind::Form, &changed),
                None,
                "changed at {at}"
            );
        }
        for wrong in ["", "x", "!!!!", &sealed[..30], &"A".repeat(100_000)] {
            assert_eq!(sealer.open::<(String, u64)>(Kind::Form, wrong), None);
        }
    }

    #[test]
    fn the_same_secret_is_the_same_and_no_other() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd") && !same("abc", "") && !same("abc", "abcd"));
    }
}
