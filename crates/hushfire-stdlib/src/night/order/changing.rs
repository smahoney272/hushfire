//! Changing what's left of tonight
//! ([ADR 0077](../../../../../docs/adr/0077-changing-tonights-order.md)).

use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map};
use crate::night::schedule::Slot;
use crate::night::{CHANGE_NIGHT, MODULE, NIGHT_CHANGED, PACE_CHANGED, SET_PACE};

use super::options::distinct;
use super::{Night, module_event};

/// The Narrator's command that keeps the slots still to come numbered `order`, in that order,
/// while `slot` is open.
#[must_use]
pub fn change_night(slot: u32, order: &[u32]) -> Input {
    let number = |n: u32| Value::Int(i64::from(n));
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: MODULE,
        action: CHANGE_NIGHT,
        args: map([
            (name!("slot"), number(slot)),
            (
                name!("order"),
                Value::List(order.iter().copied().map(number).collect()),
            ),
        ]),
    })
}

/// The Narrator's command that says whether roles choose at the same time where they can.
#[must_use]
pub fn set_pace(parallel: bool) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: MODULE,
        action: SET_PACE,
        args: Value::Bool(parallel),
    })
}

impl Night<'_> {
    /// Sets whether roles choose at the same time where they can, from the next night on.
    pub(super) fn set_pace(&mut self, args: &Value) -> Result<(), Refusal> {
        let parallel = args.as_bool().ok_or(Refusal(name!("bad-args")))?;
        if self.record.parallel.unwrap_or(self.settings.parallel) == parallel {
            return Err(Refusal(name!("no-change")));
        }
        self.record.parallel = Some(parallel);
        self.events.push(module_event(
            PACE_CHANGED,
            map([(name!("parallel"), Value::Bool(parallel))]),
            Visibility::Public,
        ));
        Ok(())
    }

    /// Keeps the slots still to come that `args` lists, in its order, and leaves out the rest.
    pub(super) fn change(&mut self, open: usize, args: &Value) -> Result<(), Refusal> {
        let index = |v: &Value| v.as_int().and_then(|n| usize::try_from(n).ok());
        // The slot number guards against a change made just as the slot closed.
        if args.get(&name!("slot")).and_then(index) != Some(open) {
            return Err(Refusal(name!("stale-slot")));
        }
        let bad = || Refusal(name!("bad-args"));
        let order = args.get(&name!("order")).and_then(Value::as_list);
        let order = order.filter(|order| distinct(order)).ok_or_else(bad)?;
        let first = open.saturating_add(1);
        let kept: Vec<Slot> = order
            .iter()
            .map(|n| {
                let at = index(n).filter(|at| *at >= first)?;
                self.record.slots.get(at).cloned()
            })
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        let before = self
            .record
            .slots
            .split_off(first.min(self.record.slots.len()));
        if kept == before {
            return Err(Refusal(name!("no-change")));
        }
        let skipped: Vec<Slot> = before.into_iter().filter(|s| !kept.contains(s)).collect();
        self.record.slots.extend(kept.iter().cloned());
        let event = module_event(
            NIGHT_CHANGED,
            map([
                (name!("skipped"), self.roles_in(&skipped)),
                (name!("next"), self.roles_in(&kept)),
                (name!("slots"), int(self.record.slots.len())),
            ]),
            Visibility::Public,
        );
        self.events.push(event);
        Ok(())
    }

    /// The roles that wake in these slots, in order.
    fn roles_in(&self, slots: &[Slot]) -> Value {
        let steps = slots.iter().flat_map(|slot| match slot {
            Slot::Planning => &[][..],
            Slot::Steps(steps) => steps,
        });
        let roles = steps.filter_map(|step| self.settings.steps.get(*step));
        Value::List(roles.map(|step| Value::Name(step.role.clone())).collect())
    }
}
