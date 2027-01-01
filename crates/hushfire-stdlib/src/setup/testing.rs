//! The made-up setup this module's tests use, shared with the integration tests. It isn't
//! content: the names are placeholders.

use hushfire_engine::id::Name;

use super::config::{RoleId, SetupConfig};

pub(crate) fn id(s: &str) -> RoleId {
    RoleId(Name::new(s).unwrap())
}

/// Seven village roles and two pack roles, with every kind of constraint, a seat rule, and
/// counts for 5 to 12 players.
pub(crate) fn config() -> SetupConfig {
    serde_json::from_str(include_str!("../../tests/fixtures/setup.json")).unwrap()
}
