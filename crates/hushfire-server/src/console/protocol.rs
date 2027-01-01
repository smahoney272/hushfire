//! What the app and the server say to each other in the operator console.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use uuid::Uuid;

use crate::moderation::{Audited, Category, MeasureKind, Role};
use crate::room::Usage;
use crate::room::protocol::PersonId;
use crate::safety::safeguarding::{Checklist, VettedRow};
use crate::safety::{Countries, Country, Preset, SafetySettings, Tightening};
use crate::spaces::SpaceRole;

/// `GET /api/console`: how the instance is doing. Only totals: never who's here, or where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Dashboard {
    /// Which version the server is.
    pub version: &'static str,
    /// Whether Valkey answers. If the database didn't, there'd be no dashboard.
    pub valkey: bool,
    /// Whether the SMTP server answers and lets the instance in, or nothing if it has none.
    pub mail: Option<bool>,
    /// How much it's being used.
    pub usage: Usage,
    /// Urgent reports nobody has claimed.
    pub urgent: Waiting,
    /// Other reports nobody has claimed.
    pub reports: Waiting,
    /// How many cases someone has claimed and not closed.
    pub claimed: usize,
    /// Appeals nobody has decided.
    pub appeals: Waiting,
    /// How many spaces have no owner.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ownerless: i64,
    /// How many packs spaces have asked to have offered to everyone.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub packs: i64,
}

/// How many of something are waiting, and for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Waiting {
    /// How many.
    pub waiting: usize,
    /// How many should have been dealt with by now.
    pub late: usize,
    /// When the oldest came in, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub oldest: Option<i64>,
}

/// `GET /api/console/safety`: the safety settings, to change them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ConsoleSafety {
    /// Their version, to send back with a change.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// Whether they're still the instance file's. Once one is changed here, the file has no say.
    pub from_file: bool,
    /// The settings in force.
    pub settings: SafetySettings,
    /// Places to start from.
    pub presets: Vec<PresetSettings>,
}

/// A preset and its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PresetSettings {
    /// Which.
    pub preset: Preset,
    /// Its settings.
    pub settings: SafetySettings,
}

/// `POST /api/console/safety`: changes the settings.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ChangingSafety {
    /// The version they were looking at.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// Every setting, changed or not. Read by [`whole`], which refuses to guess one that's missing.
    #[cfg_attr(feature = "ts", ts(as = "SafetySettings"))]
    pub settings: Map<String, Value>,
    /// Whether they've been shown what this loosens, and agreed.
    #[serde(default)]
    pub loosen: bool,
}

/// `GET /api/console/countries`: the countries whose people have stricter settings, to change them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ConsoleCountries {
    /// Their version, to send back with a change.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// Whether the instance can tell which country a new account is in. Without a place database it can't, and only
    /// people who say where they are have one.
    pub looks_up: bool,
    /// The settings everyone else has.
    pub settings: SafetySettings,
    /// What's stricter in each country, by its code.
    pub countries: Countries,
}

/// `POST /api/console/countries`: changes what's stricter in one country.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ChangingCountry {
    /// The version they were looking at.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub version: i64,
    /// Which country, by its ISO 3166-1 alpha-2 code.
    pub country: Country,
    /// Everything that's stricter there. With nothing, it has the instance's settings.
    pub settings: Tightening,
    /// Whether they've been shown what this loosens, and agreed.
    #[serde(default)]
    pub loosen: bool,
}

/// `POST /api/console/words`: changes the words moderators can start a statement of reasons from.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ChangingWords {
    /// The language they're in, as the app calls it.
    pub language: String,
    /// What's done, or nothing for anything done under the rule.
    pub kind: Option<MeasureKind>,
    /// The rule it's done under.
    pub rule: Category,
    /// The words, or nothing to go back to the app's own.
    pub words: Option<String>,
}

/// Reads settings that name every setting and no others. [`SafetySettings`] itself fills in
/// Hushfire's default for a missing one, which would let an app from before a setting existed undo
/// what an operator chose for it.
#[must_use]
pub fn whole(settings: Map<String, Value>) -> Option<SafetySettings> {
    let known = serde_json::to_value(SafetySettings::default()).ok()?;
    let known = known.as_object()?;
    if known.len() != settings.len() || !known.keys().all(|name| settings.contains_key(name)) {
        return None;
    }
    serde_json::from_value(Value::Object(settings)).ok()
}

/// `GET /api/console/safeguarding`: what teens-only spaces need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ConsoleSafeguarding {
    /// What's filled in, which the Safety settings page shows too.
    pub checklist: Checklist,
    /// Whether that's enough to offer them.
    pub ready: bool,
    /// Whether the instance offers them now.
    pub offered: bool,
    /// The adults recorded as checked.
    pub vetted: Vec<VettedRow>,
}

/// `POST /api/console/safeguarding`: the whole checklist.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct FillingIn {
    /// The safeguarding lead and how to reach them, or nothing.
    pub lead: String,
    /// Within how many hours someone looks at an urgent report.
    pub response_hours: Option<u16>,
    /// Whether to go without the rest.
    pub waived: bool,
    /// Whether they've been told what waiving it means, and agreed.
    #[serde(default)]
    pub agreed: bool,
}

/// `POST /api/console/vetted`: records that someone was checked.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Vetting {
    /// Their email address or their account's id.
    pub who: String,
    /// When it was done, such as `2026-12-24`, or nothing if it no longer counts.
    pub checked_on: Option<String>,
}

/// A game the instance has, and whether people can start it. `GET /api/console/games` lists
/// them all, and `POST` sends the ones to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct GameOffer {
    /// Its id in the games' catalog, such as `werewolf`.
    pub game: String,
    /// Whether people can start it.
    pub offered: bool,
}

/// Someone in the instance's team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TeamRow {
    /// Their account.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub account: Uuid,
    /// Their role.
    pub role: Role,
    /// An email address to know them by, if they have one.
    pub address: Option<String>,
}

/// A role the console can give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum TeamRole {
    /// Handles reports.
    Moderator,
    /// Reads the audit log, and changes nothing.
    Auditor,
}

impl From<TeamRole> for Role {
    fn from(role: TeamRole) -> Self {
        match role {
            TeamRole::Moderator => Self::Moderator,
            TeamRole::Auditor => Self::Auditor,
        }
    }
}

/// `POST /api/console/team`: a change to the team.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Appointing {
    /// Their account's id or email address.
    pub who: String,
    /// Their role from now on. `None` takes them out of the team.
    pub role: Option<TeamRole>,
}

/// `GET /api/console/publishers`: someone whose packs don't wait for an operator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PublisherRow {
    /// Their account.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub account: Uuid,
    /// An email address to know them by, if they have one.
    pub address: Option<String>,
}

/// `POST /api/console/publishers`: trusts someone's packs, or stops.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Trusting {
    /// Their account's id or email address.
    pub who: String,
    /// Whether they're trusted from now on.
    pub trusted: bool,
}

/// `GET /api/console/log`: part of the audit log, latest first.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LogPage {
    /// The entries.
    pub entries: Vec<LogEntry>,
    /// What to ask for entries before, if there are any.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub earlier: Option<i64>,
}

/// `GET /api/spaces/{space}/log` or `GET /api/groups/{group}/log`: part of a space's or a group's part of the
/// audit log, latest first.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlaceLog {
    /// What the space or group is called.
    pub name: String,
    /// Whether it's a group.
    pub group: bool,
    /// The entries.
    pub page: LogPage,
}

/// One entry.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LogEntry {
    /// Its number.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub number: i64,
    /// When, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// What it says. `None` if it's about a case the reader is part of.
    pub says: Option<LogSays>,
}

/// What an entry says.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LogSays {
    /// What was done.
    pub action: Audited,
    /// What the group it was done in is called, in a space's part of the log, if it's still there.
    pub group: Option<String>,
    /// Who did it. `None` for the server itself.
    pub by: Option<LogPerson>,
    /// To whom.
    pub target: Option<LogPerson>,
    /// To what, such as a setting's name.
    pub thing: Option<String>,
    /// How it was.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub before: Option<Value>,
    /// How it became.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub after: Option<Value>,
    /// Why.
    pub reason: Option<String>,
    /// The case it was part of.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub report: Option<Uuid>,
}

/// Someone in an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LogPerson {
    /// Their account, unless they were a guest.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub account: Option<Uuid>,
    /// Their email address, if they're in the team now.
    pub address: Option<String>,
    /// What they're called in the space, in a space's part of the log, if they're still in it.
    pub name: Option<String>,
    /// Their number in the room they were a guest in.
    pub guest: Option<PersonId>,
    /// The role they did it in.
    pub role: Option<Role>,
}

/// `GET /api/console/spaces`: a space with no owner, because every one deleted their account, is banned or isn't vetted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OwnerlessSpace {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// How many people are in it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub members: i64,
    /// Whether it has an owner, who's banned.
    pub owner_banned: bool,
    /// Whether it's a teens-only space whose owner may no longer run one.
    pub owner_not_vetted: bool,
    /// Who could own it, those who can do the most there first.
    pub candidates: Vec<CandidateView>,
}

/// Someone who could own a space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CandidateView {
    /// Which member they are.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
    /// What they're called there.
    pub name: String,
    /// The most they can do there now, if they have a role.
    pub role: Option<SpaceRole>,
}

/// `POST /api/console/spaces/{space}/owner`: who owns it from now on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct GivingOwner {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
}

/// `POST /api/console/announcement`: what to tell everyone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Announcing {
    /// What to say, or nothing, to remove what's there.
    pub words: Option<String>,
    /// How many hours to say it for, or until it's removed.
    pub hours: Option<u16>,
}

/// `POST /api/console/restart`: when the operator will restart the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct PlanningRestart {
    /// In how many minutes, or none, to call it off.
    pub minutes: Option<u16>,
}

/// Why the console wouldn't do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ConsoleRefused {
    /// They aren't signed in.
    SignedOut,
    /// They aren't an operator.
    NotAllowed,
    /// The change loosens settings, and they haven't agreed to that.
    Loosens,
    /// Someone else has changed the settings since they were shown.
    Stale,
    /// The settings sent aren't the ones this server has. The app needs reloading.
    OutOfDate,
    /// Rooms couldn't be for anyone.
    NoAudience,
    /// Nobody here has that account or email address.
    NoAccount,
    /// Making, changing or removing an operator takes the server's `team` command.
    OperatorByCommand,
    /// A moderator has to be 18 or over.
    #[serde(rename = "under-18")]
    Under18,
    /// The space has an owner.
    HasOwner,
    /// They aren't in the space, are banned, or are under 18.
    CantOwn,
    /// The file isn't the pack that was checked, or something has changed since.
    PackChanged,
    /// The file is larger than a pack can be.
    PackTooLarge,
    /// Whoever asked is told why not, and nothing was said, or too much.
    NoReason,
    /// There'd be no game to play.
    NoGames,
    /// An announcement has to say something.
    NoWords,
    /// It's longer than an announcement can be.
    TooLong,
    /// The safeguarding checklist isn't done, so teens only can't be offered.
    TeensOnly,
    /// Only an instance that waived the checklist can do without vetting.
    UnvettedStaff,
    /// Teens-only spaces are on, and depend on what this would change.
    ChecklistInUse,
    /// That's no number of hours to answer an urgent report in.
    BadHours,
    /// That's no date a check could have been done.
    BadDate,
    /// Mixed rooms, on an instance for adults.
    MixedAdults,
    /// The request didn't come from this instance's own page.
    WrongOrigin,
    /// Something went wrong on the server. Try again.
    Unavailable,
}

/// The body of a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ConsoleRefusal {
    /// Why.
    pub reason: ConsoleRefused,
    /// What the change loosens, by name in [`SafetySettings`], if that's why.
    #[cfg_attr(feature = "ts", ts(type = "Array<keyof SafetySettings>"))]
    pub loosens: Vec<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(settings: SafetySettings) -> Map<String, Value> {
        serde_json::to_value(settings)
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn only_every_setting_and_no_others_is_whole() {
        let strict = Preset::StrictForMinors.settings();
        assert_eq!(whole(map(strict)), Some(strict));
        for name in map(strict).keys() {
            let mut missing = map(strict);
            missing.remove(name);
            assert_eq!(whole(missing.clone()), None, "{name}");
            missing.insert("another".to_owned(), Value::Null);
            assert_eq!(whole(missing), None, "{name}");
        }
        let mut young = map(strict);
        young.insert("minimum_age".to_owned(), 9.into());
        assert_eq!(whole(young), None);
    }
}
