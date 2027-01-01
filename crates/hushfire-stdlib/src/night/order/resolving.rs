//! Carrying out what was chosen as each slot closes.

use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::language::ast::Victim;
use hushfire_engine::language::run;
use hushfire_engine::language::store::{Boundary, hidden_death};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::{Others, Turn, Which, life_changed};
use crate::data::{end_timer, map};
use crate::day::is_alive;
use crate::night::record::{Firing, Held, News, Owed, Until};
use crate::night::schedule::Slot;
use crate::night::settings::{Fallback, KilledEarlier, NarratorChoices, Release, StepSpec};
use crate::night::{MODULE, NIGHT_ASKED, NIGHT_LEAST};

use super::options::ask_value;
use super::preparing::question;
use super::{ABILITY, Asked, Night, module_event, role_turns};

impl Night<'_> {
    /// Closes the open slot: resolves its steps, releases what's due, and opens the next. If a
    /// step needs the Narrator to decide something first, nothing resolves and the slot waits.
    pub(super) fn close(&mut self, slot: usize, rng: &mut DetRng) {
        let state = self.state.clone();
        let published = self.events.len();
        let record = self.record.clone();
        let before = rng.clone();
        match self.resolve_slot(slot, rng) {
            Ok(()) if self.too_soon(slot) || self.checks(slot, self.shown.as_deref()) => {
                let dying = self.dying();
                self.state = state;
                self.events.truncate(published);
                self.record = record;
                *rng = before;
                self.record.ready = true;
                self.record.dying = dying;
            }
            Ok(()) => {
                self.release(Until::Slot(slot), rng);
                self.open(slot.saturating_add(1), rng);
            }
            Err(asked) => {
                let (firing, prompt) = *asked;
                self.state = state;
                self.events.truncate(published);
                self.record = record;
                *rng = before;
                let seat = match prompt.asked {
                    run::Asked::Seat(seat) => Some(seat),
                    // The pack's checks keep teams out of night turns.
                    run::Asked::Team(_) | run::Asked::Facilitator => None,
                };
                let ask = ask_value(Some(&prompt));
                let by = prompt.key.holder;
                let asking = Some((firing, question(prompt)));
                // A seat is told once, however often the slot is closed while it waits.
                let again = self.record.asking == asking && self.record.asked == seat;
                if let (Some(seat), false) = (seat, again) {
                    let ability = asking.as_ref().map(|(f, _)| f.ability.clone());
                    self.publish(module_event(
                        NIGHT_ASKED,
                        map([
                            (name!("by"), by.map_or(Value::Unit, Value::Seat)),
                            (name!("seat"), Value::Seat(seat)),
                            (ABILITY, ability.map_or(Value::Unit, Value::Name)),
                            (name!("ask"), ask),
                        ]),
                        Visibility::seat(seat),
                    ));
                }
                self.record.asking = asking;
                self.record.asked = seat;
            }
        }
    }

    /// Whether closing this slot would end the night before its least length is up.
    fn too_soon(&self, slot: usize) -> bool {
        let last = slot.saturating_add(1) >= self.record.slots.len();
        last && self.state.deadlines.contains_key(&NIGHT_LEAST)
    }

    /// Ends the night with its deaths left for the Narrator to tell, once they've been shown them.
    pub(super) fn hold_deaths(
        &mut self,
        slot: usize,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if !self.record.ready || self.record.dying.is_empty() {
            return Err(Refusal(name!("not-now")));
        }
        self.holds = true;
        self.stop_waiting();
        self.close_checked(slot, args, rng)
    }

    /// Goes on from what the night was waiting for: its least length, or the Narrator's look at its deaths.
    pub(super) fn stop_waiting(&mut self) {
        if self.record.ready {
            self.shown = Some(self.record.dying.clone());
        }
        if self.record.ready
            && let Some(timer) = end_timer(&self.state, MODULE, NIGHT_LEAST)
        {
            self.publish(timer);
        }
    }

    /// Resolves the slot's steps: priority tier, then the pack's order. Seat order breaks ties
    /// within a step.
    fn resolve_slot(&mut self, slot: usize, rng: &mut DetRng) -> Result<(), Asked> {
        let mut steps = match self.record.slots.get(slot) {
            Some(Slot::Steps(steps)) => steps.clone(),
            Some(Slot::Planning) | None => Vec::new(),
        };
        steps.sort_by_key(|s| {
            (
                self.settings
                    .steps
                    .get(*s)
                    .map_or(i64::MAX, |st| st.priority),
                *s,
            )
        });
        for step in steps {
            self.resolve(slot, step, rng)?;
        }
        if slot.saturating_add(1) == self.record.slots.len() {
            self.run_rules(rng)?;
        }
        Ok(())
    }

    /// Runs the night's rules as the game's own turns, as its last slot closes (ADR 0032). What
    /// they tell players comes out at dawn.
    fn run_rules(&mut self, rng: &mut DetRng) -> Result<(), Asked> {
        let Some(rules) = self.rules else {
            return Ok(());
        };
        for id in self.settings.rules.clone() {
            let firing = Firing {
                wake: None,
                ability: id.clone(),
                copy: 0,
            };
            let narrator = match self.settings.narrator {
                NarratorChoices::Ask => Some(
                    self.record
                        .decisions
                        .get(&firing)
                        .cloned()
                        .unwrap_or_default(),
                ),
                NarratorChoices::Defaults => None,
            };
            let turn = self.with_table(rules, |table| table.game_turn(&id, narrator.as_ref(), rng));
            match turn {
                Turn::Done(events) => self.take(events, Until::Dawn),
                Turn::Asks(prompt) => return Err(Box::new((firing, *prompt))),
            }
        }
        Ok(())
    }

    fn resolve(&mut self, slot: usize, step_index: usize, rng: &mut DetRng) -> Result<(), Asked> {
        // Each turn once: a group's through its first member. Seat order breaks ties.
        let mut turns: Vec<usize> = (0..self.record.woken.len())
            .filter(|&at| {
                let here = self.record.woken.get(at).map(|w| w.step) == Some(Some(step_index));
                here && self.record.leader(at) == at
            })
            .collect();
        turns.sort_by_key(|&at| self.record.woken.get(at).map(|w| w.seat));
        for at in turns {
            let Some(wake) = self.record.woken.get(at).cloned() else {
                continue;
            };
            let Some(source) = wake
                .source()
                .and_then(|s| self.settings.steps.get(s))
                .cloned()
            else {
                continue;
            };
            let mut actors: Vec<SeatId> = if wake.group {
                self.record.group(at)
            } else {
                vec![wake.seat]
            };
            let until = match source.release {
                Release::SlotEnd => Until::Slot(slot),
                Release::Dawn => Until::Dawn,
            };
            // A dead actor whose death isn't public was killed tonight, unless its death is
            // hidden and it wasn't told: that one plays on, malfunctioning (ADR 0040). One whose
            // death is public was woken for abilities that work while dead.
            if source.killed_earlier == KilledEarlier::Stops {
                let dead = self.publicly_dead();
                actors.retain(|seat| {
                    is_alive(&self.state, *seat)
                        || dead.contains(seat)
                        || hidden_death(&self.state, *seat) == Some(Victim::NotTold)
                });
                if actors.is_empty() {
                    continue;
                }
            }
            let chosen = self
                .record
                .choices
                .iter()
                .find(|c| c.wake == at)
                .map(|c| c.target.clone());
            let choice = chosen.unwrap_or_else(|| self.fallback(source.fallback, &actors, rng));
            // Copies owed a first night have it in this turn.
            let copies: Vec<(SeatId, Owed)> = actors.first().map_or_default(|actor| {
                let owed = self.owed_copies(*actor, &source.role, true).into_iter();
                owed.map(|ability| (*actor, Owed::Copy(ability))).collect()
            });
            self.act(&source, at, &actors, &choice, until, rng)?;
            let owed: Vec<(SeatId, Owed)> = if wake.group {
                self.record.group_wakes(at)
            } else {
                vec![at]
            }
            .into_iter()
            .filter_map(|w| self.record.woken.get(w))
            .filter(|w| w.first)
            .map(|w| (w.seat, Owed::Role(source.role.clone())))
            .chain(copies)
            .collect();
            for first in owed {
                if !self.record.firsts.contains(&first) {
                    self.record.firsts.push(first);
                }
            }
        }
        Ok(())
    }

    /// Runs a turn's abilities with the choice made: the copy it names, or every copy the actor
    /// holds. Seats acting together act through the first of them, with its first copy.
    pub(super) fn act(
        &mut self,
        source: &StepSpec,
        at: usize,
        actors: &[SeatId],
        choice: &Value,
        until: Until,
        rng: &mut DetRng,
    ) -> Result<(), Asked> {
        let (Some(rules), Some(actor), Some(wake)) = (
            self.rules,
            actors.first(),
            self.record.woken.get(at).cloned(),
        ) else {
            return Ok(());
        };
        let even_if_dead = self.even_if_dead(source, *actor);
        for ability in role_turns(rules, &source.role, self.phase) {
            let copies = match wake.copy {
                Some(copy) => copy..copy.saturating_add(1),
                None if wake.group => 0..1,
                None => 0..self.copies(rules, *actor, &ability.id),
            };
            for copy in copies {
                let firing = Firing {
                    wake: Some(at),
                    ability: ability.id.clone(),
                    copy,
                };
                let which = Which {
                    copy,
                    first: wake.first,
                };
                // What the seats asked and the Narrator have answered so far (ADR 0039).
                let mut given = self
                    .record
                    .decisions
                    .get(&firing)
                    .cloned()
                    .unwrap_or_default();
                loop {
                    let others = Others::Asked {
                        given: &given,
                        narrator: self.settings.narrator == NarratorChoices::Ask,
                    };
                    let mut after = rng.clone();
                    let turn = self.with_table(rules, |table| {
                        table.turn(
                            *actor,
                            &ability.id,
                            which,
                            choice,
                            even_if_dead,
                            others,
                            &mut after,
                        )
                    });
                    match turn {
                        Turn::Done(events) => {
                            *rng = after;
                            self.take(events, until);
                            break;
                        }
                        Turn::Asks(prompt) => {
                            // An answer the Narrator prepared does while the question is the same. Each is
                            // used once, so this ends.
                            let ready = self.prepared(&wake, &firing, &prompt);
                            let ready = ready.filter(|_| !given.0.contains_key(&prompt.key));
                            let Some(answer) = ready else {
                                return Err(Box::new((firing, *prompt)));
                            };
                            given.0.insert(prompt.key, answer);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Ends whatever lasts until this boundary. What players learn from it comes out when
    /// everything is released.
    pub(super) fn pass(&mut self, boundary: Boundary, rng: &mut DetRng) {
        if let Some(rules) = self.rules {
            let events = self.with_table(rules, |table| table.expire(boundary, rng));
            self.take(events, Until::Dawn);
        }
    }

    /// Takes what an ability did. Changes to the truth and appearance layers happen at once, so
    /// later steps see them. What players learn waits for the release point.
    pub(super) fn take(&mut self, events: Vec<Event>, until: Until) {
        for event in events {
            let life = life_changed(&event).map(News::Life);
            if event.visibility() == Visibility::TruthOnly {
                self.publish(event);
            } else {
                let news = News::Event(event);
                self.record.held.push(Held { until, news });
            }
            let life = life.map(|news| Held { until, news });
            let new = life.filter(|held| !self.record.held.contains(held));
            self.record.held.extend(new);
        }
    }

    fn fallback(&self, fallback: Fallback, actors: &[SeatId], rng: &mut DetRng) -> Value {
        match fallback {
            Fallback::None => Value::Unit,
            Fallback::Random => {
                let dead = self.publicly_dead();
                let candidates: Vec<SeatId> = self
                    .state
                    .seats
                    .iter()
                    .copied()
                    .filter(|s| !actors.contains(s) && !dead.contains(s))
                    .collect();
                rng.choose(&candidates)
                    .copied()
                    .map_or(Value::Unit, Value::Seat)
            }
        }
    }
}
