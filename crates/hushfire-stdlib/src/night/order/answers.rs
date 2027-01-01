//! What the night asks and is told: players' choices, and the Narrator's answers and decisions.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, SeatId};
use hushfire_engine::language::run::Prompt;
use hushfire_engine::layers::{Chooser, Look, Subject};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::{Which, judge_noted, judged_answer};
use crate::data::{int, map};
use crate::night::record::{Choice, Held, News, Until};
use crate::night::{CHOICE_MADE, MODULE, NIGHT_ANSWERED, NIGHT_ASK_WITHDRAWN};

use super::options::{distinct, fits, offers_seats, option_value};
use super::{Night, TURN, module_event, role_turns};

impl Night<'_> {
    /// What turn `at` asks the seat acting for it, as things stand.
    pub(super) fn ask(&self, at: usize, rng: &DetRng) -> Option<Prompt> {
        let rules = self.rules?;
        let wake = self.record.woken.get(at)?;
        let source = self.settings.steps.get(wake.source()?)?;
        let actor = self.record.woken.get(self.record.leader(at))?.seat;
        let which = Which {
            copy: wake.copy.unwrap_or(0),
            first: wake.first,
        };
        let even_if_dead = self.even_if_dead(source, actor);
        role_turns(rules, &source.role, self.phase).find_map(|ability| {
            self.with_table(rules, |table| {
                table.asks(actor, &ability.id, which, even_if_dead, rng)
            })
        })
    }

    /// A seat chooses for one of its turns: the first, or the one `{turn, target}` names.
    pub(super) fn choose(
        &mut self,
        seat: SeatId,
        args: &Value,
        rng: &DetRng,
    ) -> Result<(), Refusal> {
        let (turn, target) = match args.get(&TURN) {
            Some(turn) => (
                turn.as_int()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or(Refusal(name!("bad-args")))?,
                args.get(&name!("target"))
                    .ok_or(Refusal(name!("bad-args")))?,
            ),
            None => (0, args),
        };
        let at = self
            .record
            .woken
            .iter()
            .enumerate()
            .filter(|(_, w)| w.seat == seat)
            .nth(turn)
            .map(|(at, _)| at)
            .ok_or(Refusal(name!("not-woken")))?;
        let wake = self
            .record
            .woken
            .get(at)
            .cloned()
            .ok_or(Refusal(name!("not-woken")))?;
        let ask = wake.step.and_then(|_| self.ask(at, rng));
        let target = match &ask {
            Some(prompt) if !offers_seats(&prompt.options) => {
                option_value(&prompt.options, target).unwrap_or_else(|| target.clone())
            }
            _ => target.clone(),
        };
        // Only public facts decide whether a seat is allowed (see the module docs).
        let in_game = |v: &Value| v.as_seat().is_some_and(|s| self.state.has_seat(s));
        let valid = match &ask {
            _ if target == Value::Unit => true,
            Some(prompt) if !offers_seats(&prompt.options) => {
                fits(&prompt.options, prompt.n, false, &target)
            }
            Some(prompt) if prompt.n > 1 => target.as_list().is_some_and(|items| {
                u32::try_from(items.len()).ok() == Some(prompt.n)
                    && items.iter().all(in_game)
                    && distinct(items)
            }),
            _ => match &target {
                Value::Seat(_) => in_game(&target),
                Value::List(items) => !items.is_empty() && items.iter().all(in_game),
                _ => false,
            },
        };
        if !valid {
            return Err(Refusal(name!("bad-target")));
        }
        let target = &target;
        if self.record.asking.take().is_some() {
            // The question may not fit the new choice, so the Narrator closes the slot again.
            self.record.decisions.clear();
            if let Some(asked) = self.record.asked.take() {
                // Only the seat asked was told, so only it is told the question is gone.
                self.publish(module_event(
                    NIGHT_ASK_WITHDRAWN,
                    map([(name!("seat"), Value::Seat(asked))]),
                    Visibility::seat(asked),
                ));
            }
        }
        if wake.step.is_none() {
            // A padded wake: the seat sees its choice, and nothing comes of it.
            self.echo(seat, target, &[at]);
            return Ok(());
        }
        let key = self.record.leader(at);
        let shown: Vec<usize> = if wake.group {
            self.record.group_wakes(at)
        } else {
            vec![at]
        };
        self.record.choices.retain(|c| c.wake != key);
        self.record.choices.push(Choice {
            wake: key,
            target: target.clone(),
        });
        self.echo(seat, target, &shown);
        Ok(())
    }

    /// Shows a choice back to the turns it was made for, each seat with its own turn number.
    fn echo(&mut self, by: SeatId, target: &Value, wakes: &[usize]) {
        let mut by_turn: BTreeMap<usize, BTreeSet<SeatId>> = BTreeMap::new();
        for &at in wakes {
            if let Some(wake) = self.record.woken.get(at) {
                let turn = self.record.turn(at);
                by_turn.entry(turn).or_default().insert(wake.seat);
            }
        }
        for (turn, audience) in by_turn {
            let mut entries = BTreeMap::from([
                (name!("by"), Value::Seat(by)),
                (name!("target"), target.clone()),
            ]);
            if turn > 0 {
                entries.insert(TURN, int(turn));
            }
            self.events.push(module_event(
                CHOICE_MADE,
                Value::Map(entries),
                Visibility::Seats(audience),
            ));
        }
    }

    pub(super) fn tell(&mut self, slot: usize, args: &Value) -> Result<(), Refusal> {
        let bad = || Refusal(name!("bad-args"));
        let seat = args
            .get(&name!("seat"))
            .and_then(Value::as_seat)
            .filter(|s| self.state.has_seat(*s))
            .ok_or_else(bad)?;
        let about = match args.get(&name!("about")) {
            None | Some(Value::Unit) => Subject::Game,
            Some(Value::Seat(s)) if self.state.has_seat(*s) => Subject::Seat(*s),
            Some(_) => return Err(bad()),
        };
        let fact = args
            .get(&name!("fact"))
            .and_then(Value::as_name)
            .map(|n| Fact(n.clone()))
            .ok_or_else(bad)?;
        let shown = args.get(&name!("value")).ok_or_else(bad)?.clone();
        let until = match args.get(&name!("release")).and_then(Value::as_name) {
            None => Until::Slot(slot),
            Some(n) if n.as_str() == "slot-end" => Until::Slot(slot),
            Some(n) if n.as_str() == "dawn" => Until::Dawn,
            Some(_) => return Err(bad()),
        };
        let truth = self
            .state
            .truth
            .get(about, &fact)
            .cloned()
            .unwrap_or(Value::Unit);
        self.record.held.push(Held {
            until,
            news: News::Event(Event::Told {
                seat,
                about,
                fact,
                look: Look {
                    truth,
                    shown,
                    chosen_by: Chooser::Facilitator,
                },
            }),
        });
        Ok(())
    }

    pub(super) fn close_checked(
        &mut self,
        slot: usize,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        // The slot number guards against a timer firing for a slot already closed by hand.
        if args.as_int().and_then(|n| usize::try_from(n).ok()) != Some(slot) {
            return Err(Refusal(name!("stale-slot")));
        }
        self.close(slot, rng);
        Ok(())
    }

    /// Takes the Narrator's answer to the question the slot is waiting for, theirs or a seat's,
    /// and closes it again.
    pub(super) fn decide(
        &mut self,
        slot: usize,
        answer: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if self.record.asking.is_none() {
            return Err(Refusal(name!("nothing-to-decide")));
        }
        self.settle(slot, answer, rng)
    }

    /// Takes a seat's answer to what the slot is waiting to ask it, and closes the slot again, as
    /// the Narrator's answer does. Any other seat is refused alike, asked or not.
    pub(super) fn answer(
        &mut self,
        slot: usize,
        seat: SeatId,
        answer: &Value,
        rng: &mut DetRng,
    ) -> Result<(), Refusal> {
        if self.record.asking.is_none() || self.record.asked != Some(seat) {
            return Err(Refusal(name!("not-asked")));
        }
        self.settle(slot, answer, rng)
    }

    /// Answers the question waiting and closes the slot again. A seat asked is shown its answer.
    fn settle(&mut self, slot: usize, answer: &Value, rng: &mut DetRng) -> Result<(), Refusal> {
        let (firing, question) = self
            .record
            .asking
            .take()
            .ok_or(Refusal(name!("nothing-to-decide")))?;
        let (answer, note) = judged_answer(question.note, answer)?;
        let answer = option_value(&question.options, &answer).unwrap_or(answer);
        if !fits(&question.options, question.n, question.optional, &answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        if let Some(words) = note {
            let (ability, holder) = (&question.key.ability, question.key.holder);
            self.publish(judge_noted(MODULE, ability, holder, words));
        }
        if let Some(seat) = self.record.asked.take() {
            self.publish(module_event(
                NIGHT_ANSWERED,
                map([
                    (name!("seat"), Value::Seat(seat)),
                    (name!("answer"), answer.clone()),
                ]),
                Visibility::seat(seat),
            ));
        }
        let decided = self.record.decisions.entry(firing).or_default();
        decided.0.insert(question.key, answer);
        self.close(slot, rng);
        Ok(())
    }
}
