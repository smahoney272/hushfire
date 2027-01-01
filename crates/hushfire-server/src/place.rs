//! The rough place a connection comes from, shown beside each session in an account's settings
//! ([ADR 0026](../../../docs/adr/0026-accounts-and-sign-in.md)) so that someone can spot a session
//! that isn't theirs.
//!
//! The operator supplies a place database, an `.mmdb` file such as DB-IP's free "IP to City Lite"
//! or `MaxMind`'s `GeoLite2` City, and names it in `[server] place_database`. Without one, no
//! place is shown. Only the place's name is kept: never the address.
//!
//! It also says which country an account is probably in when it's made, for operators who have stricter settings for some
//! ([ADR 0175](../../../docs/adr/0175-stricter-settings-by-country.md)).

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::Path;

use maxminddb::Reader;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::safety::Country;

/// The longest place name kept.
pub const PLACE_MAX_CHARS: usize = 200;

/// Why the place database couldn't be used.
#[derive(Debug, thiserror::Error)]
#[error("the place database at {path} can't be read: {source}")]
pub struct PlacesError {
    /// The file named in the configuration.
    pub path: String,
    /// What went wrong.
    #[source]
    pub source: maxminddb::MaxMindDbError,
}

/// A database of where addresses are, read into memory once at startup.
pub struct Places {
    reader: Reader<Vec<u8>>,
}

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Places")
            .field("kind", &self.reader.metadata().database_type)
            .finish()
    }
}

/// What a record says, in the parts used here.
#[derive(Debug, Default, Deserialize)]
struct Record {
    #[serde(default)]
    city: Named,
    #[serde(default)]
    country: Named,
}

/// The same, where only the country's code matters.
#[derive(Debug, Default, Deserialize)]
struct CountryRecord {
    #[serde(default)]
    country: Coded,
}

#[derive(Debug, Default, Deserialize)]
struct Coded {
    #[serde(default)]
    iso_code: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Named {
    #[serde(default)]
    names: BTreeMap<String, String>,
}

impl Named {
    fn english(&self) -> Option<&str> {
        self.names
            .get("en")
            .map(String::as_str)
            .filter(|name| !name.trim().is_empty())
    }
}

impl Places {
    /// Reads the database at `path`.
    ///
    /// # Errors
    ///
    /// Fails if the file can't be read, or isn't a place database (`.mmdb`).
    pub fn open(path: &Path) -> Result<Self, PlacesError> {
        Reader::open_readfile(path)
            .map(|reader| Self { reader })
            .map_err(|source| PlacesError {
                path: path.display().to_string(),
                source,
            })
    }

    /// Reads a database already in memory.
    ///
    /// # Errors
    ///
    /// Fails if the bytes aren't a place database (`.mmdb`).
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, PlacesError> {
        Reader::from_source(bytes)
            .map(|reader| Self { reader })
            .map_err(|source| PlacesError {
                path: "(in memory)".to_owned(),
                source,
            })
    }

    /// Roughly where `address` is, in English: the town and country, such as "Leeds, United
    /// Kingdom", or the country alone if that's all the database knows. `None` if it knows
    /// nothing, as for a private or local address.
    #[must_use]
    pub fn find(&self, address: IpAddr) -> Option<String> {
        let record: Record = self.record(address)?;
        let place = match (record.city.english(), record.country.english()) {
            (Some(city), Some(country)) => format!("{city}, {country}"),
            (None, Some(country)) => country.to_owned(),
            (Some(city), None) => city.to_owned(),
            (None, None) => return None,
        };
        // As the database stores it, at most this long.
        (place.chars().count() <= PLACE_MAX_CHARS).then_some(place)
    }

    /// The country `address` is probably in, if the database knows.
    #[must_use]
    pub fn country(&self, address: IpAddr) -> Option<Country> {
        let record: CountryRecord = self.record(address)?;
        Country::parse(&record.country.iso_code?).ok()
    }

    fn record<T: DeserializeOwned>(&self, address: IpAddr) -> Option<T> {
        match self.reader.lookup(address).and_then(|found| found.decode()) {
            Ok(record) => record,
            Err(error) => {
                tracing::warn!(%error, "the place database couldn't be read for an address");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny database of made-up places, made by `fixtures/places/make.py`.
    fn places() -> Places {
        let bytes = include_bytes!("../fixtures/places/test-places.mmdb").to_vec();
        Places::from_bytes(bytes).unwrap()
    }

    fn find(address: &str) -> Option<String> {
        places().find(address.parse().unwrap())
    }

    #[test]
    fn a_place_is_its_town_and_country() {
        assert_eq!(
            find("81.2.69.160").as_deref(),
            Some("Leeds, United Kingdom")
        );
        assert_eq!(
            find("2a02:8000:1:2::5").as_deref(),
            Some("Leeds, United Kingdom")
        );
    }

    #[test]
    fn where_only_the_country_is_known_the_country_is_shown() {
        assert_eq!(find("89.160.20.112").as_deref(), Some("Sweden"));
    }

    #[test]
    fn a_country_is_its_code() {
        let country = |address: &str| places().country(address.parse().unwrap());
        assert_eq!(country("81.2.69.160"), Country::parse("GB").ok());
        assert_eq!(country("89.160.20.112"), Country::parse("SE").ok());
        assert_eq!(country("127.0.0.1"), None);
        assert_eq!(country("203.0.113.9"), None);
    }

    #[test]
    fn local_and_unknown_addresses_have_no_place() {
        assert_eq!(find("127.0.0.1"), None);
        assert_eq!(find("10.1.2.3"), None);
        assert_eq!(find("203.0.113.9"), None);
        assert_eq!(find("::1"), None);
    }

    #[test]
    fn a_file_that_isnt_a_place_database_is_refused() {
        assert!(Places::from_bytes(b"not a database".to_vec()).is_err());
        assert!(Places::open(Path::new("/nonexistent/places.mmdb")).is_err());
    }
}
