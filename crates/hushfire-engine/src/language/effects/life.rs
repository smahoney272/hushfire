//! Killing, and what a death sets off.

use crate::event::Event;
use crate::id::{Fact, Name, SeatId};
use crate::language::ast::Victim;
use crate::language::run::{Flow, Frame, Run};
use crate::language::{events, store};
use crate::layers::{Chooser as LookChooser, Look, Subject};
use crate::name;
use crate::value::Value;
use crate::visibility::Visibility;

impl Run<'_> {
    pub(super) fn kill(
        &mut self,
        f: &Frame,
        target: SeatId,
        cause: &Name,
        tier: i64,
        bypass: bool,
        hidden: Option<Victim>,
    ) -> Flow {
        if !store::alive(&self.state, target) {
            return Ok(());
        }
        let attempt = store::record([
            (name!("target"), Value::Seat(target)),
            (name!("attacker"), store::seat_value(f.me)),
            (name!("cause"), Value::Name(cause.clone())),
            (name!("tier"), Value::Int(tier)),
        ]);
        let Some(attempt) = self.intercept(f, &events::KILL_ATTEMPT, attempt)? else {
            return Ok(());
        };
        let Some(target) = attempt.get(&name!("target")).and_then(Value::as_seat) else {
            return Ok(());
        };
        let tier = attempt
            .get(&name!("tier"))
            .and_then(Value::as_int)
            .unwrap_or(tier);
        let blocked = !bypass && self.defence(target)? >= tier;
        let mut shown = attempt.as_map().cloned().unwrap_or_default();
        shown.insert(name!("blocked"), Value::Bool(blocked));
        self.raise(
            events::KILL_ATTEMPT,
            Value::Map(shown),
            Visibility::TruthOnly,
        )?;
        if blocked || !store::alive(&self.state, target) {
            return Ok(());
        }
        let death = store::record([
            (name!("victim"), Value::Seat(target)),
            (
                name!("attacker"),
                attempt
                    .get(&name!("attacker"))
                    .cloned()
                    .unwrap_or(Value::Unit),
            ),
            (
                name!("cause"),
                attempt.get(&name!("cause")).cloned().unwrap_or(Value::Unit),
            ),
        ]);
        let Some(victim) = hidden else {
            return self.die(f, death);
        };
        let cause = death.get(&name!("cause")).cloned().unwrap_or(Value::Unit);
        self.die(f, death)?;
        if store::alive(&self.state, target) {
            return Ok(());
        }
        // Nothing announces a death with this fact on it until something reveals it.
        let record = store::record([
            (name!("cause"), cause),
            (name!("victim"), Value::Name(victim.name())),
        ]);
        self.write(Subject::Seat(target), &store::HIDDEN_DEATH, record)?;
        if victim == Victim::Told {
            let dead = Value::Bool(false);
            self.commit(Event::Told {
                seat: target,
                about: Subject::Seat(target),
                fact: Fact(store::ALIVE),
                look: Look {
                    truth: dead.clone(),
                    shown: dead,
                    chosen_by: LookChooser::Truth,
                },
            })?;
        }
        Ok(())
    }

    /// A death the table decided on rather than an ability.
    pub(crate) fn put_to_death(&mut self, victim: SeatId, cause: &Name) -> Flow {
        let frame = self.game_frame();
        let death = store::record([
            (name!("victim"), Value::Seat(victim)),
            (name!("attacker"), Value::Unit),
            (name!("cause"), Value::Name(cause.clone())),
        ]);
        self.die(&frame, death)
    }

    /// Runs intercepts on a death, then commits it.
    pub(super) fn die(&mut self, f: &Frame, death: Value) -> Flow {
        let Some(death) = self.intercept(f, &events::DEATH, death)? else {
            return Ok(());
        };
        let Some(victim) = death.get(&name!("victim")).and_then(Value::as_seat) else {
            return Ok(());
        };
        if !store::alive(&self.state, victim) {
            // A seat put to death whose death was hidden: the table now learns of it, and the
            // truth keeps the first death.
            if store::hidden_death(&self.state, victim).is_some() {
                self.write(Subject::Seat(victim), &store::HIDDEN_DEATH, Value::Unit)?;
            }
            return Ok(());
        }
        self.write(Subject::Seat(victim), &store::ALIVE, Value::Bool(false))?;
        self.raise(events::DEATH, death, Visibility::TruthOnly)
    }
}
