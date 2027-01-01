//! Reading a module's settings from the phase plan.
//!
//! Settings are a map of names to values, or `Unit` for all defaults. Unknown names are refused,
//! so a typo in a pack is caught instead of silently using a default. Each module's settings type
//! has a `parse` function that the pack compiler can call to report problems before a game starts.

use std::collections::BTreeMap;

use hushfire_engine::id::Name;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use thiserror::Error;

/// Something wrong with a module's settings.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SettingsError {
    /// The settings aren't a map.
    #[error("settings must be a map of names to values")]
    NotAMap,
    /// A setting this module doesn't have.
    #[error("{0} isn't a setting of this module")]
    Unknown(Name),
    /// A setting has the wrong kind of value.
    #[error("{key} must be {expected}")]
    Wrong {
        /// The setting.
        key: Name,
        /// What it must be, in words.
        expected: String,
    },
    /// A setting the module can't do without.
    #[error("{0} must be set")]
    Missing(Name),
    /// Two settings can't be used together.
    #[error("{0} and {1} can't be used together")]
    Conflict(Name, Name),
    /// A setting needs another that's missing.
    #[error("{0} needs {1} to be set too")]
    Needs(Name, Name),
}

/// The setting for how long a module waits for players before it goes on without them.
pub(crate) const SECONDS: Name = name!("seconds");

/// The longest timer, in seconds: 30 days, for slow games.
pub const MAX_SECONDS: u32 = hushfire_engine::timing::LONGEST;

static NO_SETTINGS: BTreeMap<Name, Value> = BTreeMap::new();

/// A module's settings, checked against the names it allows.
#[derive(Debug)]
pub(crate) struct Fields<'a>(&'a BTreeMap<Name, Value>);

impl<'a> Fields<'a> {
    /// Reads `settings`, refusing names not in `allowed`.
    pub(crate) fn new(settings: &'a Value, allowed: &[Name]) -> Result<Self, SettingsError> {
        let map = match settings {
            Value::Unit => &NO_SETTINGS,
            Value::Map(map) => map,
            _ => return Err(SettingsError::NotAMap),
        };
        if let Some(unknown) = map.keys().find(|k| !allowed.contains(k)) {
            return Err(SettingsError::Unknown(unknown.clone()));
        }
        Ok(Self(map))
    }

    /// The raw value of a setting, if it's given.
    pub(crate) fn get(&self, key: &Name) -> Option<&'a Value> {
        self.0.get(key)
    }

    /// A setting that is one of a fixed set of names.
    pub(crate) fn choice<T: Copy>(
        &self,
        key: &Name,
        options: &[(Name, T)],
        default: T,
    ) -> Result<T, SettingsError> {
        let Some(value) = self.get(key) else {
            return Ok(default);
        };
        value
            .as_name()
            .and_then(|n| options.iter().find(|(o, _)| o == n))
            .map(|(_, t)| *t)
            .ok_or_else(|| SettingsError::Wrong {
                key: key.clone(),
                expected: one_of(options.iter().map(|(o, _)| o.as_str())),
            })
    }

    /// A true-or-false setting.
    pub(crate) fn flag(&self, key: &Name, default: bool) -> Result<bool, SettingsError> {
        match self.get(key) {
            None => Ok(default),
            Some(v) => v.as_bool().ok_or_else(|| wrong(key, "true or false")),
        }
    }

    /// A whole-number setting from `min` to `max`.
    pub(crate) fn int(&self, key: &Name, min: u32, max: u32) -> Result<Option<u32>, SettingsError> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        value
            .as_int()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (min..=max).contains(n))
            .map(Some)
            .ok_or_else(|| wrong(key, &format!("a whole number from {min} to {max}")))
    }

    /// How long a timer runs, if it's given. Nothing there means that there's no timer, which is
    /// how a Narrator turns one off.
    pub(crate) fn seconds(&self) -> Result<Option<u32>, SettingsError> {
        if self.get(&SECONDS) == Some(&Value::Unit) {
            return Ok(None);
        }
        self.int(&SECONDS, 1, MAX_SECONDS)
    }

    /// A name setting.
    pub(crate) fn name(&self, key: &Name) -> Result<Option<Name>, SettingsError> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v
                .as_name()
                .cloned()
                .map(Some)
                .ok_or_else(|| wrong(key, "a name")),
        }
    }
}

/// A [`SettingsError::Wrong`].
pub(crate) fn wrong(key: &Name, expected: &str) -> SettingsError {
    SettingsError::Wrong {
        key: key.clone(),
        expected: expected.to_owned(),
    }
}

fn one_of<'s>(options: impl Iterator<Item = &'s str>) -> String {
    let names: Vec<&str> = options.collect();
    format!("one of {}", names.join(", "))
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;

    use super::*;

    const KEY: Name = name!("key");

    fn map(key: Name, value: Value) -> Value {
        Value::Map(BTreeMap::from([(key, value)]))
    }

    #[test]
    fn unit_means_every_default() {
        let fields = Fields::new(&Value::Unit, &[KEY]).unwrap();
        assert_eq!(fields.flag(&KEY, true), Ok(true));
        assert_eq!(fields.int(&KEY, 1, 5), Ok(None));
    }

    #[test]
    fn unknown_settings_are_refused_so_typos_are_caught() {
        let settings = map(name!("kye"), Value::Bool(true));
        assert_eq!(
            Fields::new(&settings, &[KEY]).unwrap_err(),
            SettingsError::Unknown(name!("kye"))
        );
    }

    #[test]
    fn anything_but_a_map_is_refused() {
        assert_eq!(
            Fields::new(&Value::Int(3), &[KEY]).unwrap_err(),
            SettingsError::NotAMap
        );
    }

    #[test]
    fn choices_list_the_allowed_names_when_wrong() {
        let settings = map(KEY, Value::Name(name!("maybe")));
        let fields = Fields::new(&settings, &[KEY]).unwrap();
        let err = fields
            .choice(&KEY, &[(name!("yes"), 1), (name!("no"), 2)], 0)
            .unwrap_err();
        assert_eq!(err.to_string(), "key must be one of yes, no");
    }

    #[test]
    fn whole_numbers_must_be_in_range() {
        let settings = map(KEY, Value::Int(0));
        let fields = Fields::new(&settings, &[KEY]).unwrap();
        assert_eq!(
            fields.int(&KEY, 1, 9).unwrap_err().to_string(),
            "key must be a whole number from 1 to 9"
        );
    }
}
