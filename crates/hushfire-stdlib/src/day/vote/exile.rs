//! Exile: a show of support, beside the day's vote, whose nominee dies without being executed.
//! See the [module docs](super#exile).

use std::collections::BTreeMap;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::Actor;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use super::{
    BY, Ballot, CALLED_FOR_EXILE, EXILE_CALLED, EXILE_CLOSED, EXILED, NEEDED, NO, NOMINEE, OPEN,
    OpenVote, PASSED, Run, SEAT, SUPPORT, SUPPORT_GIVEN, SUPPORTERS, VOTE_BALLOT, YES,
};
use crate::data::{int, map, seats};
use crate::day::{seat_fact, shown_alive};
use crate::setup::is_traveller;

/// The `cause` of a death by exile.
const EXILE_CAUSE: Name = name!("exile");

impl Run<'_> {
    /// Calls for a living traveller's exile, which every seat at the table may then support.
    pub(super) fn call_exile(
        &mut self,
        actor: &Actor,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if !self.settings.exile {
            return Err(Refusal(name!("no-exile")));
        }
        self.no_open_vote()?;
        let (by, nominee) = match actor {
            Actor::Seat(seat) => (Some(*seat), args.as_seat()),
            Actor::Facilitator => (
                args.get(&BY).and_then(Value::as_seat),
                args.get(&NOMINEE).and_then(Value::as_seat),
            ),
            Actor::Host | Actor::Policy(_) => return Err(Refusal(name!("not-allowed"))),
        };
        let state = self.state;
        if by.is_some_and(|by| !state.has_seat(by)) {
            return Err(Refusal(name!("cant-call")));
        }
        let nominee = nominee
            .filter(|s| state.has_seat(*s) && shown_alive(state, *s))
            .ok_or(Refusal(name!("bad-nominee")))?;
        // Only from what the table was told, so the refusal says nothing about anyone's role.
        if !is_traveller(state, nominee) {
            return Err(Refusal(name!("cant-be-exiled")));
        }
        if seat_fact(state, nominee, &CALLED_FOR_EXILE).as_bool() == Some(true) {
            return Err(Refusal(name!("already-called")));
        }
        self.truth(Subject::Seat(nominee), CALLED_FOR_EXILE, Value::Bool(true));
        let open = OpenVote {
            nominee: Some(nominee),
            by,
            voters: state.seats.clone(),
            turn: 0,
            ballots: BTreeMap::new(),
            exile: true,
            needed: None,
            among: None,
            must: Vec::new(),
        };
        self.truth(Subject::Game, OPEN, open.to_value());
        let mut data = vec![
            (NOMINEE, Value::Seat(nominee)),
            (SUPPORTERS, seats(&open.voters)),
        ];
        data.extend(by.map(|s| (BY, Value::Seat(s))));
        self.day.open = Some(open);
        self.raise(EXILE_CALLED, map(data), Visibility::Public, rng);
        Ok(())
    }

    /// Records a seat's answer to the exile being called, and counts it once everyone has
    /// answered.
    pub(super) fn support(
        &mut self,
        actor: &Actor,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        let mut open = match self.day.open.take() {
            Some(open) if open.exile => open,
            other => {
                self.day.open = other;
                return Err(Refusal(name!("no-exile-open")));
            }
        };
        let (seat, answer) = match actor {
            Actor::Seat(seat) => (Some(*seat), args),
            Actor::Facilitator => (
                args.get(&SEAT).and_then(Value::as_seat),
                args.get(&SUPPORT).unwrap_or(&Value::Unit),
            ),
            Actor::Host | Actor::Policy(_) => (None, &Value::Unit),
        };
        let checked = match (seat, yes_or_no(answer)) {
            (None, _) => Err(Refusal(name!("not-allowed"))),
            (Some(_), None) => Err(Refusal(name!("bad-answer"))),
            (Some(seat), _) if !open.voters.contains(&seat) => Err(Refusal(name!("cant-support"))),
            (Some(seat), _) if open.ballots.contains_key(&seat) => {
                Err(Refusal(name!("already-answered")))
            }
            (Some(seat), Some(yes)) => Ok((seat, yes)),
        };
        let (seat, yes) = match checked {
            Ok(given) => given,
            Err(refusal) => {
                self.day.open = Some(open);
                return Err(refusal);
            }
        };
        let ballot = if yes { Ballot::Yes } else { Ballot::No };
        open.ballots.insert(seat, ballot);
        self.truth(Subject::Seat(seat), VOTE_BALLOT, ballot.to_value());
        let data = map([(SEAT, Value::Seat(seat)), (SUPPORT, Value::Bool(yes))]);
        self.raise(SUPPORT_GIVEN, data, Visibility::Public, rng);
        if open.everyone_voted() {
            self.close_exile(&open, rng);
        } else {
            self.day.open = Some(open);
        }
        Ok(())
    }

    /// Counts an exile's support, one for each seat that gave it, and carries it out if at least
    /// half of every seat at the table did.
    pub(super) fn close_exile(&mut self, open: &OpenVote, rng: &mut DetRng) {
        // Nothing is spent: support is a show of hands, not a ballot.
        self.discard(open);
        let Some(nominee) = open.nominee else {
            return;
        };
        let support = open.ballots.values().filter(|b| **b == Ballot::Yes).count();
        let needed = open.voters.len().div_ceil(2);
        let passed = support >= needed;
        let count = |n: usize| int(u64::try_from(n).unwrap_or(u64::MAX));
        let data = map([
            (NOMINEE, Value::Seat(nominee)),
            (SUPPORT, count(support)),
            (NEEDED, count(needed)),
            (PASSED, Value::Bool(passed)),
        ]);
        self.raise(EXILE_CLOSED, data, Visibility::Public, rng);
        if passed && shown_alive(&self.now(), nominee) {
            self.exile(nominee, rng);
        }
    }

    /// Kills the nominee with the cause `exile`. Abilities may stop it or react to it.
    fn exile(&mut self, seat: SeatId, rng: &mut DetRng) {
        let events = self
            .with_table(&[], |table| {
                let done = table.kill(seat, EXILE_CAUSE, rng)?;
                Some(table.tell(done, None, rng))
            })
            .unwrap_or_else(|| self.plain_death(seat, None));
        self.events.extend(events);
        let data = map([(SEAT, Value::Seat(seat))]);
        self.raise(EXILED, data, Visibility::Public, rng);
    }
}

/// A yes or a no, as a seat's prompt answers it or an input gives it.
fn yes_or_no(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(yes) => Some(*yes),
        Value::Name(n) if *n == YES => Some(true),
        Value::Name(n) if *n == NO => Some(false),
        _ => None,
    }
}
