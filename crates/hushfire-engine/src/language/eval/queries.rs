//! Asking abilities' statics, and whether the ability that answers is healthy.

use crate::id::{Name, SeatId};
use crate::language::ast::{Trigger, Victim};
use crate::language::rules::{Combine, QueryDecl};
use crate::language::run::{Flow, Holder, Run};
use crate::language::store;
use crate::layers::Subject;
use crate::value::Value;

use super::{DEFENCE, HEALTHY};

impl Run<'_> {
    /// Answers a query from the contributions of active statics in layers below `cap`.
    pub(crate) fn query(&self, query: &Name, args: &Value, cap: Option<i64>) -> Flow<Value> {
        let decl = self.query_decl(query);
        let mut contributions: Vec<((i64, Name, Holder), Value)> = Vec::new();
        for copy in self.copies() {
            let Some(ability) = self.rules.abilities.get(&copy.ability) else {
                continue;
            };
            let Trigger::Static {
                query: q,
                filter,
                value,
            } = &ability.trigger
            else {
                continue;
            };
            let layer = ability.options.order.layer;
            if q != query || cap.is_some_and(|c| layer >= c) {
                continue;
            }
            if let Some(seat) = copy.holder.seat()
                && store::acts_dead(&self.state, seat)
                && !ability.options.flags.dead_ok
            {
                continue;
            }
            if self.stopped(copy.holder) {
                continue;
            }
            // A malfunctioning ability's statics are switched off, and an ability held only in
            // belief always malfunctions. For the health query itself only the marker counts, so
            // the query never asks itself.
            let healthy = if copy.believed {
                false
            } else if *query == HEALTHY {
                !self.has_malfunction(copy.holder)
            } else {
                self.healthy(copy.holder, Some(layer))?
            };
            if !healthy {
                continue;
            }
            let mut frame = self.frame(&copy, ability);
            frame.args = args.clone();
            frame.cap = Some(layer);
            if let Some(c) = filter
                && !self.test(&frame, None, c)?
            {
                continue;
            }
            let v = self.eval(&frame, None, value)?;
            contributions.push(((layer, ability.id.clone(), copy.holder), v));
        }
        contributions.sort_by(|a, b| a.0.cmp(&b.0));
        let mut values = contributions.into_iter().map(|(_, v)| v);
        let ints = |base: &Value| base.as_int().into_iter();
        Ok(match decl.combine {
            Combine::Last => values.next_back().unwrap_or(decl.base),
            Combine::Max => ints(&decl.base)
                .chain(values.filter_map(|v| v.as_int()))
                .max()
                .map_or(decl.base.clone(), Value::Int),
            Combine::Min => ints(&decl.base)
                .chain(values.filter_map(|v| v.as_int()))
                .min()
                .map_or(decl.base.clone(), Value::Int),
            Combine::Sum => Value::Int(
                ints(&decl.base)
                    .chain(values.filter_map(|v| v.as_int()))
                    .fold(0, i64::saturating_add),
            ),
            Combine::All => Value::Bool(
                decl.base.as_bool().unwrap_or(true)
                    && values.into_iter().all(|v| v.as_bool() == Some(true)),
            ),
            Combine::Any => Value::Bool(
                decl.base.as_bool().unwrap_or(false)
                    || values.into_iter().any(|v| v.as_bool() == Some(true)),
            ),
        })
    }

    fn query_decl(&self, query: &Name) -> QueryDecl {
        if let Some(d) = self.rules.decls.queries.get(query) {
            return d.clone();
        }
        match query.as_str() {
            "healthy" => QueryDecl {
                combine: Combine::All,
                base: Value::Bool(true),
            },
            "defence" => QueryDecl {
                combine: Combine::Max,
                base: Value::Int(0),
            },
            _ => QueryDecl {
                combine: Combine::Last,
                base: Value::Unit,
            },
        }
    }

    fn has_malfunction(&self, holder: Holder) -> bool {
        holder.seat().is_some_and(|s| {
            // The victim of a hidden death who wasn't told plays on, malfunctioning (ADR 0040).
            store::hidden_death(&self.state, s) == Some(Victim::NotTold)
                || store::list(&self.state, Subject::Seat(s), &store::MARKERS)
                    .iter()
                    .any(|m| store::field(m, &store::F_KIND).as_name() == Some(&store::MALFUNCTION))
        })
    }

    /// Whether a copy of an ability works: it isn't held only in belief, and its holder is
    /// [healthy](Self::healthy).
    pub(crate) fn copy_healthy(
        &self,
        copy: &crate::language::run::Copy,
        cap: Option<i64>,
    ) -> Flow<bool> {
        if copy.believed {
            return Ok(false);
        }
        self.healthy(copy.holder, cap)
    }

    /// Whether a holder's abilities work: no malfunction marker, and the `healthy` query, read
    /// below `cap`, doesn't say otherwise.
    pub(crate) fn healthy(&self, holder: Holder, cap: Option<i64>) -> Flow<bool> {
        let Some(seat) = holder.seat() else {
            return Ok(true);
        };
        if self.has_malfunction(holder) {
            return Ok(false);
        }
        Ok(self.query(&HEALTHY, &Value::List(vec![Value::Seat(seat)]), cap)? != Value::Bool(false))
    }

    /// The seats' defence against an attack, for `kill`.
    pub(crate) fn defence(&self, seat: SeatId) -> Flow<i64> {
        Ok(self
            .query(&DEFENCE, &Value::List(vec![Value::Seat(seat)]), None)?
            .as_int()
            .unwrap_or(0))
    }
}
