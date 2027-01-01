//! Room ids, device keys and names.

use std::fmt::{self, Write as _};
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

use super::protocol::{Introduction, JoinError};
use super::store::Member;

/// The longest name or pronouns, in characters.
pub const MAX_NAME: usize = 24;

const ID_BYTES: usize = 16;
const KEY_BYTES: usize = 32;

/// A room's id: 128 random bits. Knowing it is being invited.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomId(String);

/// The text isn't a room id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a room id")]
pub struct InvalidRoomId;

impl RoomId {
    /// A new one.
    ///
    /// # Errors
    ///
    /// Returns an error if the system has no randomness to give.
    pub fn random() -> Result<Self, getrandom::Error> {
        Ok(Self(hex(&random::<ID_BYTES>()?)))
    }

    /// As it appears in a link.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for RoomId {
    type Err = InvalidRoomId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let valid = s.len() == ID_BYTES * 2
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        valid.then(|| Self(s.to_owned())).ok_or(InvalidRoomId)
    }
}

/// The secret that makes a device one person in one room.
pub struct Key(String);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    /// A new one.
    ///
    /// # Errors
    ///
    /// Returns an error if the system has no randomness to give.
    pub fn random() -> Result<Self, getrandom::Error> {
        Ok(Self(hex(&random::<KEY_BYTES>()?)))
    }

    /// The key itself, to give to its device.
    #[must_use]
    pub fn expose(self) -> String {
        self.0
    }

    /// What the server keeps.
    #[must_use]
    pub fn hash(&self) -> KeyHash {
        KeyHash::of(&self.0)
    }
}

/// A key's SHA-256. The key is long and random, so this needs no salt or slow hashing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyHash(pub Vec<u8>);

impl KeyHash {
    /// Hashes a key someone presented.
    #[must_use]
    pub fn of(key: &str) -> Self {
        Self(Sha256::digest(key.as_bytes()).to_vec())
    }
}

/// How a connection shows who it is in a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Credential {
    /// The key its device was given.
    Key(KeyHash),
    /// The account it's signed in to, from a ticket.
    Account(Uuid),
}

impl Credential {
    /// Whether it shows this is `member`.
    #[must_use]
    pub fn proves(&self, member: &Member) -> bool {
        match self {
            Self::Key(key) => member.key == *key,
            Self::Account(account) => member.account == Some(*account),
        }
    }
}

/// Random bytes from the operating system.
///
/// # Errors
///
/// Returns an error if the system has none to give.
pub fn random<const N: usize>() -> Result<[u8; N], getrandom::Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string can't fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Text with its spaces tidied, and each letter written one way.
#[must_use]
pub fn tidy(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").nfc().collect::<String>()
}

/// Whether text is short enough for a name, and every character of it can be shown.
#[must_use]
pub fn fits(text: &str) -> bool {
    text.chars().count() <= MAX_NAME && showable(text)
}

/// Whether every character of text can be shown.
#[must_use]
pub fn showable(text: &str) -> bool {
    !text.chars().any(unshowable)
}

/// Tidies a name and checks it can be shown. Whether it's one that's allowed is
/// [`names`](crate::names)' to say.
///
/// # Errors
///
/// Returns [`JoinError::BadName`] if it can't be used.
pub fn check(given: &Introduction) -> Result<Introduction, JoinError> {
    let name = tidy(&given.name);
    let pronouns = given.pronouns.as_deref().map(tidy);
    let pronouns = pronouns.filter(|p| !p.is_empty());
    if !name.chars().any(char::is_alphanumeric)
        || is_a_number(&name)
        || !fits(&name)
        || pronouns.as_deref().is_some_and(|p| !fits(p))
    {
        return Err(JoinError::BadName);
    }
    Ok(Introduction { name, pronouns })
}

/// Whether a name is what someone goes by until they've chosen one, such as "#3".
fn is_a_number(name: &str) -> bool {
    name.strip_prefix('#')
        .is_some_and(|rest| rest.chars().all(char::is_numeric))
}

/// Characters that are invisible or change the direction of the text around them, so one name
/// could be made to look like another.
fn unshowable(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}'
                | '\u{E0100}'..='\u{E01EF}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str) -> Result<String, JoinError> {
        let given = Introduction {
            name: name.to_owned(),
            pronouns: None,
        };
        check(&given).map(|i| i.name)
    }

    #[test]
    fn ids_and_keys_are_random_and_ids_read_back() {
        let id = RoomId::random().unwrap();
        assert_eq!(id.as_str().parse(), Ok(id.clone()));
        assert_ne!(id, RoomId::random().unwrap());
        for bad in ["", "table-1", &"A".repeat(32), &"a".repeat(31), "../../etc"] {
            assert_eq!(bad.parse::<RoomId>(), Err(InvalidRoomId), "{bad}");
        }
        let key = Key::random().unwrap();
        assert!(!format!("{key:?}").contains(&key.0));
        assert_eq!(key.hash(), KeyHash::of(&key.0));
        assert_ne!(key.hash(), Key::random().unwrap().hash());
    }

    #[test]
    fn names_are_tidied_and_checked() {
        assert_eq!(name("  Ana   Lima "), Ok("Ana Lima".to_owned()));
        // Two ways to type the same letter become one.
        assert_eq!(name("Zoe\u{308}"), Ok("Zo\u{EB}".to_owned()));
        for good in ["Zoë", "王伟", "Ana ✨", "#1 Ana", &"x".repeat(24)] {
            assert_eq!(name(good), Ok(good.to_owned()));
        }
        for bad in [
            "",
            "   ",
            "…",
            "A\u{200B}na",
            "\u{202E}anA",
            "A\0",
            "A\u{34F}na",
            "Ana\u{1160}",
            "Ana\u{E0100}",
            &"x".repeat(25),
            "#3",
        ] {
            assert_eq!(name(bad), Err(JoinError::BadName), "{bad:?}");
        }
    }

    #[test]
    fn empty_pronouns_are_none() {
        let given = |pronouns: &str| {
            check(&Introduction {
                name: "Dee".to_owned(),
                pronouns: Some(pronouns.to_owned()),
            })
        };
        assert_eq!(given(" ").unwrap().pronouns, None);
        assert_eq!(given("they/them").unwrap().pronouns.unwrap(), "they/them");
        assert!(given(&"x".repeat(25)).is_err());
    }
}
