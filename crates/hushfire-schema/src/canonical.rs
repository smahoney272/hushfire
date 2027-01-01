//! Canonical JSON and fingerprints.
//!
//! The canonical form is compact JSON with every object's keys sorted by code point and every
//! number a whole number, so one pack has exactly one spelling. Its fingerprint is the SHA-256 of
//! those bytes. Games are pinned to a pack by fingerprint
//! ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)).

use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Why a value can't be written canonically, or a document isn't canonical.
#[derive(Debug, Error)]
pub enum CanonicalError {
    /// The value didn't serialize to JSON.
    #[error("the pack couldn't be written as JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The value holds a fraction, which the canonical form doesn't allow.
    #[error("the canonical form holds only whole numbers, not {0}")]
    Fraction(String),
    /// A document read back isn't written the canonical way.
    #[error("this JSON isn't in canonical form")]
    NotCanonical,
}

/// The canonical JSON for a value.
///
/// # Errors
///
/// Returns a [`CanonicalError`] if the value can't be written as JSON or holds a fraction.
pub fn to_string<T: Serialize>(value: &T) -> Result<String, CanonicalError> {
    let json = serde_json::to_value(value)?;
    let mut out = String::new();
    write(&json, &mut out)?;
    Ok(out)
}

/// Reads a value from canonical JSON, refusing JSON that isn't canonical, so a stored pack always
/// matches its fingerprint.
///
/// # Errors
///
/// Returns a [`CanonicalError`] if the JSON doesn't fit the type or isn't canonical.
pub fn from_str<T: Serialize + for<'de> Deserialize<'de>>(json: &str) -> Result<T, CanonicalError> {
    let value: T = serde_json::from_str(json)?;
    if to_string(&value)? == json {
        Ok(value)
    } else {
        Err(CanonicalError::NotCanonical)
    }
}

fn write(value: &Json, out: &mut String) -> Result<(), CanonicalError> {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => {
            if n.is_i64() || n.is_u64() {
                out.push_str(&n.to_string());
            } else {
                return Err(CanonicalError::Fraction(n.to_string()));
            }
        }
        Json::String(s) => out.push_str(&serde_json::to_string(s)?),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out)?;
            }
            out.push(']');
        }
        Json::Object(map) => {
            // Sorted here rather than relying on serde_json's map, whose order depends on a
            // feature another crate in the build could turn on.
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            out.push('{');
            for (i, (key, item)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key)?);
                out.push(':');
                write(item, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// The lower-case hex SHA-256 of some bytes.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        // Writing to a String can't fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// A compiled pack's fingerprint: `sha256:` and the hex SHA-256 of its canonical JSON.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Fingerprint(String);

/// A string that isn't a fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` isn't a fingerprint: expected `sha256:` and 64 lower-case hex digits")]
pub struct FingerprintError(String);

impl Fingerprint {
    /// The fingerprint of some canonical JSON.
    #[must_use]
    pub fn of(canonical_json: &str) -> Self {
        Self(format!("sha256:{}", sha256_hex(canonical_json.as_bytes())))
    }

    /// The fingerprint as a string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Fingerprint {
    type Error = FingerprintError;

    fn try_from(value: String) -> Result<Self, FingerprintError> {
        let valid = value.strip_prefix("sha256:").is_some_and(|hex| {
            hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if valid {
            Ok(Self(value))
        } else {
            Err(FingerprintError(value))
        }
    }
}

impl From<Fingerprint> for String {
    fn from(fingerprint: Fingerprint) -> Self {
        fingerprint.0
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;

    #[test]
    fn keys_are_sorted_and_whitespace_dropped() {
        let value = json!({"b": [1, {"z": true, "a": null}], "a": "x\"y"});
        assert_eq!(
            to_string(&value).unwrap(),
            r#"{"a":"x\"y","b":[1,{"a":null,"z":true}]}"#
        );
    }

    #[test]
    fn fractions_are_refused() {
        assert!(matches!(
            to_string(&json!({"a": 1.5})),
            Err(CanonicalError::Fraction(_))
        ));
    }

    #[test]
    fn only_canonical_json_is_read_back() {
        let map: BTreeMap<String, u32> = from_str(r#"{"a":1,"b":2}"#).unwrap();
        assert_eq!(map.len(), 2);
        assert!(matches!(
            from_str::<BTreeMap<String, u32>>(r#"{"a": 1, "b": 2}"#),
            Err(CanonicalError::NotCanonical)
        ));
    }

    #[test]
    fn fingerprints_are_sha256_of_the_bytes() {
        // The SHA-256 of the empty string.
        assert_eq!(
            Fingerprint::of("").as_str(),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(Fingerprint::try_from("sha256:abc".to_owned()).is_err());
        assert!(Fingerprint::try_from(Fingerprint::of("x").to_string()).is_ok());
    }
}
