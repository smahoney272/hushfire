//! Letting players know: results at their release points, and the news at dawn.

use hushfire_engine::event::Event;
use hushfire_engine::language::events;
use hushfire_engine::language::store::{Boundary, F_FIRST_NIGHT};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::view::DeathNews;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::{announce_life, death_announced};
use crate::data::{end_timer, map};
use crate::night::record::{Held, News, Owed, Until};
use crate::night::{DAWN, MODULE, NIGHT_TIMER};

use super::{ABILITY, FIRST_NIGHTS_FACT, GRANTED_FACT, Night, module_event};

impl Night<'_> {
    /// Publishes every held result whose release point has come, in the order held: those held
    /// for `now`, or everything at dawn. Each death told raises `death-told`, and what abilities
    /// hearing it do is released at once.
    pub(super) fn release(&mut self, now: Until, rng: &mut DetRng) {
        // Each round tells a death, so a round for each seat is enough unless abilities keep
        // bringing seats back. Whatever is left is released, but nothing hears it.
        let mut rounds = self.state.seats.len();
        loop {
            let (due, later): (Vec<Held>, Vec<Held>) = std::mem::take(&mut self.record.held)
                .into_iter()
                .partition(|h| now == Until::Dawn || h.until == now);
            self.record.held = later;
            if due.is_empty() {
                return;
            }
            let mut told = Vec::new();
            for held in due {
                let events = match held.news {
                    News::Event(event) => vec![event],
                    // Everyone learns of it once the Narrator says.
                    News::Life(seat) if self.holds && self.untold(seat) => Vec::new(),
                    News::Life(seat) => {
                        announce_life(&self.state, seat, self.settings.reveal.as_ref())
                    }
                };
                for event in events {
                    told.extend(death_announced(&event).map(events::death_told));
                    self.publish(event);
                }
            }
            let Some(rules) = self.rules.filter(|_| !told.is_empty()) else {
                return;
            };
            for event in &told {
                // The engine reports an event that doesn't fit when it applies it.
                let _ = self.state.apply(event, self.at);
            }
            let done = match rounds.checked_sub(1) {
                Some(left) => {
                    rounds = left;
                    self.with_table(rules, |table| table.hear(told.clone(), rng))
                }
                None => Vec::new(),
            };
            self.events.extend(told);
            self.take(done, now);
        }
    }

    pub(super) fn dawn(&mut self, rng: &mut DetRng) {
        self.pass(Boundary::PhaseEnd, rng);
        self.pass(Boundary::Dawn, rng);
        self.holds |= self.deaths() == DeathNews::ByHand;
        self.release(Until::Dawn, rng);
        // A seat that has had an owed first night is owed it no longer.
        for (seat, owed) in std::mem::take(&mut self.record.firsts) {
            let subject = Subject::Seat(seat);
            let (fact, value) = match owed {
                Owed::Role(role) => {
                    let owed = self.state.truth.get(subject, &FIRST_NIGHTS_FACT);
                    let mut owed = owed.and_then(Value::as_list).unwrap_or_default().to_vec();
                    owed.retain(|r| *r != Value::Name(role.clone()));
                    (FIRST_NIGHTS_FACT, owed)
                }
                Owed::Copy(ability) => {
                    let copies = self.state.truth.get(subject, &GRANTED_FACT);
                    let mut copies = copies.and_then(Value::as_list).unwrap_or_default().to_vec();
                    for copy in &mut copies {
                        if let Value::Map(fields) = copy
                            && fields.get(&ABILITY) == Some(&Value::Name(ability.clone()))
                        {
                            fields.remove(&F_FIRST_NIGHT);
                        }
                    }
                    (GRANTED_FACT, copies)
                }
            };
            self.publish(Event::TruthSet {
                subject,
                fact,
                value: Value::List(value),
            });
        }
        if let Some(timer) = end_timer(&self.state, MODULE, NIGHT_TIMER) {
            self.publish(timer);
        }
        self.record.slot = None;
        self.record.ready = false;
        self.record.dying.clear();
        self.record.prepared.clear();
        self.record.woken.clear();
        self.record.choices.clear();
        self.events.push(module_event(
            DAWN,
            map([(name!("night"), Value::Int(i64::from(self.record.night)))]),
            Visibility::Public,
        ));
    }
}
