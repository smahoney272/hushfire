//! How often an ability may be used, and the cascade's own limit.

use crate::language::ast::{Limit, Period};
use crate::language::store;
use crate::value::Value;

use super::{CASCADE_BUDGET, Flow, Frame, Run};

impl Run<'_> {
    /// Spends one unit of the cascade budget. Returns false, once, after logging the stop, when
    /// none is left.
    pub(super) fn spend(&mut self) -> Flow<bool> {
        if self.stopped {
            return Ok(false);
        }
        if self.fired_count >= CASCADE_BUDGET {
            self.stop()?;
            return Ok(false);
        }
        self.fired_count += 1;
        self.fires += 1;
        Ok(true)
    }

    pub(super) fn limit_allows(&self, frame: &Frame, limit: Option<&Limit>) -> bool {
        let Some(limit) = limit else { return true };
        let vars = self.ability_vars(frame);
        let stamp = self.period_stamp(limit.per);
        let used = if vars.get(&store::F_USED_AT).and_then(Value::as_int) == Some(stamp) {
            vars.get(&store::F_USED)
                .and_then(Value::as_int)
                .unwrap_or(0)
        } else {
            0
        };
        if used >= i64::from(limit.uses) {
            return false;
        }
        if limit.cooldown > 0
            && let Some(last) = vars.get(&store::F_LAST_USE).and_then(Value::as_int)
            && self.counter("phase") - last <= i64::from(limit.cooldown)
        {
            return false;
        }
        let n = self.current_phase().map_or(0, |p| self.counter(p.as_str()));
        limit.from.is_none_or(|f| n >= f) && limit.until.is_none_or(|u| n <= u)
    }

    pub(super) fn count_use(&mut self, frame: &Frame, limit: Option<&Limit>) -> Flow {
        let Some(limit) = limit else { return Ok(()) };
        if self.dry {
            return Ok(());
        }
        let mut vars = self.ability_vars(frame);
        let stamp = self.period_stamp(limit.per);
        let used = if vars.get(&store::F_USED_AT).and_then(Value::as_int) == Some(stamp) {
            vars.get(&store::F_USED)
                .and_then(Value::as_int)
                .unwrap_or(0)
        } else {
            0
        };
        vars.insert(store::F_USED, Value::Int(used.saturating_add(1)));
        vars.insert(store::F_USED_AT, Value::Int(stamp));
        vars.insert(store::F_LAST_USE, Value::Int(self.counter("phase")));
        self.set_ability_vars(frame, vars)
    }

    fn period_stamp(&self, period: Period) -> i64 {
        match period {
            Period::Game => 0,
            Period::Day => self.counter("day"),
            Period::Night => self.counter("night"),
            Period::Phase => self.counter("phase"),
        }
    }
}
