//! What abilities do in answer to each other: intercepts, and the events and conditions they hear.

use crate::id::Name;
use crate::language::ast::{Rearm, Trigger};
use crate::language::store;
use crate::layers::Subject;
use crate::value::Value;

use super::{Copy, Flow, Frame, Holder, LangError, MAX_NESTING, Pending, Run, event_name};

impl Run<'_> {
    /// Runs intercepts on a pending event. Returns its data afterwards, or `None` if cancelled.
    pub(crate) fn intercept(
        &mut self,
        parent: &Frame,
        event: &Name,
        data: Value,
    ) -> Flow<Option<Value>> {
        if self.pending.len() >= MAX_NESTING {
            self.stop()?;
            return Ok(Some(data));
        }
        let id = self.pending_ids;
        self.pending_ids += 1;
        let index = self.pending.len();
        self.pending.push(Pending {
            data,
            cancelled: false,
        });
        let mut listeners: Vec<(i64, i64, Name, Holder, Copy)> = Vec::new();
        for copy in self.copies() {
            let Some(a) = self.rules.abilities.get(&copy.ability) else {
                continue;
            };
            if let Trigger::Intercept { event: e, .. } = &a.trigger
                && e == event
            {
                let o = &a.options.order;
                listeners.push((o.layer, o.tier, a.id.clone(), copy.holder, copy));
            }
        }
        listeners.sort_by(|a, b| (a.0, a.1, &a.2, a.3).cmp(&(b.0, b.1, &b.2, b.3)));
        for (_, _, _, _, copy) in listeners {
            if self.pending.get(index).is_none_or(|p| p.cancelled) {
                break;
            }
            // An intercept never sees an event it has already handled.
            if !self
                .intercepted
                .insert((copy.ability.clone(), copy.holder, id))
            {
                continue;
            }
            let Some(ability) = self.rules.abilities.get(&copy.ability).cloned() else {
                continue;
            };
            if let Some(seat) = copy.holder.seat()
                && store::acts_dead(&self.state, seat)
                && !ability.options.flags.dead_ok
            {
                continue;
            }
            if self.stopped(copy.holder) {
                continue;
            }
            let current = self
                .pending
                .get(index)
                .map_or(Value::Unit, |p| p.data.clone());
            let mut frame = self.frame(&copy, &ability);
            frame.event = current;
            frame.pending = Some(index);
            frame.used = parent.used;
            frame.healthy = self.copy_healthy(&copy, None)?;
            let ability = self.effective(&ability, &frame)?;
            if let Trigger::Intercept {
                filter: Some(f), ..
            } = &ability.trigger
                && !self.test(&frame, None, f)?
            {
                continue;
            }
            if let Some(g) = &ability.guard
                && !self.test(&frame, None, g)?
            {
                continue;
            }
            if !self.limit_allows(&frame, ability.options.limit.as_ref()) || !self.spend()? {
                continue;
            }
            self.run_ability(&ability, frame)?;
        }
        let done = self.pending.pop().ok_or(LangError::NothingPending)?;
        self.pending.truncate(index);
        Ok((!done.cancelled).then_some(done.data))
    }

    /// Fires event abilities for undispatched events and `when` abilities whose condition
    /// turned true, until nothing more fires or the budget runs out.
    pub(super) fn cascade(&mut self) -> Flow {
        loop {
            while self.dispatched < self.events.len() {
                let index = self.dispatched;
                self.dispatched += 1;
                let Some(event) = self.events.get(index).cloned() else {
                    break;
                };
                let Some((name, data)) = event_name(&event) else {
                    continue;
                };
                for copy in self.copies() {
                    let Some(a) = self.rules.abilities.get(&copy.ability) else {
                        continue;
                    };
                    let Trigger::Event { event: e, filter } = &a.trigger else {
                        continue;
                    };
                    if *e != name {
                        continue;
                    }
                    let mut frame = self.frame(&copy, a);
                    frame.event = data.clone();
                    if let Some(f) = filter
                        && !self.test(&frame, None, f)?
                    {
                        continue;
                    }
                    // Each copy fires at most once for each event.
                    if self
                        .fired
                        .insert((copy.ability.clone(), copy.holder, index))
                    {
                        self.fire_copy(&copy, data.clone())?;
                    }
                }
            }
            self.sweep()?;
            if !self.whens()? || self.stopped {
                break;
            }
        }
        if !self.dry {
            self.refresh_reveals()?;
        }
        Ok(())
    }

    /// Fires `when` abilities whose condition turned from false to true. Returns whether any
    /// fired.
    fn whens(&mut self) -> Flow<bool> {
        let mut state = store::list(&self.state, Subject::Game, &store::WHEN);
        let before = state.clone();
        let mut to_fire = Vec::new();
        for copy in self.copies() {
            let Some(a) = self.rules.abilities.get(&copy.ability) else {
                continue;
            };
            let Trigger::When { cond, rearm } = &a.trigger else {
                continue;
            };
            let frame = self.frame(&copy, a);
            let now = self.test(&frame, None, cond)?;
            let key = store::record([
                (store::F_ABILITY, Value::Name(a.id.clone())),
                (store::F_HOLDER, store::seat_value(copy.holder.seat())),
            ]);
            let entry = state
                .iter_mut()
                .find(|e| store::field(e, &store::F_KEY) == &key);
            let (last, spent) = entry.as_ref().map_or((false, false), |e| {
                (
                    store::field(e, &store::F_LAST).as_bool() == Some(true),
                    store::field(e, &store::F_SPENT).as_bool() == Some(true),
                )
            });
            let fires = now && !last && !(spent && *rearm == Rearm::Once);
            let record = store::record([
                (store::F_KEY, key),
                (store::F_LAST, Value::Bool(now)),
                (store::F_SPENT, Value::Bool(spent || fires)),
            ]);
            match entry {
                Some(e) => *e = record,
                None => state.push(record),
            }
            if fires {
                to_fire.push(copy);
            }
        }
        if state != before {
            self.write(Subject::Game, &store::WHEN, Value::List(state))?;
        }
        let mut any = false;
        for copy in to_fire {
            any |= self.fire_copy(&copy, Value::Unit)?;
        }
        Ok(any)
    }
}
