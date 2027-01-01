//! The open vote and the day's voting, as the truth records them.

use std::collections::BTreeMap;

use hushfire_engine::id::SeatId;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use crate::data::{map, read_seats, seats};
use crate::day::{game_fact, seat_fact};

use super::private::Sent;
use super::settings::{Ballots, Needed};
use super::{AMONG, BY, Ballot, EXILE_KEY, MUST, NEEDED, NOMINEE, OPEN, TURN, VOTE_BALLOT, VOTERS};

/// An open vote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OpenVote {
    pub(super) nominee: Option<SeatId>,
    pub(super) by: Option<SeatId>,
    /// Who may vote, in the order they vote in.
    pub(super) voters: Vec<SeatId>,
    /// In round order, the index in `voters` of whoever votes next.
    pub(super) turn: usize,
    pub(super) ballots: BTreeMap<SeatId, Ballot>,
    /// Whether it's an exile, whose voters are its supporters and whose ballots say yes or no.
    pub(super) exile: bool,
    /// What it takes to pass, when abilities said other than the settings.
    pub(super) needed: Option<Needed>,
    /// In a runoff, the tied players it's between.
    pub(super) among: Option<Vec<SeatId>>,
    /// The voters who must cast a ballot that counts: a yes, or a player when choosing.
    pub(super) must: Vec<SeatId>,
}

impl OpenVote {
    pub(super) fn to_value(&self) -> Value {
        let mut data = vec![
            (VOTERS, seats(&self.voters)),
            (
                TURN,
                Value::Int(i64::try_from(self.turn).unwrap_or(i64::MAX)),
            ),
        ];
        data.extend(self.nominee.map(|s| (NOMINEE, Value::Seat(s))));
        data.extend(self.by.map(|s| (BY, Value::Seat(s))));
        if self.exile {
            data.push((EXILE_KEY, Value::Bool(true)));
        }
        data.extend(self.needed.map(|n| (NEEDED, n.to_value())));
        data.extend(self.among.as_ref().map(|among| (AMONG, seats(among))));
        if !self.must.is_empty() {
            data.push((MUST, seats(&self.must)));
        }
        map(data)
    }

    pub(super) fn read(state: &GameState) -> Option<Self> {
        let value = game_fact(state, &OPEN);
        value.as_map()?;
        let voters: Vec<SeatId> = value
            .get(&VOTERS)
            .and_then(Value::as_list)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_seat)
            .collect();
        let ballots = voters
            .iter()
            .filter_map(|s| Some((*s, Ballot::from_value(seat_fact(state, *s, &VOTE_BALLOT))?)))
            .collect();
        Some(Self {
            nominee: value.get(&NOMINEE).and_then(Value::as_seat),
            by: value.get(&BY).and_then(Value::as_seat),
            turn: value
                .get(&TURN)
                .and_then(Value::as_int)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0),
            voters,
            ballots,
            exile: value.get(&EXILE_KEY).and_then(Value::as_bool) == Some(true),
            needed: value.get(&NEEDED).and_then(Needed::read),
            among: value.get(&AMONG).map(|among| read_seats(Some(among))),
            must: read_seats(value.get(&MUST)),
        })
    }

    pub(super) fn everyone_voted(&self) -> bool {
        self.voters.iter().all(|v| self.ballots.contains_key(v))
    }
}

/// The day's voting, as the truth records it.
#[derive(Debug)]
pub(super) struct Day {
    pub(super) open: Option<OpenVote>,
    pub(super) leaders: Vec<SeatId>,
    pub(super) leader_votes: u64,
    /// The tied players the Narrator is choosing between.
    pub(super) tied: Option<Vec<SeatId>>,
    /// Private nominations nobody has voted on yet.
    pub(super) waiting: Vec<Sent>,
    /// Whether the day's private nominations have ended, and are being put to the vote.
    pub(super) called: bool,
    pub(super) done: bool,
    /// Who sees today's ballots: the settings, unless abilities said otherwise.
    pub(super) ballots: Ballots,
    /// Once the day's voting has resumed after its execution, the seat that execution fell on.
    pub(super) resumed: Option<SeatId>,
}
