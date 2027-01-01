//! The night order's settings, as a phase plan gives them.
//!
//! Settings are pack data, so they're checked when a pack is installed with
//! [`NightSettings::parse`]. In a phase plan they look like this (shown as YAML):
//!
//! ```yaml
//! style: ordered        # or simultaneous; default ordered
//! planning: true        # open each night with a planning slot; default false
//! deaths: checked       # told (default), checked by the Narrator first, or by-hand
//! reveal: role          # a seat fact announced with each death in the night; default nothing
//! pad: true             # wake idle seats too, so every phone sees the same prompts; default true
//! narrator-choices: ask # the Narrator makes abilities' choices for the Narrator; default defaults
//! seconds: 45           # how long each slot stays open; default until the Narrator closes it
//! parallel: true       # steps that can't affect each other's choices share a slot; default false
//! least-seconds: 120   # the shortest a night can be; default as short as its slots
//! rules: [fever-gift]   # the game's own abilities it runs as the last slot closes; default none
//! steps:
//!   - role: protector
//!     nights: later     # every (default), first or later
//!   - role: werewolf
//!     acts: together    # each (default) or together
//!     default: random   # none (default) or random, when nobody chooses
//!   - role: seer
//!     with-previous: true   # wake in the same slot as the step before
//!     release: dawn         # slot-end (default when ordered) or dawn (default when simultaneous)
//!     priority: 2           # lower resolves first within a slot; default 0
//!     killed-earlier: acts  # acts (default) or stops, for a seat killed earlier the same night
//!     borrowed: here        # here (default) or with-holder: where borrowed copies wake
//!     borrowers: alone      # alone (default) or join, for a step taken together
//!     doubles: one-choice   # one-choice (default) or each-choice, for an ability held twice
//!     newcomers: wake       # wake (default) or skip, for a first-night step
//! ```
//!
//! # The Narrator's choices
//!
//! An ability can leave choices to the Narrator: which true answer to give, a false one when the
//! ability is malfunctioning, whether a "might" happens. With `narrator-choices: ask`, a slot
//! that reaches such a choice waits for the Narrator's `decide` before it closes. With the
//! default, `defaults`, each uses its default, so a game without a Narrator never waits.
//!
//! # Timed slots
//!
//! With `seconds`, [`NIGHT_TIMER`](super::NIGHT_TIMER) closes each slot by itself, once every slot has
//! been open as long as any other: nothing about who woke or how fast they chose shows. A seat that
//! hasn't chosen by then takes its step's `default`. The Narrator can still close a slot sooner, and
//! a planning slot is theirs to close.
//!
//! # The least length of a night
//!
//! However careful the slots are, a Narrator with a hard decision takes longer over it, and the
//! table can tell. With `least-seconds`, [`NIGHT_LEAST`](super::NIGHT_LEAST) runs from nightfall,
//! planning included, and the last slot stays open until it runs out. Only the Narrator can tell
//! that the night is ready to end, and they can end it at once by closing the slot again. Anything
//! they have to decide is asked before the wait, not after it. A night with no slots, which
//! everyone can work out, ends at once.
//!
//! An ability in a timed night can't ask another player something, such as for their consent. The
//! slot would have to stay open longer for them, and everyone would see that.
//!
//! # The game's own rules
//!
//! `rules` lists game abilities, each an `act` ability for this phase, that the night runs as the
//! game's own turn when its last slot closes, after that slot's steps ([ADR 0032]). Nobody
//! wakes for them, so the night looks the same whether or not they do anything. What they'd ask
//! a holder, they ask the Narrator, and the slot waits for the answer as it does for any of the
//! Narrator's choices. What they tell players is released at dawn. A night with no slots runs
//! none of them; a rule that's still due runs on the next night that has slots.
//!
//! [ADR 0032]: ../../../../docs/adr/0032-the-night-runs-the-games-rules.md
//!
//! # Seats killed earlier the same night
//!
//! A seat killed tonight still wakes and chooses, because its death isn't public yet. By default
//! its step also runs as usual. Missing the result it expected would tell it that it's dead.
//!
//! With `killed-earlier: stops`, its step does nothing. That suits games where dead players keep
//! talking, so shouldn't learn anything more. The missing result does tell the seat, and with
//! `release: slot-end` it tells them while the night is still going. Pair it with `release: dawn`,
//! when deaths are announced anyway, unless that's what you want.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use hushfire_engine::id::{Fact, Name};
use hushfire_engine::name;
use hushfire_engine::screen::view::DeathNews;
use hushfire_engine::value::Value;

use super::order::read_news;
use crate::day::settings::{MAX_SECONDS, SECONDS};

/// How the night's steps share slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    /// One step per slot, in the pack's order. Each resolves before the next wakes, unless a step
    /// asks to wake with the one before it.
    Ordered,
    /// Every step wakes in one slot, and priority tiers resolve the choices together.
    Simultaneous,
}

/// Which nights a step runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Nights {
    /// Every night.
    Every,
    /// The first night only.
    First,
    /// Every night but the first.
    Later,
}

impl Nights {
    /// Whether a step with this setting runs on night `night`, counting from 1.
    #[must_use]
    pub fn includes(self, night: u32) -> bool {
        match self {
            Self::Every => true,
            Self::First => night == 1,
            Self::Later => night > 1,
        }
    }
}

/// Whether the seats woken for a step choose one by one or as a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Acts {
    /// Each seat makes its own choice, resolved in seat order.
    Each,
    /// The group makes one choice, and any member can change it. Members see each other.
    Together,
}

/// When a step's results reach the players they're for
/// ([ADR 0013](../../../../docs/adr/0013-release-points.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Release {
    /// When the step's slot closes.
    SlotEnd,
    /// When the night ends.
    Dawn,
}

/// What happens when nobody chooses for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fallback {
    /// No action.
    None,
    /// A seat chosen by the seeded random source, other than the acting seats.
    Random,
}

/// Whether a step runs for a seat killed earlier the same night.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KilledEarlier {
    /// It runs as usual, so nothing hints at the death.
    Acts,
    /// It does nothing. A group's step still runs for its living members.
    Stops,
}

/// Where a borrowed copy of a step's abilities wakes: one a seat holds on top of its role, because
/// it was granted, copied or taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Borrowed {
    /// In this step, where the role it belongs to wakes.
    Here,
    /// In the holder's own role's step, as another turn. In this step if the holder's role has
    /// none tonight.
    WithHolder,
}

/// Whether a borrower wakes with the group, in a step taken together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Borrowers {
    /// It wakes alone and chooses for itself. Neither it nor the group learns of the other.
    Alone,
    /// It joins the group and shares its choice, and they see each other.
    Join,
}

/// How a seat that holds an ability more than once chooses for it, when the ability's copies
/// each run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Doubles {
    /// It chooses once, and the ability runs once for each copy.
    OneChoice,
    /// It has a turn, and chooses, for each copy.
    EachChoice,
}

/// Whether a first-night step wakes seats owed a first night as its role on later nights: those
/// that gained it mid-game with `on-enter: night`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Newcomers {
    /// They wake for it. The step keeps a slot on later nights if the pack can make a seat its
    /// role mid-game.
    Wake,
    /// They don't. The step runs on the first night only.
    Skip,
}

/// Who makes the choices abilities leave to the Narrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NarratorChoices {
    /// Each uses its default.
    Defaults,
    /// The Narrator is asked, and the slot waits.
    Ask,
}

/// One step of the night order: a role on the role list that wakes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepSpec {
    /// The role that wakes.
    pub role: Name,
    /// Which nights it runs on.
    pub nights: Nights,
    /// Whether its seats choose one by one or together.
    pub acts: Acts,
    /// Its tier within a slot. Lower resolves first; ties go to the pack's order.
    pub priority: i64,
    /// When its results are released.
    pub release: Release,
    /// Whether it wakes in the same slot as the step before. Ordered nights only.
    pub with_previous: bool,
    /// What happens when nobody chooses.
    pub fallback: Fallback,
    /// Whether it runs for a seat killed earlier the same night.
    pub killed_earlier: KilledEarlier,
    /// Where borrowed copies of its abilities wake.
    pub borrowed: Borrowed,
    /// Whether borrowers join its group, when its seats act together.
    pub borrowers: Borrowers,
    /// How a seat holding its ability twice chooses.
    pub doubles: Doubles,
    /// Whether seats owed a first night as its role wake for it on later nights.
    pub newcomers: Newcomers,
}

/// The night order's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightSettings {
    /// How steps share slots.
    pub style: Style,
    /// Whether each night opens with a planning slot for the Narrator.
    pub planning: bool,
    /// How everyone learns who died in the night.
    pub deaths: DeathNews,
    /// Whether seats with nothing to do in a slot are woken too, so every seat's night has the
    /// same shape.
    pub pad: bool,
    /// A seat fact announced with each death in the night.
    pub reveal: Option<Fact>,
    /// Who makes the choices abilities leave to the Narrator.
    pub narrator: NarratorChoices,
    /// The steps, in the pack's order.
    pub steps: Vec<StepSpec>,
    /// The game's own abilities the night runs as its last slot closes, in order.
    pub rules: Vec<Name>,
    /// How many seconds each slot stays open, or `None` for until it's closed.
    pub seconds: Option<u32>,
    /// The shortest a night can be, in seconds.
    pub least_seconds: Option<u32>,
    /// Whether steps that can't affect each other's choices choose at the same time.
    pub parallel: bool,
}

/// Something wrong with the night order's settings.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SettingsError {
    /// The settings aren't a map.
    #[error("the night order's settings must be a map")]
    NotAMap,
    /// A setting has the wrong kind of value.
    #[error("setting {0} has the wrong kind of value")]
    WrongKind(Name),
    /// A setting names an option that doesn't exist.
    #[error("setting {key} can't be {value}")]
    UnknownOption {
        /// The setting.
        key: Name,
        /// The option given.
        value: Name,
    },
    /// A setting isn't one the night order has.
    #[error("the night order has no setting {0}")]
    UnknownSetting(Name),
    /// A step has no role.
    #[error("step {0} has no role")]
    MissingRole(usize),
    /// A timer is too short or too long.
    #[error("setting {0} must be a whole number from 1 to {MAX_SECONDS}")]
    Seconds(Name),
}

const STYLE: Name = name!("style");
const PLANNING: Name = name!("planning");
const DEATHS: Name = name!("deaths");
const PAD: Name = name!("pad");
const REVEAL: Name = name!("reveal");
const KILLED_EARLIER: Name = name!("killed-earlier");
const STEPS: Name = name!("steps");
const RULES: Name = name!("rules");
const LEAST_SECONDS: Name = name!("least-seconds");
const PARALLEL: Name = name!("parallel");
const NARRATOR: Name = name!("narrator-choices");
const ROLE: Name = name!("role");
const NIGHTS: Name = name!("nights");
const ACTS: Name = name!("acts");
const PRIORITY: Name = name!("priority");
const RELEASE: Name = name!("release");
const WITH_PREVIOUS: Name = name!("with-previous");
const DEFAULT: Name = name!("default");
const BORROWED: Name = name!("borrowed");
const BORROWERS: Name = name!("borrowers");
const DOUBLES: Name = name!("doubles");
const NEWCOMERS: Name = name!("newcomers");

impl NightSettings {
    /// Reads the settings from a phase plan. `Value::Unit` means every default and no steps.
    ///
    /// # Errors
    ///
    /// Returns the first [`SettingsError`] found.
    pub fn parse(value: &Value) -> Result<Self, SettingsError> {
        let empty = std::collections::BTreeMap::new();
        let map = match value {
            Value::Unit => &empty,
            Value::Map(map) => map,
            _ => return Err(SettingsError::NotAMap),
        };
        if let Some(key) = map.keys().find(|k| {
            ![
                &STYLE,
                &PLANNING,
                &DEATHS,
                &PAD,
                &REVEAL,
                &NARRATOR,
                &STEPS,
                &RULES,
                &SECONDS,
                &LEAST_SECONDS,
                &PARALLEL,
            ]
            .contains(k)
        }) {
            return Err(SettingsError::UnknownSetting(key.clone()));
        }
        let style = option(map.get(&STYLE), &STYLE, Style::Ordered, |n| {
            match n.as_str() {
                "ordered" => Some(Style::Ordered),
                "simultaneous" => Some(Style::Simultaneous),
                _ => None,
            }
        })?;
        let planning = flag(map.get(&PLANNING), &PLANNING, false)?;
        let deaths = option(map.get(&DEATHS), &DEATHS, DeathNews::Told, read_news)?;
        let pad = flag(map.get(&PAD), &PAD, true)?;
        let parallel = flag(map.get(&PARALLEL), &PARALLEL, false)?;
        let reveal = map
            .get(&REVEAL)
            .map(|v| v.as_name().cloned().ok_or(SettingsError::WrongKind(REVEAL)))
            .transpose()?
            .map(Fact);
        let narrator = option(
            map.get(&NARRATOR),
            &NARRATOR,
            NarratorChoices::Defaults,
            |n| match n.as_str() {
                "defaults" => Some(NarratorChoices::Defaults),
                "ask" => Some(NarratorChoices::Ask),
                _ => None,
            },
        )?;
        let steps = match map.get(&STEPS) {
            None => Vec::new(),
            Some(v) => v
                .as_list()
                .ok_or(SettingsError::WrongKind(STEPS))?
                .iter()
                .enumerate()
                .map(|(i, step)| parse_step(i, step, style))
                .collect::<Result<_, _>>()?,
        };
        let rules = match map.get(&RULES) {
            None => Vec::new(),
            Some(v) => v
                .as_list()
                .ok_or(SettingsError::WrongKind(RULES))?
                .iter()
                .map(|rule| {
                    rule.as_name()
                        .cloned()
                        .ok_or(SettingsError::WrongKind(RULES))
                })
                .collect::<Result<_, _>>()?,
        };
        let seconds = length(map.get(&SECONDS), SECONDS)?;
        let least_seconds = length(map.get(&LEAST_SECONDS), LEAST_SECONDS)?;
        Ok(Self {
            style,
            planning,
            deaths,
            pad,
            reveal,
            narrator,
            steps,
            rules,
            seconds,
            least_seconds,
            parallel,
        })
    }
}

fn length(value: Option<&Value>, setting: Name) -> Result<Option<u32>, SettingsError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let seconds = value.as_int().and_then(|n| u32::try_from(n).ok());
    let seconds = seconds.filter(|n| (1..=MAX_SECONDS).contains(n));
    seconds.map(Some).ok_or(SettingsError::Seconds(setting))
}

fn parse_step(index: usize, value: &Value, style: Style) -> Result<StepSpec, SettingsError> {
    let map = value.as_map().ok_or(SettingsError::WrongKind(STEPS))?;
    if let Some(key) = map.keys().find(|k| {
        ![
            &ROLE,
            &NIGHTS,
            &ACTS,
            &PRIORITY,
            &RELEASE,
            &WITH_PREVIOUS,
            &DEFAULT,
            &KILLED_EARLIER,
            &BORROWED,
            &BORROWERS,
            &DOUBLES,
            &NEWCOMERS,
        ]
        .contains(k)
    }) {
        return Err(SettingsError::UnknownSetting(key.clone()));
    }
    let role = match map.get(&ROLE) {
        None => return Err(SettingsError::MissingRole(index)),
        Some(v) => v.as_name().cloned().ok_or(SettingsError::WrongKind(ROLE))?,
    };
    let nights = option(map.get(&NIGHTS), &NIGHTS, Nights::Every, |n| {
        match n.as_str() {
            "every" => Some(Nights::Every),
            "first" => Some(Nights::First),
            "later" => Some(Nights::Later),
            _ => None,
        }
    })?;
    let acts = option(map.get(&ACTS), &ACTS, Acts::Each, |n| match n.as_str() {
        "each" => Some(Acts::Each),
        "together" => Some(Acts::Together),
        _ => None,
    })?;
    let priority = match map.get(&PRIORITY) {
        None => 0,
        Some(v) => v.as_int().ok_or(SettingsError::WrongKind(PRIORITY))?,
    };
    let default_release = match style {
        Style::Ordered => Release::SlotEnd,
        Style::Simultaneous => Release::Dawn,
    };
    let release = option(map.get(&RELEASE), &RELEASE, default_release, |n| {
        match n.as_str() {
            "slot-end" => Some(Release::SlotEnd),
            "dawn" => Some(Release::Dawn),
            _ => None,
        }
    })?;
    let with_previous = flag(map.get(&WITH_PREVIOUS), &WITH_PREVIOUS, false)?;
    let fallback = option(map.get(&DEFAULT), &DEFAULT, Fallback::None, |n| {
        match n.as_str() {
            "none" => Some(Fallback::None),
            "random" => Some(Fallback::Random),
            _ => None,
        }
    })?;
    let killed_earlier = option(
        map.get(&KILLED_EARLIER),
        &KILLED_EARLIER,
        KilledEarlier::Acts,
        |n| match n.as_str() {
            "acts" => Some(KilledEarlier::Acts),
            "stops" => Some(KilledEarlier::Stops),
            _ => None,
        },
    )?;
    let borrowing = parse_borrowing(map)?;
    Ok(StepSpec {
        role,
        nights,
        acts,
        priority,
        release,
        with_previous,
        fallback,
        killed_earlier,
        borrowed: borrowing.0,
        borrowers: borrowing.1,
        doubles: borrowing.2,
        newcomers: borrowing.3,
    })
}

/// A step's settings for borrowed abilities and newcomers.
fn parse_borrowing(
    map: &std::collections::BTreeMap<Name, Value>,
) -> Result<(Borrowed, Borrowers, Doubles, Newcomers), SettingsError> {
    let borrowed = named(
        map,
        &BORROWED,
        &[
            ("here", Borrowed::Here),
            ("with-holder", Borrowed::WithHolder),
        ],
    )?;
    let borrowers = named(
        map,
        &BORROWERS,
        &[("alone", Borrowers::Alone), ("join", Borrowers::Join)],
    )?;
    let doubles = named(
        map,
        &DOUBLES,
        &[
            ("one-choice", Doubles::OneChoice),
            ("each-choice", Doubles::EachChoice),
        ],
    )?;
    let newcomers = named(
        map,
        &NEWCOMERS,
        &[("wake", Newcomers::Wake), ("skip", Newcomers::Skip)],
    )?;
    Ok((borrowed, borrowers, doubles, newcomers))
}

/// A setting that names one of `options`, the first being the default.
fn named<T: Copy>(
    map: &std::collections::BTreeMap<Name, Value>,
    key: &Name,
    options: &[(&str, T)],
) -> Result<T, SettingsError> {
    let default = options.first().map(|(_, value)| *value);
    let default = default.ok_or_else(|| SettingsError::WrongKind(key.clone()))?;
    option(map.get(key), key, default, |n| {
        let found = options.iter().find(|(name, _)| *name == n.as_str());
        found.map(|(_, value)| *value)
    })
}

fn flag(value: Option<&Value>, key: &Name, default: bool) -> Result<bool, SettingsError> {
    value.map_or(Ok(default), |v| {
        v.as_bool()
            .ok_or_else(|| SettingsError::WrongKind(key.clone()))
    })
}

fn option<T>(
    value: Option<&Value>,
    key: &Name,
    default: T,
    read: impl Fn(&Name) -> Option<T>,
) -> Result<T, SettingsError> {
    let Some(value) = value else {
        return Ok(default);
    };
    let name = value
        .as_name()
        .ok_or_else(|| SettingsError::WrongKind(key.clone()))?;
    read(name).ok_or_else(|| SettingsError::UnknownOption {
        key: key.clone(),
        value: name.clone(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn map(entries: Vec<(Name, Value)>) -> Value {
        Value::Map(entries.into_iter().collect::<BTreeMap<_, _>>())
    }

    #[test]
    fn unit_settings_mean_every_default() {
        let s = NightSettings::parse(&Value::Unit).unwrap();
        assert_eq!(s.style, Style::Ordered);
        assert!(!s.planning);
        assert!(s.pad);
        assert_eq!(s.reveal, None);
        assert_eq!(s.steps, vec![]);
    }

    #[test]
    fn a_step_takes_its_defaults_from_the_style() {
        let step = map(vec![(ROLE, Value::Name(name!("seer")))]);
        let ordered =
            NightSettings::parse(&map(vec![(STEPS, Value::List(vec![step.clone()]))])).unwrap();
        assert_eq!(ordered.steps[0].release, Release::SlotEnd);
        let simultaneous = NightSettings::parse(&map(vec![
            (STYLE, Value::Name(name!("simultaneous"))),
            (STEPS, Value::List(vec![step])),
        ]))
        .unwrap();
        assert_eq!(simultaneous.steps[0].release, Release::Dawn);
        assert_eq!(simultaneous.steps[0].acts, Acts::Each);
        assert_eq!(simultaneous.steps[0].fallback, Fallback::None);
    }

    #[test]
    fn mistakes_in_settings_are_reported() {
        assert_eq!(
            NightSettings::parse(&Value::Int(1)),
            Err(SettingsError::NotAMap)
        );
        assert_eq!(
            NightSettings::parse(&map(vec![(STYLE, Value::Name(name!("sideways")))])),
            Err(SettingsError::UnknownOption {
                key: STYLE,
                value: name!("sideways")
            })
        );
        assert_eq!(
            NightSettings::parse(&map(vec![(name!("speed"), Value::Int(2))])),
            Err(SettingsError::UnknownSetting(name!("speed")))
        );
        assert_eq!(
            NightSettings::parse(&map(vec![(
                STEPS,
                Value::List(vec![map(vec![(PRIORITY, Value::Int(1))])])
            )])),
            Err(SettingsError::MissingRole(0))
        );
        assert_eq!(
            NightSettings::parse(&map(vec![(PAD, Value::Int(1))])),
            Err(SettingsError::WrongKind(PAD))
        );
        assert_eq!(
            NightSettings::parse(&map(vec![(REVEAL, Value::Bool(true))])),
            Err(SettingsError::WrongKind(REVEAL))
        );
    }

    #[test]
    fn nights_select_the_first_or_later_nights() {
        assert!(Nights::First.includes(1));
        assert!(!Nights::First.includes(2));
        assert!(!Nights::Later.includes(1));
        assert!(Nights::Later.includes(3));
        assert!(Nights::Every.includes(1) && Nights::Every.includes(9));
    }
}
