//! What sets an ability going: a phase's edges, and a seat's or the game's own turn.

use crate::id::{Name, PhaseId, SeatId};
use crate::language::ast::{Edge, Trigger};
use crate::value::Value;

use super::{Copy, Flow, Frame, Holder, LangError, Run};

impl Run<'_> {
    pub(super) fn run_phase(&mut self, phase: &PhaseId, edge: &Edge) -> Flow {
        let n = self.counter(phase.as_str()).max(1);
        let first = n == 1;
        let mut due: Vec<(i64, i64, Holder, Copy)> = Vec::new();
        for copy in self.copies() {
            let Some(ability) = self.rules.abilities.get(&copy.ability) else {
                continue;
            };
            let Trigger::Phase {
                phase: p,
                edge: e,
                n: occurrence,
            } = &ability.trigger
            else {
                continue;
            };
            if p != phase || e != edge {
                continue;
            }
            let frame = self.frame(&copy, ability);
            if !self.occurs(&frame, occurrence, n)? {
                continue;
            }
            let order = &ability.options.order;
            let slot = if first { order.first } else { order.other };
            due.push((slot.unwrap_or(i64::MAX), order.tier, copy.holder, copy));
        }
        due.sort_by_key(|a| (a.0, a.1, a.2));
        for (_, _, _, copy) in due {
            self.fire_copy(&copy, Value::Unit)?;
        }
        self.run_deferred(phase, edge)
    }

    fn occurs(
        &self,
        frame: &Frame,
        occurrence: &crate::language::ast::Occurrence,
        n: i64,
    ) -> Flow<bool> {
        use crate::language::ast::Occurrence as O;
        Ok(match occurrence {
            O::Any => true,
            O::First => n == 1,
            O::NotFirst => n > 1,
            O::Nth(k) => n == *k,
            O::Every(k) => *k > 0 && n % k == 0,
            O::Is(e) => self.eval(frame, None, e)?.as_int() == Some(n),
        })
    }

    pub(super) fn act(&mut self, seat: SeatId, ability_id: &Name, even_if_dead: bool) -> Flow {
        let ability = self
            .rules
            .abilities
            .get(ability_id)
            .ok_or_else(|| LangError::UnknownAbility(ability_id.clone()))?;
        let Trigger::Act { window, .. } = &ability.trigger else {
            return Err(LangError::NotUsable(ability_id.clone()).into());
        };
        let in_window =
            window.as_str() == "any" || self.current_phase().is_some_and(|p| &p.0 == window);
        let copy = self
            .copies()
            .into_iter()
            .find(|c| c.holder == Holder::Seat(seat) && &c.ability == ability_id);
        let Some(copy) = copy.filter(|_| in_window) else {
            return Err(LangError::NotUsable(ability_id.clone()).into());
        };
        if !self.fire_held(&copy, Value::Unit, even_if_dead)? {
            return Err(LangError::NotUsable(ability_id.clone()).into());
        }
        Ok(())
    }

    pub(super) fn turn(
        &mut self,
        seat: SeatId,
        id: &Name,
        even_if_dead: bool,
        nth: usize,
        first: bool,
    ) -> Flow {
        let ability = self
            .rules
            .abilities
            .get(id)
            .ok_or_else(|| LangError::UnknownAbility(id.clone()))?;
        let copy = self
            .copies()
            .into_iter()
            .filter(|c| c.holder == Holder::Seat(seat) && &c.ability == id)
            .nth(nth)
            .ok_or_else(|| LangError::NotUsable(id.clone()))?;
        let Some(phase) = self.current_phase() else {
            return Err(LangError::NotUsable(id.clone()).into());
        };
        let due = match &ability.trigger {
            Trigger::Act { window, .. } => window.as_str() == "any" || *window == phase.0,
            Trigger::Phase { phase: p, edge, n } => {
                let count = self.counter(phase.as_str()).max(1);
                let frame = self.frame(&copy, ability);
                // An owed first night adds what runs on the first night to what runs tonight.
                *p == phase
                    && *edge == Edge::Start
                    && (self.occurs(&frame, n, count)?
                        || (first || copy.owed) && self.occurs(&frame, n, 1)?)
            }
            _ => return Err(LangError::NotUsable(id.clone()).into()),
        };
        if due {
            self.fire_held(&copy, Value::Unit, even_if_dead)?;
        }
        Ok(())
    }

    pub(super) fn game_turn(&mut self, id: &Name) -> Flow {
        let ability = self
            .rules
            .abilities
            .get(id)
            .ok_or_else(|| LangError::UnknownAbility(id.clone()))?;
        let copy = self
            .copies()
            .into_iter()
            .find(|c| c.holder == Holder::Game && &c.ability == id)
            .ok_or_else(|| LangError::NotUsable(id.clone()))?;
        let Trigger::Act { window, .. } = &ability.trigger else {
            return Err(LangError::NotUsable(id.clone()).into());
        };
        let due = window.as_str() == "any" || self.current_phase().is_some_and(|p| &p.0 == window);
        if due {
            self.fire_copy(&copy, Value::Unit)?;
        }
        Ok(())
    }
}
