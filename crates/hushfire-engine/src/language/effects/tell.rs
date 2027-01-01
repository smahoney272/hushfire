//! Telling players things, and the false answers a malfunctioning ability gives.

use crate::event::Event;
use crate::id::{Fact, Name, SeatId};
use crate::language::ast::{Chooser, Default, Expr, Pick, PromptKind, Set, TellKind, Truth};
use crate::language::information::Policy;
use crate::language::rules::Falsifier;
use crate::language::run::{Earlier, Flow, Frame, Prompts, Run, Stop};
use crate::language::store;
use crate::layers::{Chooser as LookChooser, Known, Look, Subject};
use crate::name;
use crate::value::Value;

impl Run<'_> {
    #[expect(clippy::too_many_arguments, reason = "one argument per tell field")]
    pub(super) fn tell(
        &mut self,
        f: &mut Frame,
        to: &Set,
        about: Option<&Expr>,
        fact: &Name,
        value: &Expr,
        truth: &Truth,
        kind: TellKind,
    ) -> Flow {
        let about = match about {
            Some(e) => match self.seat(f, e)? {
                Some(s) => Subject::Seat(s),
                None => Subject::Game,
            },
            None => Subject::Game,
        };
        let seen = self.eval(f, None, value)?;
        let mut honest = f.clone();
        honest.force_true = true;
        let true_value = self.eval(&honest, None, value)?;
        let (shown, chosen_by) = match self.open_answers(f, fact, &seen, truth) {
            Some(options) => {
                let subject = (to, about, fact);
                self.answer(f, options, &seen, truth, subject)?
            }
            None if seen == true_value => (seen, LookChooser::Truth),
            None => (seen, LookChooser::Appearance),
        };
        let look = Look {
            truth: true_value,
            shown: shown.clone(),
            chosen_by,
        };
        match kind {
            TellKind::Public => self.commit(Event::Announced {
                about,
                fact: Fact(fact.clone()),
                value: shown,
            }),
            TellKind::Private => {
                for seat in self.seats(f, to)? {
                    self.commit(Event::Told {
                        seat,
                        about,
                        fact: Fact(fact.clone()),
                        look: look.clone(),
                    })?;
                }
                Ok(())
            }
        }
    }

    /// The answers there are to choose between, or `None` if what's `seen` is the only one.
    fn open_answers(
        &self,
        f: &Frame,
        fact: &Name,
        seen: &Value,
        truth: &Truth,
    ) -> Option<Vec<Value>> {
        // A seat lied to learns something false, whether or not its ability works.
        let lied_to = f.me.is_some_and(|me| store::lied_to(&self.state, me));
        let may_be_true = match truth {
            Truth::True => return None,
            Truth::Auto | Truth::MayBeFalse if f.healthy && !lied_to => return None,
            Truth::Auto | Truth::False => false,
            Truth::MayBeFalse | Truth::Arbitrary | Truth::Random => !lied_to,
        };
        let mut options = self.false_options(fact, seen);
        if options.is_empty() {
            return None;
        }
        if may_be_true {
            // In canonical order, as every list of options is.
            options.push(seen.clone());
            options.sort();
        }
        Some(options)
    }

    /// Chooses what a player is told: the Narrator does where there is one, and otherwise the
    /// game's policy.
    fn answer(
        &mut self,
        f: &Frame,
        options: Vec<Value>,
        seen: &Value,
        truth: &Truth,
        (to, about, fact): (&Set, Subject, &Name),
    ) -> Flow<(Value, LookChooser)> {
        let answered = self
            .host
            .choices
            .0
            .keys()
            .any(|k| k.ability == f.ability && k.fire == f.fire && k.site == f.site);
        // The Narrator can hand an ability's answers over during the game, or take them back.
        let handed_over = self.state.deciders.get(&f.ability).and_then(|d| d.policy());
        let attended = answered
            || self.host.facilitator
                && self.host.prompts != Prompts::Defaults
                && !self.dry
                && handed_over.is_none();
        let decided = *truth != Truth::Random;
        let kind = if options.contains(seen) {
            PromptKind::Info
        } else {
            PromptKind::FalseInfo
        };
        let (by, options, chosen_by) = if decided && attended {
            (Chooser::Fac, options, LookChooser::Facilitator)
        } else if decided {
            let policy = handed_over.unwrap_or_else(|| self.rules.policy_for(&f.ability));
            let chosen_by = match policy {
                Policy::Random => LookChooser::Random,
                named => LookChooser::Policy(named.name()),
            };
            let options = self.policy_options(policy, &options, seen);
            (Chooser::Rand, options, chosen_by)
        } else {
            (Chooser::Rand, options, LookChooser::Random)
        };
        let pick = Pick {
            var: name!("false"),
            from: Set::Value(Expr::Lit(Value::List(options))),
            by,
            n: 1,
            constraint: None,
            optional: false,
            default: Default::Rand,
            kind,
            fac_may_override: false,
            visit: false,
            memo: None,
        };
        let shown = match self.pick(f, &pick) {
            Err(Stop::Ask(mut prompt)) => {
                prompt.truth = Some(seen.clone());
                prompt.earlier = self.earlier(&self.seats(f, to)?, about, fact);
                return Err(Stop::Ask(prompt));
            }
            shown => shown?,
        };
        Ok((shown, chosen_by))
    }

    /// What the table and the players about to be told something were last told about it.
    fn earlier(&self, to: &[SeatId], about: Subject, fact: &Name) -> Vec<Earlier> {
        let knowledge = &self.state.knowledge;
        let last = |known: &[Known]| {
            let same = |k: &&Known| k.about == about && k.fact.0 == *fact;
            known.iter().rfind(same).map(|k| k.value.clone())
        };
        let table = last(&knowledge.public).map(|value| Earlier { seat: None, value });
        let own = to.iter().filter_map(|seat| {
            let value = last(knowledge.seats.get(seat)?)?;
            Some(Earlier {
                seat: Some(*seat),
                value,
            })
        });
        table.into_iter().chain(own).collect()
    }

    /// Candidate false values for a fact, from its falsifier or the value's type.
    fn false_options(&self, fact: &Name, value: &Value) -> Vec<Value> {
        let seats = || {
            self.state
                .seats
                .iter()
                .map(|s| Value::Seat(*s))
                .collect::<Vec<_>>()
        };
        let roles = || {
            self.rules
                .roles
                .keys()
                .cloned()
                .map(Value::Name)
                .collect::<Vec<_>>()
        };
        let count = i64::try_from(self.state.seats.len()).unwrap_or(0);
        let mut options = match self.rules.decls.falsifiers.get(fact) {
            Some(Falsifier::Number { min, max }) => (*min..=*max).map(Value::Int).collect(),
            Some(Falsifier::Seat) => seats(),
            Some(Falsifier::Bool) => vec![Value::Bool(false), Value::Bool(true)],
            Some(Falsifier::OneOf(list)) => list.clone(),
            Some(Falsifier::Role) => roles(),
            None => match value {
                Value::Bool(_) => vec![Value::Bool(false), Value::Bool(true)],
                Value::Int(_) => (0..=count).map(Value::Int).collect(),
                Value::Seat(_) => seats(),
                Value::Name(n) if self.rules.roles.contains_key(n) => roles(),
                Value::Map(m) if m.contains_key(&name!("template")) => {
                    return self.false_statements(value);
                }
                _ => Vec::new(),
            },
        };
        options.retain(|o| o != value);
        options
    }

    /// False versions of a statement: the same template with its subject slot re-filled.
    fn false_statements(&self, stmt: &Value) -> Vec<Value> {
        let Some(m) = stmt.as_map() else {
            return Vec::new();
        };
        let slot = if m.contains_key(&name!("count")) {
            name!("count")
        } else {
            name!("what")
        };
        let current = m.get(&slot).cloned().unwrap_or(Value::Unit);
        let candidates: Vec<Value> = match &current {
            Value::Int(_) => {
                let n = i64::try_from(self.state.seats.len()).unwrap_or(0);
                (0..=n).map(Value::Int).collect()
            }
            _ => self.rules.roles.keys().cloned().map(Value::Name).collect(),
        };
        candidates
            .into_iter()
            .filter(|c| *c != current)
            .map(|c| {
                let mut out = m.clone();
                out.insert(slot.clone(), c);
                Value::Map(out)
            })
            .collect()
    }
}
