//! How many votes a dead player has left: what `dead-votes` gives them, or their [`VOTES_LEFT`]
//! counter, which voting counts down and abilities may change.

use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::layers::Subject;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map};
use crate::day::{seat_fact, shown_alive};

use super::settings::{Ballots, DeadVotes};
use super::{
    BALLOTS_KEY, BALLOTS_TODAY, Ballot, OWN_VOTES_LEFT, Run, SEAT, VOTE, VOTE_WEIGHT, VOTES,
    VOTES_LEFT, VOTES_LEFT_TOLD, VOTES_TOLD, count,
};

impl DeadVotes {
    /// How many votes a player has as they die. None if they never run out.
    pub(super) fn at_death(self) -> Option<u64> {
        match self {
            Self::None => Some(0),
            Self::Once => Some(1),
            Self::Full => None,
        }
    }
}

impl Run<'_> {
    /// How many votes a seat has left, counted only once it's dead. None if it never runs out.
    pub(super) fn votes_left(&self, state: &GameState, seat: SeatId) -> Option<u64> {
        match seat_fact(state, seat, &VOTES_LEFT) {
            Value::Unit => self.settings.dead_votes.at_death(),
            left => Some(count(left)),
        }
    }

    /// Whether a dead seat has used up its votes. Where the dead have none, a player who dies while a vote is open
    /// still votes in that one, since everyone was told they could.
    pub(super) fn used_up_votes(&self, state: &GameState, seat: SeatId) -> bool {
        self.counts_votes(state, seat) && self.votes_left(state, seat) == Some(0)
    }

    /// Whether a dead seat's votes are counted down: the settings give it one, or abilities have set how many.
    fn counts_votes(&self, state: &GameState, seat: SeatId) -> bool {
        self.settings.dead_votes == DeadVotes::Once
            || seat_fact(state, seat, &VOTES_LEFT) != &Value::Unit
    }

    /// Whether this ballot uses up one of a dead player's votes. One that abilities weigh doesn't.
    pub(super) fn uses_a_vote(&self, seat: SeatId, ballot: Ballot) -> bool {
        ballot.spends()
            && !shown_alive(self.state, seat)
            && self.counts_votes(self.state, seat)
            && !self.granted_dead(seat, &VOTE_WEIGHT.0)
    }

    /// Counts one of a seat's votes down. Its screen can tell that from its own ballot.
    pub(super) fn use_a_vote(&mut self, seat: SeatId) {
        let left = int(self
            .votes_left(self.state, seat)
            .unwrap_or(0)
            .saturating_sub(1));
        self.truth(Subject::Seat(seat), VOTES_LEFT, left.clone());
        self.truth(Subject::Seat(seat), VOTES_TOLD, left);
    }

    /// Tells the table when a dead player's votes aren't what it would think: an ability gave them
    /// one, or took it away. With secret ballots only the player is told, since the count would
    /// say how they voted.
    pub(super) fn tell_votes_left(&mut self) {
        let state = self.now();
        let secret = self.any_secret();
        for seat in state.seats.iter().copied() {
            let left = match seat_fact(&state, seat, &VOTES_LEFT) {
                Value::Unit => continue,
                left => count(left),
            };
            let told = match seat_fact(&state, seat, &VOTES_TOLD) {
                Value::Unit => self.settings.dead_votes.at_death(),
                told => Some(count(told)),
            };
            if shown_alive(&state, seat) || told == Some(left) {
                continue;
            }
            self.truth(Subject::Seat(seat), VOTES_TOLD, int(left));
            let data = map([(SEAT, Value::Seat(seat)), (VOTES, int(left))]);
            if secret {
                self.events.push(Event::Module {
                    module: VOTE,
                    name: OWN_VOTES_LEFT,
                    data,
                    visibility: Visibility::seat(seat),
                });
            } else {
                self.publish(VOTES_LEFT_TOLD, data);
            }
        }
    }

    /// Whether ballots have been secret on any day so far: by the settings, or that day's ballots.
    fn any_secret(&self) -> bool {
        let secret = Value::Name(Ballots::Secret.name());
        self.settings.ballots == Ballots::Secret
            || self.history.iter().chain(&self.events).any(|event| {
                matches!(event, Event::Module { module, name, data, .. }
                    if *module == VOTE
                        && *name == BALLOTS_TODAY
                        && data.get(&BALLOTS_KEY) == Some(&secret))
            })
    }
}
