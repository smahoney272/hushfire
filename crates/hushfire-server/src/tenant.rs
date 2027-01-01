//! Tenants: the brands an instance serves ([ADR 0027](../../../docs/adr/0027-tenancy.md)).
//!
//! Version 1 serves one tenant per deployment, named in the instance file (`[instance] tenant`,
//! default `main`). Everything is built for more: every table carries the tenant in its keys,
//! Postgres row-level security keeps each tenant's rows apart ([`crate::db::begin`]), every Valkey
//! key starts with it ([`TenantId::key`]), and code asks for a tenant's settings ([`Tenant`]),
//! never for "the settings".
//!
//! A tenant comes from the server's configuration, never from anything a client sends.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use serde::{Deserialize, Deserializer};

use crate::config::PublicConfig;

/// The longest tenant id, in characters.
pub const MAX_TENANT_ID: usize = 32;

/// A tenant's id: a short, stable name of lowercase letters, digits and single dashes, such as
/// `main`. It never appears in a URL or on screen, so renaming a brand never touches it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TenantId(String);

/// The text isn't a tenant id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{0}` is not a tenant id: use up to {MAX_TENANT_ID} lowercase letters, digits and single dashes"
)]
pub struct InvalidTenantId(String);

impl TenantId {
    /// The tenant of an instance that names none.
    #[must_use]
    pub fn main() -> Self {
        Self("main".to_owned())
    }

    /// As the database and logs hold it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A Valkey key, queue or channel name of this tenant's: `t:{tenant}:{rest}`. Every name in
    /// Valkey is made here, because Valkey has no guard of its own between tenants.
    #[must_use]
    pub fn key(&self, rest: &str) -> String {
        format!("t:{}:{rest}", self.0)
    }
}

impl Default for TenantId {
    fn default() -> Self {
        Self::main()
    }
}

impl fmt::Display for TenantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for TenantId {
    type Err = InvalidTenantId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let valid = (1..=MAX_TENANT_ID).contains(&s.len())
            && s.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            });
        valid
            .then(|| Self(s.to_owned()))
            .ok_or_else(|| InvalidTenantId(s.to_owned()))
    }
}

impl<'de> Deserialize<'de> for TenantId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// One tenant: its id and its settings. Version 1 has one, the deployment's own. Hosted
/// communities will choose one for each request, by the address it came to.
#[derive(Debug, Clone)]
pub struct Tenant {
    /// Which tenant it is.
    pub id: TenantId,
    /// What its users see: identity, links, theme, games and safety rules.
    pub settings: Arc<PublicConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_ids_are_short_lowercase_names() {
        for good in [
            "main",
            "a",
            "night-owls",
            "club-2",
            &"a".repeat(MAX_TENANT_ID),
        ] {
            assert_eq!(good.parse::<TenantId>().unwrap().as_str(), good);
        }
        let too_long = "a".repeat(MAX_TENANT_ID + 1);
        for bad in [
            "",
            "Main",
            "night owls",
            "-main",
            "main-",
            "a--b",
            "t:main",
            "é",
            "a_b",
            &too_long,
        ] {
            assert!(bad.parse::<TenantId>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn every_valkey_name_starts_with_the_tenant() {
        let owls: TenantId = "night-owls".parse().unwrap();
        assert_eq!(owls.key("room:abc"), "t:night-owls:room:abc");
        assert_eq!(TenantId::main().key("presence"), "t:main:presence");
        // An id never holds a colon, so one tenant's prefix is never the start of another's.
        let night: TenantId = "night".parse().unwrap();
        assert!(!owls.key("x").starts_with(&night.key("")));
    }

    #[test]
    fn a_tenant_id_is_checked_when_read_from_a_file() {
        #[derive(Debug, Deserialize)]
        struct File {
            tenant: TenantId,
        }
        let ok: File = toml::from_str("tenant = \"club-2\"").unwrap();
        assert_eq!(ok.tenant.as_str(), "club-2");
        assert!(toml::from_str::<File>("tenant = \"Club 2\"").is_err());
    }
}
