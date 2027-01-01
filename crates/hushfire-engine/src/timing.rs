//! Phase timers a Narrator can change during a game
//! ([ADR 0073](../../../docs/adr/0073-changing-timers.md)).
//!
//! A pack says which phases' timers can change and how far. A change is public, holds for the rest
//! of the game, and counts from the next time the timer is set.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{ModuleId, Name, PhaseId, SeatId};
use crate::name;
use crate::value::Value;

/// The setting every timed module reads its time limit from. [`Value::Unit`] there means no limit.
pub const SECONDS: Name = name!("seconds");

/// The longest timer, in seconds: 30 days, for slow games.
pub const LONGEST: u32 = 30 * 24 * 60 * 60;

/// The most extra time a player can have, in percent: ten times as long, as WCAG 2.2 asks of time
/// limits people can adjust.
pub const MOST_EXTRA: u16 = 900;

/// The players who need longer to answer, and how much longer, in percent
/// ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)).
pub type ExtraTime = BTreeMap<SeatId, u16>;

/// A time limit made longer by `percent`.
#[must_use]
pub fn longer(seconds: u32, percent: u16) -> u32 {
    let whole = u64::from(seconds) * (100 + u64::from(percent));
    u32::try_from(whole.div_ceil(100)).map_or(LONGEST, |s| s.min(LONGEST))
}

/// What happens when a phase's time runs out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum TimeUp {
    /// The game goes on by itself.
    #[default]
    GoOn,
    /// It waits for the Narrator to go on.
    Wait,
}

/// How a phase is timed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    /// How long each wait in it is, or `None` for as long as it takes.
    pub seconds: Option<u32>,
    /// What happens when that runs out.
    pub then: TimeUp,
}

/// Which layer a phase's timing comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Layer {
    /// The pack's plan.
    #[default]
    Pack,
    /// The setup being played.
    Setup,
    /// A change made during this game.
    Game,
}

/// A phase whose timer can change during a game, and how far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Adjustable {
    /// The module that's timed.
    pub module: ModuleId,
    /// The shortest limit.
    pub least: u32,
    /// The longest.
    pub most: u32,
    /// The limit to suggest where there's none now.
    pub usual: u32,
}

impl Adjustable {
    /// Whether a limit is within the pack's.
    #[must_use]
    pub fn allows(&self, seconds: u32) -> bool {
        (self.least..=self.most).contains(&seconds)
    }
}

/// The phases whose timers can change.
pub type Adjustables = BTreeMap<PhaseId, Adjustable>;

/// The changes made in this game.
pub type Timings = BTreeMap<PhaseId, Timing>;

/// A module's settings with its time limit changed.
#[must_use]
pub fn with_limit(settings: &Value, seconds: Option<u32>) -> Value {
    let mut all = settings.as_map().cloned().unwrap_or_default();
    let limit = seconds.map_or(Value::Unit, |s| Value::Int(i64::from(s)));
    all.insert(SECONDS, limit);
    Value::Map(all)
}

/// One phase's timing, for the Narrator's screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PhaseTiming {
    /// The phase.
    pub phase: PhaseId,
    /// How it's timed now.
    pub timing: Timing,
    /// Where that comes from.
    pub from: Layer,
    /// The shortest limit it can have.
    pub least: u32,
    /// The longest.
    pub most: u32,
    /// The limit to suggest where there's none.
    pub usual: u32,
}
