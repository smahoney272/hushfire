//! Wording, as keys and details rather than sentences.
//!
//! A screen looks a [`Text`] up in the pack's wording, then the standard library's, in the
//! player's language. Both are Fluent files. The rules for turning details into Fluent arguments:
//!
//! - a seat becomes the name of whoever sits there;
//! - a number stays a number;
//! - true and false become `yes` and `no`;
//! - a name is worded by the message `<detail>-<name>`, so the detail `role` with the value
//!   `seer` is the message `role-seer`;
//! - a list becomes its items, each worded by these rules, joined as the language does it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{Name, SeatId};
use crate::value::Value;

/// A value as screens receive it. Numbers are at most 32 bits, so they're exact in JavaScript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Detail {
    /// Nothing.
    Nothing,
    /// True or false.
    YesNo(bool),
    /// A whole number.
    Number(i32),
    /// A name from the pack, such as a role or team.
    Name(Name),
    /// A seat.
    Seat(SeatId),
    /// Free text stored outside the log, by its identifier in decimal.
    FreeText(String),
    /// A list.
    List(Vec<Detail>),
    /// Named details.
    Map(BTreeMap<Name, Detail>),
}

impl From<&Value> for Detail {
    fn from(value: &Value) -> Self {
        match value {
            Value::Unit => Self::Nothing,
            Value::Bool(b) => Self::YesNo(*b),
            Value::Int(n) => Self::Number(clamp(*n)),
            Value::Name(name) => Self::Name(name.clone()),
            Value::Seat(seat) => Self::Seat(*seat),
            Value::Text(text) => Self::FreeText(text.0.to_string()),
            Value::List(items) => Self::List(items.iter().map(Self::from).collect()),
            Value::Map(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), Self::from(v)))
                    .collect(),
            ),
        }
    }
}

/// The nearest 32-bit number.
fn clamp(n: i64) -> i32 {
    i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX })
}

/// One piece of wording: which message, and its details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Text {
    /// The message's key.
    pub key: String,
    /// The key to use when nothing is written for `key`. Lets a pack word one case specially.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fallback: Option<String>,
    /// The message's details.
    pub details: BTreeMap<Name, Detail>,
}

impl Text {
    /// Wording with no details.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            fallback: None,
            details: BTreeMap::new(),
        }
    }

    /// Adds the key to use when nothing is written for the first one.
    #[must_use]
    pub fn or(mut self, fallback: impl Into<String>) -> Self {
        self.fallback = Some(fallback.into());
        self
    }

    /// Puts `prefix-` before the key.
    #[must_use]
    pub fn prefixed(mut self, prefix: &str) -> Self {
        self.key = format!("{prefix}-{}", self.key);
        self
    }

    /// Adds a detail.
    #[must_use]
    pub fn with(mut self, name: Name, value: &Value) -> Self {
        self.details.insert(name, value.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name;

    #[test]
    fn numbers_too_large_for_a_screen_stop_at_the_limit() {
        assert_eq!(
            Detail::from(&Value::Int(i64::MAX)),
            Detail::Number(i32::MAX)
        );
        assert_eq!(
            Detail::from(&Value::Int(i64::MIN)),
            Detail::Number(i32::MIN)
        );
        assert_eq!(Detail::from(&Value::Int(-3)), Detail::Number(-3));
    }

    #[test]
    fn text_is_sent_as_a_key_and_details() {
        let text = Text::new("told-role")
            .or("told-other")
            .with(name!("seat"), &Value::Seat(SeatId(2)));
        assert_eq!(
            serde_json::to_value(text).unwrap(),
            serde_json::json!({
                "key": "told-role",
                "fallback": "told-other",
                "details": { "seat": { "seat": 2 } },
            })
        );
    }
}
