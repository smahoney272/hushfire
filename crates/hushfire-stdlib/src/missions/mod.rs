//! Team missions: a leader proposes a team, everyone votes on it, the team contributes in secret,
//! and tracks count how the missions went
//! ([ADR 0115](../../../../docs/adr/0115-team-missions.md)).
//!
//! Four modules, which a phase plan combines as it likes. Each is useful without the others:
//!
//! - [`Leader`](leader::Leader) says who leads, going round the table, or as the last leader chooses.
//! - [`Proposals`](proposals::Proposals) lets the leader propose a team and everyone vote on it, and
//!   counts how many teams in a row were turned down.
//! - [`Contributions`](contributions::Contributions) has the team help or harm in secret, and reveals
//!   only the totals.
//! - [`Tracks`](tracks::Tracks) counts what happened, such as missions passed, and says when a
//!   track reaches a step. The [end check](crate::day::end_check) can end the game on one.
//!
//! A typical plan: `lead` (leader) → `propose` (proposals) → `mission` (contributions) → `count`
//! (tracks, then end check) → `lead`. A team that's turned down goes back to `lead`.
//!
//! # Facts
//!
//! The modules meet through three truth facts about the game: [`LEADER`], [`CHOSEN_TEAM`] and
//! [`TRACKS`]. What each says is public, and the table hears it from the module's events.
//!
//! Who plays a part is whoever is shown alive ([ADR 0040]), so a hidden death changes nothing
//! anyone sees. If nobody is, everyone seated does, so that no phase is left without a way to end.
//!
//! [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, SeatId};
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::plan::{PhasePlan, PlanError};
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use crate::day::end_check::{END_CHECK, EndCheckSettings};
use crate::day::settings::{Fields, SettingsError, wrong};
use crate::day::shown_living;

pub mod contributions;
pub mod leader;
pub mod proposals;
pub mod tracks;

/// Who leads now: a seat. A truth fact about the game.
pub const LEADER: Fact = Fact(name!("leader"));
/// The last team that was approved: a list of seats. A truth fact about the game.
pub const CHOSEN_TEAM: Fact = Fact(name!("chosen-team"));
/// Where each track stands: a map from its name to a number. A truth fact about the game.
pub const TRACKS: Fact = Fact(name!("tracks"));

const PLAYERS: Name = name!("players");
const ROUNDS: Name = name!("rounds");

/// The seats that play a part now: those shown alive, or everyone if nobody is.
pub(crate) fn players(state: &GameState) -> Vec<SeatId> {
    or_everyone(shown_living(state).collect(), &state.seats)
}

/// The same seats as [`players`], from what everyone sees.
pub(crate) fn or_everyone(alive: Vec<SeatId>, seats: &[SeatId]) -> Vec<SeatId> {
    if alive.is_empty() {
        seats.to_vec()
    } else {
        alive
    }
}

/// A module's own events in the game so far, as names and data.
pub(crate) fn own<'e>(
    history: &'e [Event],
    id: &ModuleId,
) -> impl Iterator<Item = (&'e Name, &'e Value)> {
    history.iter().filter_map(move |event| match event {
        Event::Module {
            module, name, data, ..
        } if module == id => Some((name, data)),
        _ => None,
    })
}

/// A whole number in an event's data, or 0 if it isn't there.
fn number(data: &Value, key: &Name) -> i64 {
    data.get(key).and_then(Value::as_int).unwrap_or(0)
}

/// A number that can depend on how many are playing and which round it is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Sizes {
    /// The same whatever the game.
    Same(u32),
    /// One number a round, by how many are playing.
    ByPlayers(BTreeMap<u32, Vec<u32>>),
}

impl Sizes {
    /// Reads a setting that's a whole number from 1, or a list of `{players, rounds}` rows.
    fn parse(fields: &Fields<'_>, key: &Name) -> Result<Option<Self>, SettingsError> {
        let most = u32::from(u16::MAX);
        let rows = match fields.get(key) {
            None => return Ok(None),
            Some(Value::List(rows)) => rows,
            Some(_) => {
                let expected = "a whole number from 1, or a list of rows with players and rounds";
                let same = fields.int(key, 1, most).map_err(|_| wrong(key, expected))?;
                return Ok(same.map(Self::Same));
            }
        };
        let mut by_players = BTreeMap::new();
        for row in rows {
            let row = Fields::new(row, &[PLAYERS, ROUNDS])?;
            let players = row
                .int(&PLAYERS, 1, most)?
                .ok_or(SettingsError::Needs(key.clone(), PLAYERS))?;
            let rounds = row
                .get(&ROUNDS)
                .ok_or(SettingsError::Needs(key.clone(), ROUNDS))?;
            let rounds: Option<Vec<u32>> = rounds.as_list().and_then(|rounds| {
                let rounds = rounds.iter().map(|n| u32::try_from(n.as_int()?).ok());
                rounds.collect()
            });
            let rounds = rounds
                .filter(|r| !r.is_empty() && r.iter().all(|n| (1..=most).contains(n)))
                .ok_or_else(|| wrong(&ROUNDS, "a list of whole numbers from 1"))?;
            if by_players.insert(players, rounds).is_some() {
                return Err(wrong(&PLAYERS, "different in each row"));
            }
        }
        if by_players.is_empty() {
            return Err(wrong(key, "a list with at least one row"));
        }
        Ok(Some(Self::ByPlayers(by_players)))
    }

    /// The number for this many players in this round, counting from 1. A count between two rows
    /// uses the smaller one's, and a round after the last uses the last's.
    fn at(&self, players: usize, round: i64) -> u32 {
        let rows = match self {
            Self::Same(n) => return *n,
            Self::ByPlayers(rows) => rows,
        };
        let players = u32::try_from(players).unwrap_or(u32::MAX);
        let row = rows
            .range(..=players)
            .next_back()
            .or_else(|| rows.first_key_value())
            .map_or_default(|(_, row)| row.as_slice());
        let index = usize::try_from(round.saturating_sub(1)).unwrap_or(0);
        row.get(index).or_else(|| row.last()).copied().unwrap_or(1)
    }
}

/// Whether one of these modules publishes an event.
pub(crate) fn published(modules: &[&dyn Module], by: &ModuleId, event: &Name) -> bool {
    let by = modules.iter().filter(|m| m.id() == *by);
    by.flat_map(|m| m.events()).any(|e| e.name == *event)
}

/// What's wrong with how a plan's phases use tracks together, which no module can see alone: a
/// track counts an event that no module publishes, or the end check waits for a track that
/// nothing counts. Settings that are wrong by themselves are left to the modules.
#[must_use]
pub fn problems(plan: &PhasePlan, modules: &[&dyn Module]) -> Vec<PlanError> {
    let uses = || {
        plan.phases
            .iter()
            .flat_map(|phase| phase.modules.iter().map(move |used| (&phase.id, used)))
    };
    let mut counted = BTreeSet::new();
    let mut found = Vec::new();
    for (phase, used) in uses().filter(|(_, used)| used.module == tracks::TRACKS_MODULE) {
        let settings = tracks::TracksSettings::parse(&used.settings);
        for track in settings.map_or_default(|s| s.tracks) {
            for on in track.counts.iter().chain(&track.resets) {
                if !published(modules, &on.module, &on.event) {
                    let (name, module, event) = (&track.name, &on.module, &on.event);
                    found.push(PlanError::BadSettings {
                        phase: phase.clone(),
                        module: used.module.clone(),
                        problem: format!(
                            "track {name} waits for {module}'s {event}, which it doesn't publish"
                        ),
                    });
                }
            }
            counted.insert(track.name);
        }
    }
    for (phase, used) in uses().filter(|(_, used)| used.module == END_CHECK) {
        let settings = EndCheckSettings::parse(&used.settings).unwrap_or_default();
        for track in settings.tracks().filter(|track| !counted.contains(*track)) {
            found.push(PlanError::BadSettings {
                phase: phase.clone(),
                module: used.module.clone(),
                problem: format!("nothing counts track {track}"),
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::map;

    const SIZE: Name = name!("size");

    fn parsed(size: Value) -> Result<Option<Sizes>, SettingsError> {
        let settings = map([(SIZE, size)]);
        Sizes::parse(&Fields::new(&settings, &[SIZE]).unwrap(), &SIZE)
    }

    fn row(players: i64, rounds: &[i64]) -> Value {
        let rounds = rounds.iter().map(|n| Value::Int(*n)).collect();
        map([
            (PLAYERS, Value::Int(players)),
            (ROUNDS, Value::List(rounds)),
        ])
    }

    #[test]
    fn a_size_can_be_the_same_for_every_game() {
        let size = parsed(Value::Int(2)).unwrap().unwrap();
        assert_eq!([size.at(5, 1), size.at(9, 4)], [2, 2]);
    }

    #[test]
    fn a_size_can_depend_on_the_players_and_the_round() {
        let rows = Value::List(vec![row(7, &[3, 4]), row(5, &[2, 3, 2])]);
        let size = parsed(rows).unwrap().unwrap();
        assert_eq!([size.at(5, 1), size.at(5, 2), size.at(5, 3)], [2, 3, 2]);
        assert_eq!(size.at(5, 9), 2, "after the last round, the last one's");
        assert_eq!(size.at(6, 2), 3, "between two rows, the smaller one's");
        assert_eq!(size.at(12, 2), 4);
        assert_eq!(size.at(3, 1), 2, "below every row, the smallest one's");
    }

    #[test]
    fn a_size_that_makes_no_sense_is_refused() {
        for bad in [
            Value::Int(0),
            Value::Bool(true),
            Value::List(vec![]),
            Value::List(vec![row(5, &[])]),
            Value::List(vec![row(5, &[2, 0])]),
            Value::List(vec![row(5, &[2]), row(5, &[3])]),
            Value::List(vec![map([(PLAYERS, Value::Int(5))])]),
        ] {
            assert!(parsed(bad.clone()).is_err(), "{bad:?}");
        }
        assert_eq!(parsed(Value::Int(1)).unwrap(), Some(Sizes::Same(1)));
    }
}
