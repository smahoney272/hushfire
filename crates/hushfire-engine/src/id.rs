//! Identifiers.
//!
//! Every identifier is its own type, so a seat can't be passed where a phase is expected. Names
//! that come from packs ([`Name`] and the types built on it) are restricted to short, lower-case
//! identifiers: they can't hold a person's name, an account ID or free text, which must never
//! enter the log ([ADR 0014](../../../docs/adr/0014-seats-and-retention.md)).

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A seat at the table. The log refers to seats, never to people
/// ([ADR 0014](../../../docs/adr/0014-seats-and-retention.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct SeatId(pub u16);

impl fmt::Display for SeatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "seat {}", self.0)
    }
}

/// The longest a [`Name`] may be, in bytes.
pub const MAX_NAME_LEN: usize = 64;

/// Why a string isn't a valid [`Name`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NameError {
    /// The string is empty.
    #[error("a name can't be empty")]
    Empty,
    /// The string is longer than [`MAX_NAME_LEN`].
    #[error("a name can be at most {MAX_NAME_LEN} bytes")]
    TooLong,
    /// The string contains something other than `a-z`, `0-9` and single inner hyphens.
    #[error("a name may contain only a-z, 0-9 and single hyphens between them")]
    InvalidCharacter,
}

/// A pack-defined identifier, such as a phase, module, fact or event name.
///
/// Lower-case ASCII letters and digits, joined by single hyphens, at most [`MAX_NAME_LEN`] bytes:
/// `night`, `nominate-and-vote`, `holds-token`. The restriction keeps free text out of events.
///
/// Names that come from packs or the network are checked with [`Name::new`]. Names fixed in code,
/// such as a module's own identifier, use [`name!`](crate::name), which checks them when the
/// crate compiles and needs no error handling.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(type = "string"))]
#[cfg_attr(
    feature = "json-schema",
    schemars(extend("pattern" = "^[a-z0-9]+(-[a-z0-9]+)*$", "maxLength" = MAX_NAME_LEN))
)]
#[serde(try_from = "String", into = "String")]
pub struct Name(Cow<'static, str>);

impl Name {
    /// Checks and wraps a name.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if `value` isn't a valid name.
    pub fn new(value: impl Into<String>) -> Result<Self, NameError> {
        let value = value.into();
        check_name(value.as_bytes())?;
        Ok(Self(Cow::Owned(value)))
    }

    /// Wraps a name written in code. Use [`name!`](crate::name) instead, which calls this in a
    /// `const` block so an invalid name fails the build rather than the game.
    #[doc(hidden)]
    #[must_use]
    #[expect(
        clippy::panic,
        reason = "only called by name!, in a const block, where a panic is a compile error"
    )]
    pub const fn from_static(value: &'static str) -> Self {
        match check_name(value.as_bytes()) {
            Ok(()) => Self(Cow::Borrowed(value)),
            Err(NameError::Empty) => panic!("a name can't be empty"),
            Err(NameError::TooLong) => panic!("a name is too long"),
            Err(NameError::InvalidCharacter) => {
                panic!("a name may contain only a-z, 0-9 and single hyphens between them")
            }
        }
    }

    /// The name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The one definition of a valid [`Name`], shared by [`Name::new`] and [`name!`](crate::name).
/// It's a `const fn`, so it can't use iterators.
const fn check_name(bytes: &[u8]) -> Result<(), NameError> {
    if bytes.is_empty() {
        return Err(NameError::Empty);
    }
    if bytes.len() > MAX_NAME_LEN {
        return Err(NameError::TooLong);
    }
    let mut rest = bytes;
    let mut previous = b'-'; // so a leading hyphen is caught like a doubled one
    while let [b, tail @ ..] = rest {
        let allowed = b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-';
        if !allowed || (*b == b'-' && previous == b'-') {
            return Err(NameError::InvalidCharacter);
        }
        previous = *b;
        rest = tail;
    }
    if previous == b'-' {
        return Err(NameError::InvalidCharacter);
    }
    Ok(())
}

/// A [`Name`] written in code, checked when the crate compiles.
///
/// ```
/// use hushfire_engine::id::{ModuleId, Name};
/// use hushfire_engine::name;
///
/// const NIGHT_ORDER: ModuleId = ModuleId(name!("night-order"));
/// let fact: Name = name!("holds-token");
/// assert_eq!(fact.as_str(), "holds-token");
/// ```
///
/// An invalid name doesn't compile:
///
/// ```compile_fail
/// let bad = hushfire_engine::name!("Night Order");
/// ```
#[macro_export]
macro_rules! name {
    ($value:literal) => {
        const { $crate::id::Name::from_static($value) }
    };
}

impl TryFrom<String> for Name {
    type Error = NameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Name {
    type Error = NameError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0.into_owned()
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! name_newtype {
    ($(#[$doc:meta])* $ty:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(transparent)]
        pub struct $ty(pub Name);

        impl $ty {
            /// Checks and wraps a name.
            ///
            /// # Errors
            ///
            /// Returns a [`NameError`] if `value` isn't a valid [`Name`].
            pub fn new(value: impl Into<String>) -> Result<Self, NameError> {
                Name::new(value).map(Self)
            }

            /// The name as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

name_newtype!(
    /// A phase in a [`PhasePlan`](crate::plan::PhasePlan), such as `night` or `day`.
    PhaseId
);
name_newtype!(
    /// A [`Module`](crate::module::Module), such as `night-order`.
    ModuleId
);
name_newtype!(
    /// A kind of fact about a seat or the game, such as `role` or `alive`.
    Fact
);
name_newtype!(
    /// A deadline the authority fires, such as `day-timer`.
    DeadlineId
);

/// The position of a batch in the [`GameLog`](crate::log::GameLog), counting from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BatchIndex(pub u64);

/// A point on one viewer's own timeline: how many earlier batches held something that viewer
/// could see. Projections use it in place of a [`BatchIndex`], which would let a player count
/// batches hidden from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ViewStep(pub u64);

/// Which authority produced a batch. It rises at every handover, so two devices can never both
/// run a game ([ADR 0012](../../../docs/adr/0012-game-authority.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AuthorityEpoch(pub u32);

/// The version of the engine that produced a batch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EngineVersion(pub String);

impl EngineVersion {
    /// The version of this build of the engine.
    #[must_use]
    pub fn current() -> Self {
        Self(env!("CARGO_PKG_VERSION").to_owned())
    }
}

/// The fingerprint of the compiled pack a game is pinned to
/// ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PackFingerprint(pub String);

/// A reference to free text (chat, notes, reasons) stored outside the log, so it can be deleted
/// on schedule ([ADR 0006](../../../docs/adr/0006-game-log.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct FreeTextRef(pub u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_accept_lower_case_identifiers() {
        for ok in ["night", "nominate-and-vote", "a", "role-2", "x9"] {
            assert!(Name::new(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn names_reject_anything_that_could_hold_free_text() {
        assert_eq!(Name::new(""), Err(NameError::Empty));
        assert!(Name::new("a".repeat(MAX_NAME_LEN)).is_ok());
        assert_eq!(
            Name::new("a".repeat(MAX_NAME_LEN + 1)),
            Err(NameError::TooLong)
        );
        for bad in [
            "Ana",
            "ana smith",
            "ana@example.com",
            "-night",
            "night-",
            "night--day",
            "nüit",
            "night_day",
        ] {
            assert_eq!(Name::new(bad), Err(NameError::InvalidCharacter), "{bad}");
        }
    }

    #[test]
    fn names_written_in_code_equal_the_same_names_checked_at_run_time() {
        const NIGHT: PhaseId = PhaseId(name!("night"));
        assert_eq!(NIGHT, PhaseId::new("night").unwrap());
        assert_eq!(name!("holds-token"), Name::new("holds-token").unwrap());
        let parsed: Name = serde_json::from_str("\"holds-token\"").unwrap();
        assert_eq!(parsed, name!("holds-token"));
        assert_eq!(serde_json::to_string(&name!("x9")).unwrap(), "\"x9\"");
    }

    #[test]
    fn names_are_checked_when_deserialized() {
        assert!(serde_json::from_str::<Name>("\"night\"").is_ok());
        assert!(serde_json::from_str::<Name>("\"Ana Smith\"").is_err());
        assert!(serde_json::from_str::<PhaseId>("\"Ana Smith\"").is_err());
    }
}
