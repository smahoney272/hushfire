//! Nominating: who may, how often, and what abilities grant.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::Actor;
use hushfire_engine::language::rules::Capability;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map};
use crate::day::{seat_fact, shown_alive, shown_living};
use crate::states::Withheld;

use super::private::Sent;
use super::settings::{DeadAbilities, Kind, Nominations};
use super::{
    AGAIN, BY, NOMINATION, NOMINATIONS, NOMINATIONS_ALLOWED, NOMINATIONS_KEY, NOMINATIONS_MADE,
    NOMINEE, Run, SEAT, TIMES_NOMINATED, VOTE, count,
};

impl Run<'_> {
    pub(super) fn nominate(
        &mut self,
        actor: &Actor,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if self.settings.kind != Kind::Nominate {
            return Err(Refusal(name!("no-nominations")));
        }
        self.no_open_vote()?;
        if self.day.tied.is_some() {
            return Err(Refusal(name!("tie-to-break")));
        }
        let (by, nominee) = match actor {
            Actor::Seat(seat) => (Some(*seat), args.as_seat()),
            Actor::Facilitator => (
                args.get(&BY).and_then(Value::as_seat),
                args.get(&NOMINEE).and_then(Value::as_seat),
            ),
            Actor::Host | Actor::Policy(_) => return Err(Refusal(name!("not-allowed"))),
        };
        let state = self.state;
        let by = match (by, self.day.resumed) {
            (None, Some(_)) => self.sole_nominator_left(),
            (by, _) => by,
        };
        let withheld = Withheld::of(self.rules, state);
        if let Some(by) = by {
            let may = shown_alive(state, by) || self.granted_dead(by, &NOMINATIONS);
            if !state.has_seat(by) || !may || !withheld.leaves(by, Capability::Nominate) {
                return Err(Refusal(name!("cant-nominate")));
            }
            if self.day.resumed.is_some() {
                let left = count(seat_fact(state, by, &AGAIN));
                if left == 0 {
                    return Err(Refusal(name!("voting-over")));
                }
                self.truth(Subject::Seat(by), AGAIN, int(left.saturating_sub(1)));
            } else {
                let allowed = self.nominations(&[by]).get(&by).copied().unwrap_or(0);
                if count(seat_fact(state, by, &NOMINATIONS_MADE)) >= allowed {
                    return Err(Refusal(name!("nominated-enough")));
                }
            }
        } else if self.day.resumed.is_some() {
            return Err(Refusal(name!("voting-over")));
        }
        let nominee = nominee
            .filter(|s| state.has_seat(*s) && shown_alive(state, *s))
            .filter(|s| withheld.leaves(*s, Capability::BeNominated))
            .ok_or(Refusal(name!("bad-nominee")))?;
        if self.keeps_nominations() {
            return self.send(Sent { nominee, by });
        }
        let times = count(seat_fact(state, nominee, &TIMES_NOMINATED));
        if times >= u64::from(self.settings.nominations_per_nominee) {
            return Err(Refusal(name!("already-nominated")));
        }
        let made = by.map(|by| (by, count(seat_fact(state, by, &NOMINATIONS_MADE))));
        if let Some((by, made)) = made {
            self.truth(
                Subject::Seat(by),
                NOMINATIONS_MADE,
                int(made.saturating_add(1)),
            );
        }
        self.truth(
            Subject::Seat(nominee),
            TIMES_NOMINATED,
            int(times.saturating_add(1)),
        );
        let mut data = vec![(NOMINEE, Value::Seat(nominee))];
        data.extend(by.map(|s| (BY, Value::Seat(s))));
        self.raise(NOMINATION, map(data), Visibility::TruthOnly, rng);
        if self.day.done {
            return Ok(());
        }
        if !shown_alive(&self.now(), nominee) {
            // Nobody votes on the dead, and the nomination doesn't count.
            if let Some((by, made)) = made {
                self.truth(Subject::Seat(by), NOMINATIONS_MADE, int(made));
                if self.day.resumed.is_some() {
                    let left = count(seat_fact(state, by, &AGAIN));
                    self.truth(Subject::Seat(by), AGAIN, int(left));
                }
            }
            self.truth(Subject::Seat(nominee), TIMES_NOMINATED, int(times));
            return Ok(());
        }
        self.tell_sender(Sent { nominee, by });
        let public = self.settings.nominations == Nominations::Public;
        self.open(Some(nominee), by.filter(|_| public), rng);
        Ok(())
    }

    /// How many nominations each seat may make today: what abilities say, or the settings.
    fn nominations(&self, seats: &[SeatId]) -> BTreeMap<SeatId, u64> {
        let asked = self.ask(&NOMINATIONS, seats);
        let default = u64::from(self.settings.nominations_per_seat);
        seats
            .iter()
            .map(|seat| {
                let n = asked.get(seat).copied().flatten();
                (*seat, n.map_or(default, |n| u64::try_from(n).unwrap_or(0)))
            })
            .collect()
    }

    /// Whether `seat` is dead and, under [`DeadAbilities::Count`], its abilities answer `query`
    /// for it with more than nothing.
    pub(super) fn granted_dead(&self, seat: SeatId, query: &Name) -> bool {
        self.settings.dead_abilities == DeadAbilities::Count
            && !shown_alive(self.state, seat)
            && self
                .ask(query, &[seat])
                .get(&seat)
                .copied()
                .flatten()
                .is_some_and(|n| n > 0)
    }

    /// Tells each living seat how many nominations it may make today, when abilities have changed
    /// that since it was last told, or from what the settings say.
    pub(super) fn tell_nominations(&mut self) {
        // Once the day's voting has resumed, the seats that may nominate were told so.
        if self.settings.kind != Kind::Nominate
            || self.day.done
            || self.day.resumed.is_some()
            || self.rules.is_none()
        {
            return;
        }
        let state = self.now();
        let this_day = self
            .history
            .iter()
            .rposition(|e| matches!(e, Event::PhaseEntered { .. }))
            .and_then(|at| self.history.get(at..))
            .unwrap_or_default();
        // The living, and the dead whose abilities give them nominations, which they're told of
        // even when it's what the settings say, since the dead nominate only by them.
        let dead: Vec<SeatId> = state
            .seats
            .iter()
            .copied()
            .filter(|s| !shown_alive(&state, *s) && self.granted_dead(*s, &NOMINATIONS))
            .collect();
        let alive: Vec<SeatId> = shown_living(&state).chain(dead.iter().copied()).collect();
        let allowed = self.nominations(&alive);
        for seat in alive {
            let told = this_day
                .iter()
                .chain(&self.events)
                .filter_map(|e| match e {
                    Event::Module { name, data, .. } if *name == NOMINATIONS_ALLOWED => Some(data),
                    _ => None,
                })
                .filter(|data| data.get(&SEAT) == Some(&Value::Seat(seat)))
                .filter_map(|data| data.get(&NOMINATIONS_KEY)?.as_int())
                .next_back()
                .map(|n| u64::try_from(n).unwrap_or(0));
            let told = match told {
                Some(n) => Some(n),
                None if dead.contains(&seat) => None,
                None => Some(u64::from(self.settings.nominations_per_seat)),
            };
            let allowed = allowed.get(&seat).copied().unwrap_or(0);
            if told != Some(allowed) {
                self.events.push(Event::Module {
                    module: VOTE,
                    name: NOMINATIONS_ALLOWED,
                    data: map([(SEAT, Value::Seat(seat)), (NOMINATIONS_KEY, int(allowed))]),
                    visibility: Visibility::seat(seat),
                });
            }
        }
    }

    /// Once the day's voting has resumed: the one seat with nominations left, if only one has.
    fn sole_nominator_left(&self) -> Option<SeatId> {
        let state = self.now();
        let mut left = state
            .seats
            .iter()
            .copied()
            .filter(|s| count(seat_fact(&state, *s, &AGAIN)) > 0);
        match (left.next(), left.next()) {
            (Some(seat), None) => Some(seat),
            _ => None,
        }
    }
}
