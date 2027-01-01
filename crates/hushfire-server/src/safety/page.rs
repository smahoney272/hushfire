//! What the public Safety settings page shows ([ADR 0051](../../../../docs/adr/0051-safety-settings-page.md)):
//! the instance's settings, Hushfire's defaults, and where the two differ. Anyone can read all of it.
//! Who changed a setting, and when, stays in the audit log.

use serde::Serialize;

use super::policy::Countries;
use super::safeguarding::Checklist;
use super::settings::SafetySettings;

/// `GET /api/safety`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SafetyPage {
    /// The settings in force on the instance.
    pub settings: SafetySettings,
    /// Hushfire's defaults.
    pub defaults: SafetySettings,
    /// Each setting that isn't the default.
    pub departures: Vec<Departure>,
    /// What the operator has filled in to look after young people.
    pub safeguarding: Checklist,
    /// What's stricter for the people from some countries, by its code.
    pub countries: Countries,
}

/// A setting that isn't Hushfire's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Departure {
    /// Which, by its name in [`SafetySettings`].
    #[cfg_attr(feature = "ts", ts(type = "keyof SafetySettings"))]
    pub setting: &'static str,
    /// Which way it differs.
    pub direction: Direction,
}

/// Which way a setting differs from the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    /// It allows nothing the default doesn't.
    Stricter,
    /// It allows something the default doesn't.
    Looser,
}

impl SafetyPage {
    /// The page for an instance with these settings and this checklist.
    ///
    /// # Errors
    ///
    /// Returns an error if a setting can't be written as JSON.
    pub fn of(
        settings: SafetySettings,
        safeguarding: Checklist,
        countries: Countries,
    ) -> Result<Self, serde_json::Error> {
        let defaults = SafetySettings::default();
        let departures = defaults
            .changes_to(&settings)?
            .into_iter()
            .map(|change| Departure {
                setting: change.setting,
                direction: if change.loosened {
                    Direction::Looser
                } else {
                    Direction::Stricter
                },
            })
            .collect();
        Ok(Self {
            settings,
            defaults,
            departures,
            safeguarding,
            countries,
        })
    }
}
