//! Preparing the night: the questions the Narrator can answer before anyone wakes, and how the
//! night's deaths are told ([ADR 0185](../../../../../docs/adr/0185-preparing-the-night.md)).

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::run::{Asked, Choices, Prompt};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::view::DeathNews;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::map;
use crate::day::is_alive;
use crate::night::record::{Firing, News, Prepared, Question, Until, Wake};
use crate::night::schedule::Slot;
use crate::night::settings::NarratorChoices;
use crate::night::{ALIVE, MODULE, NIGHT_SET, SET_NIGHT};

use super::options::{fits, option_value};
use super::{Night, module_event};

/// The most questions one turn is followed through, so that nothing a pack does can go on for ever.
const MOST_FOR_A_TURN: usize = 32;

pub(crate) const ID: Name = name!("id");
pub(crate) const PREPARED_ANSWER: Name = name!("answer");
const PLANS: Name = name!("plans");
const DEATHS: Name = name!("deaths");

/// The Narrator's command that says whether each night opens with a step for them to prepare it, from the next night
/// on, and how the deaths of this night and those after it are told. Whatever is left out stays as it is.
#[must_use]
pub fn set_night(plans: Option<bool>, deaths: Option<DeathNews>) -> Input {
    let mut args = BTreeMap::new();
    if let Some(plans) = plans {
        args.insert(PLANS, Value::Bool(plans));
    }
    if let Some(deaths) = deaths {
        args.insert(DEATHS, Value::Name(news_name(deaths)));
    }
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: MODULE,
        action: SET_NIGHT,
        args: Value::Map(args),
    })
}

/// How deaths are told, as settings write it.
pub(crate) fn news_name(news: DeathNews) -> Name {
    match news {
        DeathNews::Told => name!("told"),
        DeathNews::Checked => name!("checked"),
        DeathNews::ByHand => name!("by-hand"),
    }
}

/// How deaths are told, from what settings write.
pub(crate) fn read_news(name: &Name) -> Option<DeathNews> {
    let all = [DeathNews::Told, DeathNews::Checked, DeathNews::ByHand];
    all.into_iter().find(|news| news_name(*news) == *name)
}

/// What the Narrator has to choose, without who's asking.
pub(super) fn question(prompt: Prompt) -> Question {
    Question {
        key: prompt.key,
        kind: prompt.kind,
        options: prompt.options,
        n: prompt.n,
        optional: prompt.optional,
        note: prompt.note,
        truth: prompt.truth,
        earlier: prompt.earlier,
    }
}

/// Whether two questions are the same but for the hints beside them.
fn same(one: &Question, other: &Question) -> bool {
    let bare = |question: &Question| Question {
        earlier: Vec::new(),
        ..question.clone()
    };
    bare(one) == bare(other)
}

impl Night<'_> {
    /// Sets what `args` names of how the night runs.
    pub(super) fn set(&mut self, args: &Value) -> Result<(), Refusal> {
        let bad = || Refusal(name!("bad-args"));
        let before = (self.plans(), self.deaths());
        if let Some(plans) = args.get(&PLANS) {
            self.record.plans = Some(plans.as_bool().ok_or_else(bad)?);
        }
        if let Some(deaths) = args.get(&DEATHS) {
            let deaths = deaths.as_name().and_then(read_news).ok_or_else(bad)?;
            self.record.deaths = Some(deaths);
        }
        if (self.plans(), self.deaths()) == before {
            return Err(Refusal(name!("no-change")));
        }
        self.events.push(module_event(
            NIGHT_SET,
            map([
                (PLANS, Value::Bool(self.plans())),
                (DEATHS, Value::Name(news_name(self.deaths()))),
            ]),
            Visibility::TruthOnly,
        ));
        Ok(())
    }

    pub(super) fn plans(&self) -> bool {
        self.record.plans.unwrap_or(self.settings.planning)
    }

    pub(super) fn deaths(&self) -> DeathNews {
        self.record.deaths.unwrap_or(self.settings.deaths)
    }

    /// Whoever everyone is about to learn has died, in seat order.
    pub(super) fn dying(&self) -> Vec<SeatId> {
        let news: BTreeSet<SeatId> = self
            .record
            .held
            .iter()
            .filter_map(|held| match held.news {
                News::Life(seat) if self.untold(seat) => Some(seat),
                _ => None,
            })
            .collect();
        news.into_iter().collect()
    }

    /// Whether a seat is dead, everyone thinks it's alive, and nothing is hiding that.
    pub(super) fn untold(&self, seat: SeatId) -> bool {
        !is_alive(&self.state, seat)
            && !self.publicly_dead().contains(&seat)
            && hushfire_engine::language::store::hidden_death(&self.state, seat).is_none()
    }

    /// Whether the night waits for the Narrator to look over its deaths before it ends. `shown` is whose deaths they
    /// were shown, if they've said to go on since.
    pub(super) fn checks(&self, slot: usize, shown: Option<&[SeatId]>) -> bool {
        let last = slot.saturating_add(1) >= self.record.slots.len();
        let dying = self.dying();
        last && self.deaths() == DeathNews::Checked
            && !dying.is_empty()
            && shown != Some(dying.as_slice())
    }

    /// Works out what the abilities will ask the Narrator tonight as things stand now, keeping the answers they've
    /// given to questions that are still the same. A turn that starts with a player's choice is left for the night.
    pub(super) fn prepare_questions(&mut self, rng: &DetRng) {
        if self.settings.narrator != NarratorChoices::Ask {
            return;
        }
        let dead = self.publicly_dead();
        let living: Vec<SeatId> = self.state.seats.clone();
        let living: Vec<SeatId> = living.into_iter().filter(|s| !dead.contains(s)).collect();
        let slots = self.record.slots.iter();
        let steps: Vec<usize> = slots
            .flat_map(|slot| match slot {
                Slot::Planning => &[][..],
                Slot::Steps(steps) => steps,
            })
            .copied()
            .collect();
        let before = std::mem::take(&mut self.record.prepared);
        let mut next = before
            .iter()
            .map(|p| p.id)
            .max()
            .map_or(0, |id| id.saturating_add(1));
        let mut found = Vec::new();
        for step in steps {
            let mut probe = self.clone();
            probe.record.woken = self.wakes(step, &living, &dead);
            for at in 0..probe.record.woken.len() {
                if probe.record.leader(at) == at {
                    probe.foresee(at, &before, rng, &mut next, &mut found);
                }
            }
        }
        self.record.prepared = found;
    }

    /// Adds what turn `at` would ask the Narrator, following the answers they've given.
    fn foresee(
        &self,
        at: usize,
        before: &[Prepared],
        rng: &DetRng,
        next: &mut u32,
        found: &mut Vec<Prepared>,
    ) {
        let Some(wake) = self.record.woken.get(at) else {
            return;
        };
        let source = wake.source().and_then(|s| self.settings.steps.get(s));
        let Some(source) = source.filter(|_| self.ask(at, rng).is_none()) else {
            return;
        };
        let actors = if wake.group {
            self.record.group(at)
        } else {
            vec![wake.seat]
        };
        let mut given: BTreeMap<Firing, Choices> = BTreeMap::new();
        for _ in 0..MOST_FOR_A_TURN {
            // Nothing the turn does is kept: only what it asks matters.
            let mut probe = self.clone();
            probe.record.decisions.clone_from(&given);
            let mut rng = rng.clone();
            let done = probe.act(source, at, &actors, &Value::Unit, Until::Dawn, &mut rng);
            let Err(asked) = done else { return };
            let (firing, prompt) = *asked;
            let own = matches!(prompt.asked, Asked::Facilitator);
            // A judged ability is something the Narrator does in the night, so there's nothing to prepare.
            if !own || prompt.note.is_some() || prompt.options == [Value::Unit] {
                return;
            }
            let question = question(prompt);
            let was = before
                .iter()
                .find(|p| p.turn == *wake && p.copy == firing.copy && same(&p.question, &question));
            let id = was.map_or(*next, |p| p.id);
            if was.is_none() {
                *next = next.saturating_add(1);
            }
            let answer = was.and_then(|p| p.answer.clone());
            found.push(Prepared {
                id,
                turn: wake.clone(),
                copy: firing.copy,
                question: question.clone(),
                answer: answer.clone(),
            });
            let Some(answer) = answer else { return };
            given
                .entry(firing)
                .or_default()
                .0
                .insert(question.key, answer);
        }
    }

    /// Keeps the Narrator's answer to a question they're preparing. They can change it until they begin the night.
    pub(super) fn prepare(
        &mut self,
        slot: usize,
        args: &Value,
        rng: &DetRng,
    ) -> Result<(), Refusal> {
        if self.record.slots.get(slot) != Some(&Slot::Planning) {
            return Err(Refusal(name!("not-now")));
        }
        let id = args.get(&ID).and_then(Value::as_int);
        let found = self.record.prepared.iter_mut();
        let prepared = found
            .into_iter()
            .find(|p| Some(i64::from(p.id)) == id)
            .ok_or(Refusal(name!("nothing-to-decide")))?;
        let answer = args
            .get(&PREPARED_ANSWER)
            .ok_or(Refusal(name!("bad-args")))?;
        let question = &prepared.question;
        let answer = option_value(&question.options, answer).unwrap_or_else(|| answer.clone());
        if !fits(&question.options, question.n, question.optional, &answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        prepared.answer = Some(answer);
        self.prepare_questions(rng);
        Ok(())
    }

    /// The answer the Narrator prepared to what a turn asks now, if it's still the same question: the same choices,
    /// and the same true answer.
    pub(super) fn prepared(&self, wake: &Wake, firing: &Firing, prompt: &Prompt) -> Option<Value> {
        if !matches!(prompt.asked, Asked::Facilitator) {
            return None;
        }
        let asked = question(prompt.clone());
        let mut prepared = self.record.prepared.iter();
        let found = prepared
            .find(|p| p.turn == *wake && p.copy == firing.copy && same(&p.question, &asked))?;
        found.answer.clone()
    }
}

/// Whether a seat's death is one the Narrator has still to tell everyone of.
#[must_use]
pub fn untold_death(state: &hushfire_engine::state::GameState, seat: SeatId) -> bool {
    let mut told = state.knowledge.public.iter().rev();
    let last = told.find(|known| known.about == Subject::Seat(seat) && known.fact == ALIVE);
    let shown_alive = last.is_none_or(|known| known.value != Value::Bool(false));
    let night = super::record_of(state).slot.is_some();
    !night && shown_alive && !is_alive(state, seat)
}
