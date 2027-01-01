//! What waits and what runs out: steps deferred to a later phase, and marks and grants that expire.

use crate::id::{PhaseId, SeatId};
use crate::language::ast::{Edge, Later, Until};
use crate::language::store;
use crate::language::store::Boundary;
use crate::layers::Subject;
use crate::value::Value;

use super::body::{after_body, step_at, step_until};
use super::{Copy, Flow, Frame, Holder, LangError, Run};

impl Run<'_> {
    /// Runs `after` bodies that are due at this boundary.
    pub(super) fn run_deferred(&mut self, phase: &PhaseId, edge: &Edge) -> Flow {
        let all = store::list(&self.state, Subject::Game, &store::DEFERRED);
        let now = self.counter("phase");
        let (due, keep): (Vec<_>, Vec<_>) = all.into_iter().partition(|d| {
            let ready = store::field(d, &store::F_STAMP)
                .as_int()
                .is_none_or(|min| now >= min);
            let at_phase = ready && store::field(d, &store::F_PHASE).as_name() == Some(&phase.0);
            let step = store::field(d, &store::F_STEP).as_name();
            match edge {
                Edge::Start => at_phase && step.is_none(),
                Edge::Step(s) => at_phase && step == Some(s),
                Edge::End => false,
            }
        });
        if due.is_empty() {
            return Ok(());
        }
        self.write(Subject::Game, &store::DEFERRED, Value::List(keep))?;
        for d in due {
            let Some(ability_id) = store::field(&d, &store::F_ABILITY).as_name().cloned() else {
                continue;
            };
            let Some(ability) = self.rules.abilities.get(&ability_id).cloned() else {
                continue;
            };
            let site = store::site_from(store::field(&d, &store::F_SITE));
            let holder = store::field(&d, &store::F_HOLDER)
                .as_seat()
                .map_or(Holder::Game, Holder::Seat);
            let copy = Copy {
                ability: ability_id.clone(),
                holder,
                source: store::field(&d, &store::F_SOURCE).as_seat(),
                team: None,
                borrowed: None,
                believed: false,
                granted: false,
                owed: false,
            };
            if !self.spend()? {
                break;
            }
            let mut frame = self.frame(&copy, &ability);
            frame.me = store::field(&d, &store::F_ME).as_seat();
            frame.healthy = self.healthy(holder, None)?;
            frame.event = store::field(&d, &store::F_EVENT).clone();
            if let Some(env) = store::field(&d, &store::F_ENV).as_map() {
                frame.env.clone_from(env);
            }
            let body = after_body(&ability.body, &site)
                .ok_or_else(|| LangError::BadSite(ability_id.clone()))?;
            frame.site = site;
            self.steps(&mut frame, body)?;
        }
        Ok(())
    }

    /// Defers the rest of a body.
    pub(crate) fn defer(&mut self, frame: &Frame, when: &Later) -> Flow {
        // The phase counter must have reached `min`: the same phase for a later step, the next
        // phase entered for `next`.
        let now = self.counter("phase");
        let (phase, step, min) = match when {
            Later::Step(s) => (self.current_phase().map(|p| p.0), Some(s.clone()), now),
            Later::Next { phase, step } => (Some(phase.0.clone()), step.clone(), now + 1),
        };
        let mut list = store::list(&self.state, Subject::Game, &store::DEFERRED);
        list.push(store::record([
            (store::F_ABILITY, Value::Name(frame.ability.clone())),
            (store::F_HOLDER, store::seat_value(frame.holder.seat())),
            (store::F_SOURCE, store::seat_value(frame.src)),
            (store::F_ME, store::seat_value(frame.me)),
            (store::F_SITE, store::site_value(&frame.site)),
            (store::F_ENV, Value::Map(frame.env.clone())),
            (store::F_EVENT, frame.event.clone()),
            (store::F_PHASE, phase.map_or(Value::Unit, Value::Name)),
            (store::F_STEP, step.map_or(Value::Unit, Value::Name)),
            (store::F_STAMP, Value::Int(min)),
        ]));
        self.write(Subject::Game, &store::DEFERRED, Value::List(list))
    }

    /// Removes records that expire at a boundary.
    pub(super) fn expire(&mut self, boundary: &Boundary) -> Flow {
        self.remove_where(|_, rec| store::expires_at(store::field(rec, &store::F_UNTIL), boundary))
    }

    /// Removes records whose source died or lost the ability, whose holder died, or whose
    /// condition came true.
    pub(super) fn sweep(&mut self) -> Flow {
        let snapshot = self.clone();
        self.remove_where(move |holder, rec| {
            let until = store::field(rec, &store::F_UNTIL);
            let source = store::field(rec, &store::F_SOURCE).as_seat();
            match store::until_kind(until) {
                Some("source-dead") => source.is_some_and(|s| !store::alive(&snapshot.state, s)),
                Some("holder-dead") => holder.is_some_and(|s| !store::alive(&snapshot.state, s)),
                Some("source-loses-ability") => {
                    let ability = store::field(rec, &store::F_ABILITY).as_name();
                    match (source, ability) {
                        (Some(s), Some(a)) => !snapshot.holds(s, a),
                        _ => false,
                    }
                }
                Some("cond") => snapshot.until_cond_holds(rec).unwrap_or(false),
                _ => false,
            }
        })
    }

    fn until_cond_holds(&self, rec: &Value) -> Flow<bool> {
        let Some(id) = store::field(rec, &store::F_ABILITY).as_name() else {
            return Ok(false);
        };
        let Some(ability) = self.rules.abilities.get(id) else {
            return Ok(false);
        };
        let site = store::site_from(store::field(rec, &store::F_SITE));
        let Some(Until::Cond(cond)) = step_at(&ability.body, &site).and_then(step_until) else {
            return Ok(false);
        };
        let copy = Copy {
            ability: id.clone(),
            holder: store::field(rec, &store::F_SOURCE)
                .as_seat()
                .map_or(Holder::Game, Holder::Seat),
            source: store::field(rec, &store::F_SOURCE).as_seat(),
            team: None,
            borrowed: None,
            believed: false,
            granted: false,
            owed: false,
        };
        let frame = self.frame(&copy, ability);
        self.test(&frame, None, cond)
    }

    /// Removes stored records, on every seat and the game, that `gone` picks out.
    fn remove_where(&mut self, gone: impl Fn(Option<SeatId>, &Value) -> bool) -> Flow {
        let mut subjects = vec![Subject::Game];
        subjects.extend(self.state.seats.iter().map(|s| Subject::Seat(*s)));
        for subject in subjects {
            let seat = match subject {
                Subject::Seat(s) => Some(s),
                Subject::Game => None,
            };
            for fact in [
                &store::MARKERS,
                &store::GRANTED,
                &store::PRESENTED,
                &store::REVEALS,
            ] {
                let list = store::list(&self.state, subject, fact);
                let kept: Vec<Value> = list.iter().filter(|r| !gone(seat, r)).cloned().collect();
                if kept.len() != list.len() {
                    self.write(subject, fact, Value::List(kept))?;
                    if *fact == store::PRESENTED
                        && let Some(s) = seat
                    {
                        self.sync_appearance_all(s)?;
                    }
                }
            }
        }
        let channels = store::map(&self.state, Subject::Game, &store::CHANNELS);
        let mut changed = Vec::new();
        let mut kept = channels.clone();
        for (name, rec) in &channels {
            if store::field(rec, &store::F_OPEN).as_bool() == Some(true) && gone(None, rec) {
                let mut rec = rec.clone();
                if let Value::Map(m) = &mut rec {
                    m.insert(store::F_OPEN, Value::Bool(false));
                }
                kept.insert(name.clone(), rec);
                changed.push(name.clone());
            }
        }
        if !changed.is_empty() {
            self.write(Subject::Game, &store::CHANNELS, Value::Map(kept))?;
            for name in changed {
                self.announce_channel(&name, false)?;
            }
        }
        Ok(())
    }
}
