//! How a game that's over went: who won, and what everyone ended as
//! ([ADR 0151](../../../docs/adr/0151-your-games-and-what-others-see.md)).

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{ModuleId, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_schema::pack::TeamId;
use hushfire_stdlib::day::end_check::{END_CHECK, GAME_DRAWN, TEAM_WON};
use hushfire_stdlib::scores::{MATCH_WON, ROUND_SCORED, SCORES};
use hushfire_stdlib::setup::ROLE;

use crate::board::{Board, BoardError};

/// How a game that's over went, once everything hidden in it has been shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ending {
    /// The sides that won. There are none if nobody did, or if the game was won on points.
    pub sides: BTreeSet<TeamId>,
    /// What each player ended as.
    pub seats: BTreeMap<SeatId, EndedAs>,
}

/// What a player ended a game as.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndedAs {
    /// Their role, in a game that has them.
    pub role: Option<Name>,
    /// Their side.
    pub side: Option<TeamId>,
    /// Whether they won.
    pub won: bool,
}

impl Board {
    /// How the game went, once everything hidden in it has been shown, and `None` until then. A game that keeps scores is won
    /// by whoever won the match, and nobody has won one that ended without a winner.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn ending(&self) -> Result<Option<Ending>, BoardError> {
        let now = self.authority()?;
        let state = now.state();
        if !state.revealed {
            return Ok(None);
        }
        let teams = self.teams()?;
        let (sides, winners) = won(&self.saved().log.history(), &teams);
        let ended = |seat: &SeatId| {
            let role = state.truth.get(Subject::Seat(*seat), &ROLE);
            let ended = EndedAs {
                role: role.and_then(Value::as_name).cloned(),
                side: teams.get(seat).cloned(),
                won: winners.contains(seat),
            };
            (*seat, ended)
        };
        let seats = state.seats.iter().map(ended).collect();
        Ok(Some(Ending { sides, seats }))
    }
}

/// Which sides and which players won, by what happened and the side each player ended on.
fn won(
    history: &[Event],
    teams: &BTreeMap<SeatId, TeamId>,
) -> (BTreeSet<TeamId>, BTreeSet<SeatId>) {
    let nobody = (BTreeSet::new(), BTreeSet::new());
    let last = |of: &ModuleId, called: &[Name]| {
        history.iter().rev().find_map(|event| match event {
            Event::Module {
                module, name, data, ..
            } if module == of && called.contains(name) => Some((name, data)),
            _ => None,
        })
    };
    // A round's winners haven't won the match.
    if let Some((name, data)) = last(&SCORES, &[MATCH_WON, ROUND_SCORED]) {
        let seats = data.get(&name!("seats")).and_then(Value::as_list);
        let seats = seats.filter(|_| *name == MATCH_WON).unwrap_or_default();
        return (nobody.0, seats.iter().filter_map(Value::as_seat).collect());
    }
    let Some((name, data)) = last(&END_CHECK, &[TEAM_WON, GAME_DRAWN]) else {
        return nobody;
    };
    if *name == GAME_DRAWN {
        return nobody;
    }
    // A shared win lists every team, and any other only has one.
    let shared = data.get(&name!("teams")).and_then(Value::as_list);
    let one = data.get(&name!("team"));
    let sides: BTreeSet<TeamId> = shared
        .unwrap_or_default()
        .iter()
        .chain(one)
        .filter_map(Value::as_name)
        .map(|side| TeamId(side.clone()))
        .collect();
    let on_one = |(seat, team): (&SeatId, &TeamId)| sides.contains(team).then_some(*seat);
    let seats = teams.iter().filter_map(on_one).collect();
    (sides, seats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hushfire_engine::visibility::Visibility;

    fn event<const N: usize>(module: ModuleId, name: Name, data: [(Name, Value); N]) -> Event {
        Event::Module {
            module,
            name,
            data: Value::Map(BTreeMap::from(data)),
            visibility: Visibility::Public,
        }
    }

    fn team_won(team: Name) -> Event {
        event(END_CHECK, TEAM_WON, [(name!("team"), Value::Name(team))])
    }

    /// Three players, each on a side of their own, and which of them won.
    fn winners(history: &[Event]) -> Vec<u16> {
        let teams = [name!("moths"), name!("owls"), name!("foxes")];
        let teams = (0..).map(SeatId).zip(teams.map(TeamId)).collect();
        won(history, &teams)
            .1
            .into_iter()
            .map(|seat| seat.0)
            .collect()
    }

    #[test]
    fn the_last_result_counts_and_a_shared_win_is_everyones() {
        assert_eq!(winners(&[]), [0; 0]);
        let moths = team_won(name!("moths"));
        assert_eq!(winners(std::slice::from_ref(&moths)), [0]);
        assert_eq!(winners(&[moths.clone(), team_won(name!("owls"))]), [1]);
        let both = ["owls", "foxes"].map(|team| Value::Name(Name::new(team).unwrap()));
        let shared = event(
            END_CHECK,
            TEAM_WON,
            [
                (name!("team"), both[0].clone()),
                (name!("teams"), Value::List(both.to_vec())),
            ],
        );
        assert_eq!(winners(&[shared]), [1, 2]);
        assert_eq!(winners(&[moths, event(END_CHECK, GAME_DRAWN, [])]), [0; 0]);
    }

    #[test]
    fn a_game_with_scores_is_won_by_who_won_the_match() {
        let seats = |seats: &[u16]| {
            let seats = seats.iter().map(|seat| Value::Seat(SeatId(*seat)));
            (name!("seats"), Value::List(seats.collect()))
        };
        let round = event(SCORES, ROUND_SCORED, [seats(&[0, 1, 2])]);
        let mut history = vec![team_won(name!("moths")), round];
        assert_eq!(winners(&history), [0; 0]);
        history.push(event(SCORES, MATCH_WON, [seats(&[1, 2])]));
        assert_eq!(winners(&history), [1, 2]);
    }
}
