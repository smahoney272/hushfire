//! Choices: what may be picked, who picks it, and what's picked when nobody does.

use crate::id::{Name, SeatId};
use crate::language::ast::{Chooser, Default, Memo, Note, Pick};
use crate::language::eval::as_items;
use crate::language::run::{Asked, ChoiceKey, Flow, Frame, LangError, Prompt, Prompts, Run, Stop};
use crate::language::{events, store};
use crate::layers::Subject;
use crate::name;
use crate::value::Value;
use crate::visibility::Visibility;

impl Run<'_> {
    /// Construct `pick`.
    pub(crate) fn pick(&mut self, f: &Frame, p: &Pick) -> Flow<Value> {
        self.pick_noted(f, p, None)
    }

    /// [`Self::pick`], for `judge`'s own pick, whose prompt says whether the Narrator writes a
    /// note.
    pub(super) fn pick_noted(&mut self, f: &Frame, p: &Pick, note: Option<Note>) -> Flow<Value> {
        let options = self.items(f, None, &p.from)?;
        let memo_key = (f.ability.clone(), f.holder.seat(), f.site.clone());
        let stamp = match p.memo {
            Some(Memo::Phase) => Some(self.counter("phase")),
            Some(Memo::Game) => Some(0),
            Some(Memo::Resolution | Memo::Check) | None => None,
        };
        if p.memo == Some(Memo::Resolution)
            && let Some(v) = self.memo.get(&memo_key)
        {
            return Ok(v.clone());
        }
        if let Some(stamp) = stamp
            && let Some(v) = self.stored_memo(&memo_key, stamp)
        {
            return Ok(v);
        }
        let key = ChoiceKey {
            ability: f.ability.clone(),
            holder: f.holder.seat(),
            fire: f.fire,
            site: f.site.clone(),
            member: None,
        };
        let value = match &p.by {
            Chooser::Each(members) => {
                let mut answers = Vec::new();
                for m in self.seats(f, members)? {
                    let mut k = key.clone();
                    k.member = Some(m);
                    let v = self.choose(f, p, &options, k, Asked::Seat(m), note)?;
                    answers.push(Value::List(vec![Value::Seat(m), v]));
                }
                Value::List(answers)
            }
            Chooser::Rand => self.default_choice(f, p, &options, true)?,
            Chooser::Fac => self.choose(f, p, &options, key, Asked::Facilitator, note)?,
            Chooser::Me => match f.me {
                Some(me) => self.choose(f, p, &options, key, Asked::Seat(me), note)?,
                None => self.choose(f, p, &options, key, Asked::Facilitator, note)?,
            },
            Chooser::Seat(e) => match self.seat(f, e)? {
                Some(s) => self.choose(f, p, &options, key, Asked::Seat(s), note)?,
                None => self.default_choice(f, p, &options, false)?,
            },
            Chooser::Team(t) => {
                let t = self.eval(f, None, t)?;
                self.choose(f, p, &options, key, Asked::Team(t), note)?
            }
        };
        if p.visit {
            self.visits(f, &value)?;
        }
        if p.memo == Some(Memo::Resolution) {
            self.memo.insert(memo_key.clone(), value.clone());
        }
        if let Some(stamp) = stamp
            && !self.dry
        {
            let mut list = store::list(&self.state, Subject::Game, &store::MEMO);
            list.push(store::record([
                (store::F_ABILITY, Value::Name(memo_key.0.clone())),
                (store::F_HOLDER, store::seat_value(memo_key.1)),
                (store::F_SITE, store::site_value(&memo_key.2)),
                (store::F_STAMP, Value::Int(stamp)),
                (store::F_VALUE, value.clone()),
            ]));
            self.write(Subject::Game, &store::MEMO, Value::List(list))?;
        }
        Ok(value)
    }

    fn stored_memo(&self, key: &(Name, Option<SeatId>, Vec<u32>), stamp: i64) -> Option<Value> {
        store::list(&self.state, Subject::Game, &store::MEMO)
            .into_iter()
            .rev()
            .find(|m| {
                store::field(m, &store::F_ABILITY).as_name() == Some(&key.0)
                    && store::field(m, &store::F_HOLDER).as_seat() == key.1
                    && store::site_from(store::field(m, &store::F_SITE)) == key.2
                    && store::field(m, &store::F_STAMP).as_int() == Some(stamp)
            })
            .map(|m| store::field(&m, &store::F_VALUE).clone())
    }

    /// Takes an answer from the host's choices, asks for one, or falls back to the default.
    fn choose(
        &mut self,
        f: &Frame,
        p: &Pick,
        options: &[Value],
        key: ChoiceKey,
        asked: Asked,
        note: Option<Note>,
    ) -> Flow<Value> {
        if options.is_empty() {
            return self.default_choice(f, p, options, false);
        }
        if let Some(answer) = self.host.choices.0.get(&key) {
            if self.valid(f, p, options, answer)? {
                return Ok(answer.clone());
            }
            return Err(LangError::BadChoice(Box::new(key)).into());
        }
        let unattended = self.dry
            || match self.host.prompts {
                Prompts::Ask => asked == Asked::Facilitator && !self.host.facilitator,
                Prompts::Defaults => true,
                Prompts::Narrator => asked != Asked::Facilitator || !self.host.facilitator,
            };
        if unattended {
            return self.default_choice(f, p, options, false);
        }
        // What an unattended table would choose, drawn from a copy of the random stream, which
        // is where it would draw.
        let stream = self.rng.clone();
        let default = self.default_choice(f, p, options, false);
        self.rng = stream;
        Err(Stop::Ask(Box::new(Prompt {
            truth: None,
            earlier: Vec::new(),
            default: default?,
            key,
            asked,
            kind: p.kind,
            options: options.to_vec(),
            n: p.n,
            optional: p.optional,
            fac_may_override: p.fac_may_override,
            note,
        })))
    }

    /// Whether an answer is allowed: the right number of distinct options that pass the
    /// pick's test, or nothing for an optional pick.
    fn valid(&self, f: &Frame, p: &Pick, options: &[Value], answer: &Value) -> Flow<bool> {
        if p.optional && *answer == Value::Unit {
            return Ok(true);
        }
        let chosen: Vec<Value> = if p.n == 1 {
            vec![answer.clone()]
        } else {
            match answer.as_list() {
                Some(l) => l.to_vec(),
                None => return Ok(false),
            }
        };
        let mut distinct = chosen.clone();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != chosen.len()
            || u32::try_from(chosen.len()).ok() != Some(p.n)
            || !chosen.iter().all(|c| options.contains(c))
        {
            return Ok(false);
        }
        self.passes(f, p, answer)
    }

    fn passes(&self, f: &Frame, p: &Pick, answer: &Value) -> Flow<bool> {
        match &p.constraint {
            None => Ok(true),
            Some(c) => {
                let mut inner = f.clone();
                inner.env.insert(p.var.clone(), answer.clone());
                self.test(&inner, Some(answer), c)
            }
        }
    }

    /// The default for a pick: random for `rand`, else the pick's own default.
    fn default_choice(
        &mut self,
        f: &Frame,
        p: &Pick,
        options: &[Value],
        random: bool,
    ) -> Flow<Value> {
        if options.is_empty() || (p.optional && p.default == Default::None && !random) {
            return Ok(if p.n == 1 {
                Value::Unit
            } else {
                Value::List(Vec::new())
            });
        }
        if let (Default::Value(e), false) = (&p.default, random) {
            return self.eval(f, None, e);
        }
        let random = random || p.default == Default::Rand;
        let mut order = options.to_vec();
        if random {
            self.rng.shuffle(&mut order);
        }
        let n = usize::try_from(p.n).unwrap_or(1);
        if n == 1 {
            for v in &order {
                if self.passes(f, p, v)? {
                    return Ok(v.clone());
                }
            }
            return Ok(Value::Unit);
        }
        // Several items: take them in order, then check the whole choice; try a few shuffles
        // before giving up, so the search is bounded.
        for _ in 0..16 {
            let mut chosen: Vec<Value> = order.iter().take(n).cloned().collect();
            if chosen.len() < n {
                break;
            }
            chosen.sort();
            let answer = Value::List(chosen);
            if self.passes(f, p, &answer)? {
                return Ok(answer);
            }
            self.rng.shuffle(&mut order);
        }
        Ok(Value::List(Vec::new()))
    }

    /// Records that this seat visited whoever is in `value`.
    pub(crate) fn visits(&mut self, f: &Frame, value: &Value) -> Flow {
        if self.dry {
            return Ok(());
        }
        for target in as_items(value.clone()).iter().filter_map(Value::as_seat) {
            let data = store::record([
                (name!("actor"), store::seat_value(f.me)),
                (name!("target"), Value::Seat(target)),
                (store::F_ABILITY, Value::Name(f.ability.clone())),
            ]);
            self.raise(events::VISIT, data, Visibility::TruthOnly)?;
        }
        Ok(())
    }
}
