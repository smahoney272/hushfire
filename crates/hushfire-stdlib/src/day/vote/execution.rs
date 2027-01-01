//! What the day's voting comes to: an execution, a choice announced, or neither, and the end of the
//! voting.

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::language::events::{ABILITIES, DEATH, EXECUTION};
use hushfire_engine::language::store::Boundary;
use hushfire_engine::layers::Subject;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::announce_life;
use crate::data::{int, map};
use crate::day::{ALIVE, seat_fact, shown_alive};

use super::settings::{DeadAbilities, Kind, Outcome};
use super::{
    AGAIN, CAUSE, CHOSEN, DONE, EXECUTED, EXECUTED_KEY, LEADER_VOTES, LEADERS, NO_EXECUTION,
    NOMINATIONS_AFTER_EXECUTION, NOMINATIONS_ALLOWED, NOMINATIONS_KEY, NOMINATIONS_MADE,
    NONE_CHOSEN, RESUMED, Run, SEAT, SEATS, VICTIM, VOTE, VOTING_ENDED, VOTING_RESUMED, count,
};

impl Run<'_> {
    pub(super) fn no_execution(&mut self, rng: &mut DetRng) {
        if let Some(first) = self.day.resumed {
            // The day had its execution, so nobody is told there wasn't one.
            self.finish();
            self.end_day_on(first, true, rng);
            return;
        }
        self.finish();
        let none = match self.settings.outcome {
            Outcome::Execute => NO_EXECUTION,
            Outcome::Announce => NONE_CHOSEN,
        };
        self.raise(none, Value::Unit, Visibility::Public, rng);
        self.end_day(None, rng);
    }

    /// Carries out the vote's outcome on the seat it fell on. The vote is over either way.
    pub(super) fn execute(&mut self, seat: SeatId, rng: &mut DetRng) {
        match self.settings.outcome {
            Outcome::Execute => self.put_to_death(seat, rng),
            Outcome::Announce => {
                self.finish();
                let data = map([(SEAT, Value::Seat(seat))]);
                self.raise(CHOSEN, data, Visibility::Public, rng);
                self.end_day_on(seat, false, rng);
            }
        }
    }

    /// Puts a seat to death. Abilities may stop it or react to it.
    fn put_to_death(&mut self, seat: SeatId, rng: &mut DetRng) {
        self.finish();
        let reveal = self.settings.reveal.as_ref();
        let events = self
            .with_table(&[], |table| {
                let done = table.execute(seat, rng)?;
                Some(table.tell(done, reveal, rng))
            })
            .unwrap_or_else(|| self.plain_death(seat, reveal));
        self.events.extend(events);
        self.executed(seat, rng);
    }

    /// Announces the day's execution, and ends the day's voting, unless abilities let seats
    /// nominate again after the day's first execution.
    pub(super) fn executed(&mut self, seat: SeatId, rng: &mut DetRng) {
        let data = map([(SEAT, Value::Seat(seat))]);
        self.raise(EXECUTED, data, Visibility::Public, rng);
        if self.day.resumed.is_none() && self.resume(seat) {
            return;
        }
        self.end_day(Some(seat), rng);
    }

    /// After the day's first execution, on `seat`: asks abilities who may nominate again, and if
    /// anyone may, the day's voting goes on for them alone, counted afresh. Whether it went on.
    fn resume(&mut self, seat: SeatId) -> bool {
        if self.settings.kind != Kind::Nominate || self.rules.is_none() {
            return false;
        }
        let state = self.now();
        let candidates: Vec<SeatId> = state
            .seats
            .iter()
            .copied()
            .filter(|s| {
                shown_alive(&state, *s) || self.settings.dead_abilities == DeadAbilities::Count
            })
            .collect();
        let again: Vec<(SeatId, u64)> = self
            .ask(&NOMINATIONS_AFTER_EXECUTION, &candidates)
            .into_iter()
            .filter_map(|(s, n)| Some((s, u64::try_from(n?).ok().filter(|n| *n > 0)?)))
            .collect();
        if again.is_empty() {
            return false;
        }
        self.day.done = false;
        self.day.resumed = Some(seat);
        self.day.leaders.clear();
        self.day.leader_votes = 0;
        self.truth(Subject::Game, DONE, Value::Bool(false));
        self.truth(Subject::Game, RESUMED, Value::Seat(seat));
        self.truth(Subject::Game, LEADERS, Value::List(Vec::new()));
        self.truth(Subject::Game, LEADER_VOTES, Value::Int(0));
        let seats = again.iter().map(|(s, _)| Value::Seat(*s)).collect();
        self.publish(VOTING_RESUMED, map([(SEATS, Value::List(seats))]));
        for (seat, n) in again {
            self.truth(Subject::Seat(seat), AGAIN, int(n));
            let made = count(seat_fact(&state, seat, &NOMINATIONS_MADE));
            self.events.push(Event::Module {
                module: VOTE,
                name: NOMINATIONS_ALLOWED,
                data: map([
                    (SEAT, Value::Seat(seat)),
                    (NOMINATIONS_KEY, int(made.saturating_add(n))),
                ]),
                visibility: Visibility::seat(seat),
            });
        }
        true
    }

    /// Once the day's voting has resumed and every nomination it allowed is spent, with no vote
    /// open, there's nobody left to nominate: the day's voting is resolved.
    ///
    /// Private nominations still to be voted on come first.
    pub(super) fn settle(&mut self, rng: &mut DetRng) {
        self.put_next(rng);
        let waiting = self.day.open.is_some() || self.day.tied.is_some();
        if self.day.resumed.is_none() || self.day.done || waiting {
            return;
        }
        let state = self.now();
        let left = |s: &&SeatId| count(seat_fact(&state, **s, &AGAIN)) > 0;
        if state.seats.iter().any(|s| left(&s)) {
            return;
        }
        self.resolve(rng);
    }

    /// Lets abilities hear the day's voting is over, then ends whatever lasts until the end of the
    /// phase.
    fn end_day(&mut self, executed: Option<SeatId>, rng: &mut DetRng) {
        match executed {
            Some(seat) => self.end_day_on(seat, true, rng),
            None => self.end_voting(vec![(EXECUTED_KEY, Value::Bool(false))], rng),
        }
    }

    /// Ends the day's voting, which fell on `seat`, executed or only chosen.
    fn end_day_on(&mut self, seat: SeatId, executed: bool, rng: &mut DetRng) {
        let data = vec![
            (EXECUTED_KEY, Value::Bool(executed)),
            (SEAT, Value::Seat(seat)),
        ];
        self.end_voting(data, rng);
    }

    fn end_voting(&mut self, data: Vec<(Name, Value)>, rng: &mut DetRng) {
        self.raise(VOTING_ENDED, map(data), Visibility::TruthOnly, rng);
        let expired = self.with_table(&[], |table| Some(table.expire(Boundary::PhaseEnd, rng)));
        self.events.extend(expired.unwrap_or_default());
    }

    /// A death with no abilities to react to it.
    pub(super) fn plain_death(&self, seat: SeatId, reveal: Option<&Fact>) -> Vec<Event> {
        let death = Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: ALIVE,
            value: Value::Bool(false),
        };
        let mut state = self.now();
        let _ = state.apply(&death, self.at);
        let news = announce_life(&state, seat, reveal);
        std::iter::once(death).chain(news).collect()
    }
}

/// The seat an ability executed, if this event is that death.
pub(super) fn execution(event: &Event) -> Option<SeatId> {
    let Event::Module {
        module, name, data, ..
    } = event
    else {
        return None;
    };
    let cause = data.get(&CAUSE).and_then(Value::as_name);
    if *module != ABILITIES || *name != DEATH || cause != Some(&EXECUTION) {
        return None;
    }
    data.get(&VICTIM).and_then(Value::as_seat)
}
