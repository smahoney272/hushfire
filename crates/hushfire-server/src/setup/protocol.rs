//! What the app and the server say to each other while an instance is set up.

use serde::{Deserialize, Serialize};

use crate::safety::{Preset, SafetySettings};

/// `GET /api/setup`: whether the instance is open, and how far whoever asks has got in opening it.
/// Anyone can ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SetupProgress {
    /// Whether it's open. Until it is, nobody can make a room, or an account without the code.
    pub open: bool,
    /// Whether this browser has given a code that works.
    pub code_given: bool,
    /// Whether they're signed in to an operator's account.
    pub operator: bool,
}

/// `POST /api/setup/code`.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct SetupCode {
    /// The code, as typed.
    pub code: String,
}

impl std::fmt::Debug for SetupCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetupCode(…)")
    }
}

/// `GET /api/setup/choices`: what the operator chooses between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SetupChoices {
    /// The version of the settings in force, to send back with the choice.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// The settings in force, from the instance file.
    pub now: SafetySettings,
    /// The presets to choose instead.
    pub presets: Vec<PresetChoice>,
}

/// A preset, and what choosing it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PresetChoice {
    /// Which.
    pub preset: Preset,
    /// Its settings.
    pub settings: SafetySettings,
    /// The settings it makes looser than those in force, by their names in [`SafetySettings`].
    #[cfg_attr(feature = "ts", ts(type = "Array<keyof SafetySettings>"))]
    pub loosens: Vec<&'static str>,
}

/// `POST /api/setup/finish`: opens the instance.
#[derive(Debug, Clone, Copy, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct FinishingSetup {
    /// The preset to use. The instance file's settings stay in force if it's left out.
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preset: Option<Preset>,
    /// The version of the settings they were looking at.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// Whether they've been shown what this loosens, and agreed.
    #[serde(default)]
    pub loosen: bool,
}

/// Why a step of setting up wasn't taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum SetupRefused {
    /// That isn't a code that works, or this browser hasn't given one.
    WrongCode,
    /// The connection has given too many wrong codes. Wait a while.
    TooMany,
    /// They aren't signed in.
    SignedOut,
    /// They aren't an operator.
    NotAllowed,
    /// The instance is already open.
    AlreadyOpen,
    /// The choice loosens the settings, and they haven't agreed to that.
    Loosens,
    /// The settings have changed since they were shown. Look again.
    Stale,
    /// The request didn't come from this instance's own page.
    WrongOrigin,
    /// Something went wrong on the server. Try again.
    Unavailable,
}

/// The body of a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SetupRefusal {
    /// Why.
    pub reason: SetupRefused,
}
