//! The secrets of signing in: session tokens and tickets, email codes and recovery codes. The
//! server keeps only their SHA-256 hashes.

use std::fmt;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::room::identity::random;

/// The letters codes are written in: digits and capitals without the ones that look alike
/// (`0` and `O`, `1`, `I` and `L`). 31 of them.
pub const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// How many characters an email code has: about 40 bits, with five tries.
pub const EMAIL_CODE_LEN: usize = 8;

/// How many characters a recovery code has: about 79 bits, enough to find the account by itself.
pub const RECOVERY_CODE_LEN: usize = 16;

const TOKEN_BYTES: usize = 32;

/// A long random secret: a session's token, a WebSocket ticket or a pending sign-up. 256 bits,
/// written as hex.
pub struct Token(String);

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(…)")
    }
}

impl Token {
    /// A new one.
    ///
    /// # Errors
    ///
    /// Returns an error if the system has no randomness to give.
    pub fn random() -> Result<Self, getrandom::Error> {
        Ok(Self(hex(&random::<TOKEN_BYTES>()?)))
    }

    /// The token itself, to give to its holder.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// What the server keeps.
    #[must_use]
    pub fn hash(&self) -> Vec<u8> {
        sha256(self.0.as_bytes())
    }

    /// The hash, as hex, for a Valkey key.
    #[must_use]
    pub fn hash_hex(&self) -> String {
        hex(&self.hash())
    }

    /// Reads a token someone presented. Anything but 64 lowercase hex digits isn't one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == TOKEN_BYTES * 2
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        valid.then(|| Self(text.to_owned()))
    }
}

/// A code from [`ALPHABET`], as people type it: case, spaces and dashes don't matter.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(…)")
    }
}

impl Code {
    /// A new code of `len` characters.
    ///
    /// # Errors
    ///
    /// Returns an error if the system has no randomness to give.
    pub fn random(len: usize) -> Result<Self, getrandom::Error> {
        let mut code = String::with_capacity(len);
        while code.len() < len {
            // Rejection sampling, so every letter is equally likely: 248 is 8 times 31.
            for byte in random::<32>()? {
                if byte < 248 && code.len() < len {
                    code.push(char::from(ALPHABET[usize::from(byte % 31)]));
                }
            }
        }
        Ok(Self(code))
    }

    /// Reads a code someone typed, of `len` characters once spaces and dashes are gone.
    #[must_use]
    pub fn parse(text: &str, len: usize) -> Option<Self> {
        let code: String = text
            .chars()
            .filter(|c| !matches!(c, ' ' | '-'))
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let valid = code.len() == len && code.bytes().all(|b| ALPHABET.contains(&b));
        valid.then_some(Self(code))
    }

    /// The code as it's shown: in groups of four, such as `ABCD-EFGH`.
    #[must_use]
    pub fn display(&self) -> String {
        let groups: Vec<&str> = self
            .0
            .as_bytes()
            .chunks(4)
            .filter_map(|c| std::str::from_utf8(c).ok())
            .collect();
        groups.join("-")
    }

    /// A recovery code's hash.
    #[must_use]
    pub fn hash(&self) -> Vec<u8> {
        sha256(self.0.as_bytes())
    }

    /// An email code's hash, bound to its challenge so a code works only for the message it was
    /// sent in.
    #[must_use]
    pub fn hash_for(&self, challenge: Uuid) -> Vec<u8> {
        let mut hasher = Sha256::new();
        hasher.update(challenge.as_bytes());
        hasher.update(self.0.as_bytes());
        hasher.finalize().to_vec()
    }
}

/// Compares two hashes in time that doesn't depend on where they differ.
#[must_use]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// The longest email address, in bytes (RFC 5321).
pub const MAX_ADDRESS: usize = 254;

/// Tidies an email address so one person's address always reads the same: trimmed, and the domain
/// in lowercase. The part before the `@` is kept as written, since mail servers may tell its cases
/// apart.
///
/// Returns `None` if it isn't an address.
#[must_use]
pub fn normalise_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() > MAX_ADDRESS {
        return None;
    }
    let (local, domain) = text.rsplit_once('@')?;
    let address = format!("{local}@{}", domain.to_ascii_lowercase());
    address.parse::<lettre::Address>().ok().map(|_| address)
}

fn sha256(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

/// Bytes from hex, as [`hex`] writes them.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Bytes as lowercase hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string can't fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn codes_use_only_letters_that_cant_be_mistaken() {
        for _ in 0..50 {
            let code = Code::random(EMAIL_CODE_LEN).unwrap();
            assert_eq!(code.0.len(), EMAIL_CODE_LEN);
            assert!(!code.0.contains(['0', 'O', '1', 'I', 'L']));
        }
        assert_eq!(ALPHABET.len(), 31);
    }

    #[test]
    fn codes_are_read_however_people_type_them() {
        let code = Code::parse("abcd-efgh", 8).unwrap();
        assert_eq!(code.display(), "ABCD-EFGH");
        assert_eq!(Code::parse(" AB CD EF GH ", 8), Some(code));
        assert_eq!(Code::parse("ABCDEFG", 8), None);
        assert_eq!(Code::parse("ABCDEFG0", 8), None, "0 isn't in the alphabet");
        assert_eq!(Code::parse("ABCDEFGHJ", 8), None);
    }

    #[test]
    fn an_email_code_works_only_for_its_own_challenge() {
        let code = Code::parse("ABCDEFGH", 8).unwrap();
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        assert_ne!(code.hash_for(a), code.hash_for(b));
        assert_eq!(code.hash_for(a), code.hash_for(a));
    }

    #[test]
    fn tokens_are_long_lowercase_hex() {
        let token = Token::random().unwrap();
        assert_eq!(token.expose().len(), 64);
        assert!(Token::parse(token.expose()).is_some());
        assert!(Token::parse(&token.expose().to_uppercase()).is_none());
        assert!(Token::parse("abc").is_none());
        assert_eq!(format!("{token:?}"), "Token(…)");
    }

    #[test]
    fn addresses_keep_their_local_part_and_lower_their_domain() {
        assert_eq!(
            normalise_address("  Ada.L@Example.ORG ").as_deref(),
            Some("Ada.L@example.org")
        );
        for bad in ["", "ada", "@example.org", "ada@", "a b@example.org"] {
            assert_eq!(normalise_address(bad), None, "{bad:?}");
        }
        let long = format!("{}@example.org", "a".repeat(250));
        assert_eq!(normalise_address(&long), None);
    }

    proptest! {
        #[test]
        fn hashes_compare_the_same_as_equality(a: Vec<u8>, b: Vec<u8>) {
            prop_assert_eq!(same(&a, &b), a == b);
        }

        #[test]
        fn a_shown_code_reads_back_as_itself(len in 1_usize..24) {
            let code = Code::random(len).unwrap();
            prop_assert_eq!(Code::parse(&code.display(), len), Some(code));
        }
    }
}
