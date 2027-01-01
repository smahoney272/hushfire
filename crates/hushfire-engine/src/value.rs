//! Values carried by facts, commands and events.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{FreeTextRef, Name, SeatId};

/// A value in a fact, a command's arguments or an event's data.
///
/// There is deliberately no string variant. Identifiers are [`Name`]s, and free text is only ever
/// a [`FreeTextRef`] to text stored outside the log, so names, account IDs and chat can't be put
/// in an event ([ADR 0014](../../../docs/adr/0014-seats-and-retention.md)). Maps are ordered, so
/// a value always serializes the same way.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Value {
    /// No value.
    Unit,
    /// True or false.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A pack-defined identifier, such as a role or team.
    Name(Name),
    /// A seat.
    Seat(SeatId),
    /// Free text stored outside the log.
    Text(FreeTextRef),
    /// An ordered list.
    List(Vec<Value>),
    /// A map with ordered keys.
    Map(BTreeMap<Name, Value>),
}

// Modules read their settings and command arguments through these, so each module doesn't write
// its own matches.
impl Value {
    /// The boolean, if this value is one.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The whole number, if this value is one.
    #[must_use]
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// The name, if this value is one.
    #[must_use]
    pub fn as_name(&self) -> Option<&Name> {
        match self {
            Self::Name(name) => Some(name),
            _ => None,
        }
    }

    /// The seat, if this value is one.
    #[must_use]
    pub fn as_seat(&self) -> Option<SeatId> {
        match self {
            Self::Seat(seat) => Some(*seat),
            _ => None,
        }
    }

    /// The free-text reference, if this value is one.
    #[must_use]
    pub fn as_text(&self) -> Option<FreeTextRef> {
        match self {
            Self::Text(text) => Some(*text),
            _ => None,
        }
    }

    /// The items, if this value is a list.
    #[must_use]
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    /// The entries, if this value is a map.
    #[must_use]
    pub fn as_map(&self) -> Option<&BTreeMap<Name, Value>> {
        match self {
            Self::Map(entries) => Some(entries),
            _ => None,
        }
    }

    /// The entry under `key`, if this value is a map that has one. Handy for module settings:
    /// `settings.get(&name!("rounds")).and_then(Value::as_int)`.
    #[must_use]
    pub fn get(&self, key: &Name) -> Option<&Value> {
        self.as_map()?.get(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name;

    #[test]
    fn each_accessor_answers_only_for_its_own_variant() {
        let seat = Value::Seat(SeatId(2));
        assert_eq!(seat.as_seat(), Some(SeatId(2)));
        assert_eq!(seat.as_int(), None);
        assert_eq!(Value::Int(3).as_int(), Some(3));
        assert_eq!(Value::Int(3).as_bool(), None);
        assert_eq!(Value::Bool(true).as_bool(), Some(true));
        assert_eq!(Value::Name(name!("a")).as_name(), Some(&name!("a")));
        assert_eq!(Value::Text(FreeTextRef(7)).as_text(), Some(FreeTextRef(7)));
        assert_eq!(
            Value::List(vec![Value::Unit]).as_list(),
            Some(&[Value::Unit][..])
        );
        assert_eq!(Value::Unit.as_list(), None);
        assert_eq!(Value::Unit.as_map(), None);
    }

    #[test]
    fn get_reads_a_map_entry_and_nothing_else() {
        let settings = Value::Map(BTreeMap::from([(name!("rounds"), Value::Int(2))]));
        assert_eq!(settings.get(&name!("rounds")), Some(&Value::Int(2)));
        assert_eq!(settings.get(&name!("missing")), None);
        assert_eq!(Value::Int(2).get(&name!("rounds")), None);
    }
}
