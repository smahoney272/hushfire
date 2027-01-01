//! Day actions: abilities players use by day, publicly or privately
//! ([ADR 0020](../../../../../docs/adr/0020-abilities-in-packs.md)).
//!
//! A plan puts the module in a day phase, beside the clock or the vote, and lists the abilities it
//! offers. Each is an ability whose trigger is `act` with this phase or `any` as its window. Its
//! holder may use it at any time while the phase runs, for as long as its guard and use limit
//! allow. Name the day phase as the window: the night order also runs an `any` ability when its
//! holder's role wakes.
//!
//! - **Public actions** are seen by everyone as they're used: who used what, on whom. A shot or a
//!   public guess is one. **Private actions** are seen only by their user and the Narrator, such
//!   as a visit to the Narrator whose answer counts tonight.
//! - **Claims.** An ability whose trigger names a `claim` may be used by any living player, who
//!   says aloud they're that role. Everyone sees the same thing whoever uses it, and only a real
//!   holder's use does anything. A claimed ability is public, and asks its user one seat at most.
//! - **What an action asks** is asked as the night asks it: one choice from its user, which comes
//!   with the command, then any choices it leaves to other seats, such as a target's consent, and
//!   to the Narrator. Another seat sees what it's asked privately. Its answer is public if the
//!   action is.
//! - **Actions wait side by side.** While a player's action waits for an answer, that player
//!   isn't offered another, and is refused with `busy`. Anyone else can, so a refusal never tells a
//!   player that someone else's action is waiting. Each waiting action resolves when its own
//!   answer comes, in the order the answers come. A seat two actions ask is asked one thing at a
//!   time, in the order the actions asked. The Narrator decides a waiting action by naming its
//!   user, or the one that has waited longest.
//! - **A choice the ability doesn't allow does nothing,** as at night, so nothing is refused that
//!   would tell the user something they don't know.
//! - **Deaths are announced at once,** with the `reveal` fact, and the module publishes
//!   [`DAY_DEATH`], so a plan can interrupt the day with an end check and resume it.
//! - **An action that decides the game,** with `win`, makes the module publish [`DAY_RESULT`], so
//!   a plan can end the day with an end check at once. It carries nothing: everyone learns that
//!   the game is decided, which the end check then tells them, and not who used what. An action
//!   that decides nothing, such as a harpoon that misses, publishes none.
//!
//! - **The dead act only with `dead-ok`.** A dead seat is offered, and may use, the actions whose
//!   abilities have the `dead-ok` flag, as the night wakes it only for those
//!   ([ADR 0040](../../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)). Anything else it
//!   tries is refused with `dead`. Claims are the living's alone. An action for a seat that has
//!   learned it died is such an ability, with a use limit and a guard, such as one checking a
//!   marker an ability hearing `death-told` placed.
//!
//! Each player is told privately which actions they may use, in [`DAY_OFFERS`], when the phase
//! starts and whenever that changes. A seat's offers follow what it holds and may use, and a
//! claimed action is offered to every living seat, so offers say nothing about anyone else.
//!
//! # Settings
//!
//! - `actions` (needed): a list of `{ability, public}`. `public` is true unless set false.
//! - `reveal` (a name): a seat fact announced with each death an action causes, such as `role`.
//! - `narrator-choices`: `defaults` (the default) or `ask`, as for the night order: whether the
//!   Narrator makes the choices abilities leave to them, or each uses its default.
//!
//! # Commands
//!
//! | Action   | From                        | Args                                     |
//! | -------- | --------------------------- | ---------------------------------------- |
//! | `use`    | a player                    | `{ability, choice}`, choice unit if none |
//! | `use`    | the Narrator, for a player  | `{seat, use: {ability, choice}}`         |
//! | `answer` | the seat an action asks     | its answer                               |
//! | `answer` | the Narrator, for that seat | `{seat, answer}`                         |
//! | `decide` | the Narrator                | `{by, answer}`, or the answer alone      |
//!
//! # Events
//!
//! | Event                 | Seen by                      | Data                                       |
//! | --------------------- | ---------------------------- | ------------------------------------------ |
//! | `day-offers`          | the seat                     | `{actions}`: `{ability, claim?, ask}` each |
//! | `day-action`          | everyone                     | `{by, ability, choice, claim?}`            |
//! | `day-action-secret`   | its user                     | `{by, ability, choice}`                    |
//! | `day-asked`           | the seat asked               | `{by, seat, ability, ask}`                 |
//! | `day-answered`        | everyone, for public actions | `{by, seat, answer}`                       |
//! | `day-answered-secret` | the seat asked               | `{by, seat, answer}`                       |
//! | `day-death`           | everyone                     | `{seats}`                                  |
//! | `day-result`          | everyone                     | unit                                       |
//!
//! `ask` is unit when nothing is asked, else `{kind, n, optional, options}`, with `options` unit
//! when the choice is of seats. `decide` names the user of the action it answers as `by`; the
//! answer alone goes to the action that has waited longest for the Narrator.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::ast::{Ability, Chooser, Trigger};
use hushfire_engine::language::events::{ABILITIES, RESULT};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::run::{Asked, Choices, Resolution};
use hushfire_engine::language::store::WORKING;
use hushfire_engine::language::survey::needs;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{self, NarratorParts, of_module};
use hushfire_engine::screen::prompt::Offer;
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::{
    JUDGE_NOTED, Table, death_announced, is_one_seat, judge_noted, judge_noted_story, judged,
    judged_answer, narrator_needed, takes_turns,
};
use crate::data::{event, map, set_game};
use crate::day::settings::{Fields, SettingsError, wrong};
use crate::day::shown_alive;
use crate::night::NarratorChoices;

mod offers;
mod screen;
mod waiting;

use offers::{offered, update_offers};
use screen::{ask_offer, asked_of, decision, use_offer};
use waiting::{Pending, Waiting, answer_fits, read_answer, settle, wait, waiting};

/// The module's identifier.
pub const DAY_ACTIONS: ModuleId = ModuleId(name!("day-actions"));

/// Private to a seat: the actions it may use now. Data: `{actions}`.
pub const DAY_OFFERS: Name = name!("day-offers");
/// Public: someone used a public action. Data: `{by, ability, choice, claim?}`.
pub const DAY_ACTION: Name = name!("day-action");
/// Private to its user: someone used a private action. Data: `{by, ability, choice}`.
pub const DAY_ACTION_SECRET: Name = name!("day-action-secret");
/// Private to the seat asked: an action asks it something. Data: `{by, seat, ability, ask}`.
pub const DAY_ASKED: Name = name!("day-asked");
/// Public: a seat answered what a public action asked. Data: `{by, seat, answer}`.
pub const DAY_ANSWERED: Name = name!("day-answered");
/// Private to the seat asked: it answered what a private action asked. Data: `{by, seat, answer}`.
pub const DAY_ANSWERED_SECRET: Name = name!("day-answered-secret");
/// Public: an action killed these seats. Data: `{seats}`.
pub const DAY_DEATH: Name = name!("day-death");
/// Public: an action decided the game, which the end check will announce. Data: unit.
pub const DAY_RESULT: Name = name!("day-result");

/// The `use` action.
pub const USE: Name = name!("use");
/// The `answer` action.
pub const ANSWER: Name = name!("answer");
/// The `decide` action.
pub const DECIDE: Name = name!("decide");

/// Truth only: the actions waiting for answers, on the game, in the order they began to wait.
const PENDING: Fact = Fact(name!("day-pending"));
/// Truth only: each seat's offers as last published, on the game.
const OFFERED: Fact = Fact(name!("day-offered"));

const ACTIONS: Name = name!("actions");
const ABILITY: Name = name!("ability");
const PUBLIC: Name = name!("public");
const REVEAL: Name = name!("reveal");
const NARRATOR_CHOICES: Name = name!("narrator-choices");
const CHOICE: Name = name!("choice");
const CLAIM: Name = name!("claim");
const ASK: Name = name!("ask");
const BY: Name = name!("by");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const ASKED: Name = name!("asked");
const ANSWERS: Name = name!("answers");
const QUESTION: Name = name!("question");
const TOLD: Name = name!("told");
const N: Name = name!("n");
const OPTIONAL: Name = name!("optional");
const OPTIONS: Name = name!("options");

/// The day actions module.
#[derive(Debug, Clone, Default)]
pub struct DayActions {
    rules: Option<Arc<Rules>>,
}

impl DayActions {
    /// Day actions using the abilities in a pack's rules. Without rules, nobody has any.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

/// One action the phase offers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Action {
    ability: Name,
    public: bool,
}

/// The module's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Settings {
    actions: Vec<Action>,
    reveal: Option<Fact>,
    narrator: NarratorChoices,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let f = Fields::new(settings, &[ACTIONS, REVEAL, NARRATOR_CHOICES])?;
        let list = f
            .get(&ACTIONS)
            .ok_or(SettingsError::Missing(ACTIONS))?
            .as_list()
            .ok_or_else(|| wrong(&ACTIONS, "a list of actions"))?;
        let mut actions = Vec::new();
        for entry in list {
            let a = Fields::new(entry, &[ABILITY, PUBLIC])?;
            actions.push(Action {
                ability: a.name(&ABILITY)?.ok_or(SettingsError::Missing(ABILITY))?,
                public: a.flag(&PUBLIC, true)?,
            });
        }
        let narrator = f.choice(
            &NARRATOR_CHOICES,
            &[
                (name!("defaults"), NarratorChoices::Defaults),
                (name!("ask"), NarratorChoices::Ask),
            ],
            NarratorChoices::Defaults,
        )?;
        Ok(Self {
            actions,
            reveal: f.name(&REVEAL)?.map(Fact),
            narrator,
        })
    }

    fn action(&self, ability: &Name) -> Option<&Action> {
        self.actions.iter().find(|a| a.ability == *ability)
    }
}

/// The abilities these settings offer, for the pack's checks.
pub(crate) fn turns(settings: &Value) -> Vec<Name> {
    Settings::parse(settings).map_or_else(
        |_| Vec::new(),
        |s| s.actions.into_iter().map(|a| a.ability).collect(),
    )
}

/// The role an ability lets anyone claim to use it, if any.
/// Whether a dead seat may use this action: its ability has `dead-ok`, and isn't a claim, which
/// only the living make.
fn works_dead(ability: &Ability) -> bool {
    ability.options.flags.dead_ok && claim(ability).is_none()
}

fn claim(ability: &Ability) -> Option<&Name> {
    match &ability.trigger {
        Trigger::Act { claim, .. } => claim.as_ref(),
        _ => None,
    }
}

fn module_event(name: Name, data: Value, visibility: Visibility) -> Event {
    event(DAY_ACTIONS, name, data, visibility)
}

/// The game a moment later, with these events applied.
struct After {
    state: GameState,
    history: Vec<Event>,
}

impl After {
    fn new(ctx: &ModuleContext<'_>, events: &[Event]) -> Self {
        let mut state = ctx.state.clone();
        for event in events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, ctx.at);
        }
        let history = ctx.history.iter().chain(events).cloned().collect();
        Self { state, history }
    }
}

/// The table as abilities find it after these events.
fn table<'a>(rules: &'a Rules, ctx: &ModuleContext<'_>, after: &'a After) -> Table<'a> {
    Table {
        rules,
        state: &after.state,
        history: &after.history,
        at: ctx.at,
    }
}

impl DayActions {
    /// A seat uses an action.
    fn use_action(
        &self,
        ctx: &ModuleContext<'_>,
        settings: &Settings,
        by: SeatId,
        args: &Value,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let queue = waiting(ctx.state);
        // Only the user's own waiting action holds them up, so this says nothing about others.
        if queue.iter().any(|w| w.action.by == by) {
            return Err(Refusal(name!("busy")));
        }
        let ability = args
            .get(&ABILITY)
            .and_then(Value::as_name)
            .ok_or(Refusal(name!("bad-args")))?;
        let action = settings
            .action(ability)
            .ok_or(Refusal(name!("not-a-day-action")))?;
        let dead_ok = self
            .rules
            .as_deref()
            .and_then(|rules| rules.ability(ability))
            .is_some_and(works_dead);
        if !shown_alive(ctx.state, by) && !dead_ok {
            return Err(Refusal(name!("dead")));
        }
        let offer = offered(ctx.state, by)
            .into_iter()
            .find(|o| o.get(&ABILITY).and_then(Value::as_name) == Some(ability))
            .ok_or(Refusal(name!("not-yours")))?;
        let ask = offer.get(&ASK).unwrap_or(&Value::Unit);
        let given = args.get(&CHOICE).unwrap_or(&Value::Unit);
        let choice = match ask {
            Value::Unit => Value::Unit,
            ask => {
                let options = match ask.get(&OPTIONS) {
                    Some(Value::List(options)) => options.clone(),
                    _ => Vec::new(),
                };
                let n = ask.get(&N).and_then(Value::as_int).unwrap_or(1);
                let n = u32::try_from(n).unwrap_or(1);
                let optional = ask.get(&OPTIONAL).and_then(Value::as_bool).unwrap_or(false);
                let choice = read_answer(&options, given);
                if !answer_fits(ctx.state, &options, n, optional, &choice) {
                    return Err(Refusal(name!("bad-target")));
                }
                choice
            }
        };
        let mut data = BTreeMap::from([
            (BY, Value::Seat(by)),
            (ABILITY, Value::Name(ability.clone())),
            (CHOICE, choice.clone()),
        ]);
        let mut events = Vec::new();
        if action.public {
            if let Some(role) = offer.get(&CLAIM) {
                data.insert(CLAIM, role.clone());
            }
            events.push(module_event(
                DAY_ACTION,
                Value::Map(data),
                Visibility::Public,
            ));
        } else {
            events.push(module_event(
                DAY_ACTION_SECRET,
                Value::Map(data),
                Visibility::seat(by),
            ));
        }
        let pending = Pending {
            by,
            ability: ability.clone(),
            choice,
            public: action.public,
            answers: Choices::default(),
        };
        self.proceed(ctx, settings, pending, queue, events, rng)
    }

    /// Runs an action as far as it goes: to the end, or to the next answer it needs. `queue` is
    /// every other action waiting.
    fn proceed(
        &self,
        ctx: &ModuleContext<'_>,
        settings: &Settings,
        pending: Pending,
        mut queue: Vec<Waiting>,
        mut events: Vec<Event>,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let rules = self
            .rules
            .as_deref()
            .ok_or(Refusal(name!("no-abilities")))?;
        let narrator = settings.narrator == NarratorChoices::Ask;
        let after = After::new(ctx, &events);
        let table = table(rules, ctx, &after);
        let mut answers = pending.answers.clone();
        let mut chosen = false;
        let done = loop {
            let run = table.activate(pending.by, &pending.ability, &answers, narrator, rng);
            match run {
                Some(Resolution::Done(done)) => break done.events,
                Some(Resolution::Asks(prompt)) => match prompt.asked {
                    Asked::Seat(seat) if seat == pending.by && !chosen => {
                        chosen = true;
                        answers.0.insert(prompt.key.clone(), pending.choice.clone());
                    }
                    Asked::Seat(seat) if seat != pending.by => {
                        queue.push(wait(pending, Some(seat), &prompt));
                        settle(queue, &mut events);
                        update_offers(rules, ctx, settings, &mut events, rng);
                        return Ok(events);
                    }
                    Asked::Facilitator => {
                        queue.push(wait(pending, None, &prompt));
                        settle(queue, &mut events);
                        update_offers(rules, ctx, settings, &mut events, rng);
                        return Ok(events);
                    }
                    // Its user asked twice, or a team: the pack's checks keep these out.
                    Asked::Seat(_) | Asked::Team(_) => break Vec::new(),
                },
                // It can't run, or an answer doesn't fit: nothing comes of it.
                None => break Vec::new(),
            }
        };
        // What abilities did, and what hearing of the deaths it told made them do.
        let told = table.tell(done, settings.reveal.as_ref(), rng);
        let mut dead: Vec<Value> = Vec::new();
        for seat in told.iter().filter_map(death_announced) {
            if !dead.contains(&Value::Seat(seat)) {
                dead.push(Value::Seat(seat));
            }
        }
        let decided = told.iter().any(|event| {
            matches!(event, Event::Module { module, name, .. }
                if *module == ABILITIES && *name == RESULT)
        });
        events.extend(told);
        settle(queue, &mut events);
        if !dead.is_empty() {
            events.push(module_event(
                DAY_DEATH,
                map([(SEATS, Value::List(dead))]),
                Visibility::Public,
            ));
        }
        if decided {
            events.push(module_event(DAY_RESULT, Value::Unit, Visibility::Public));
        }
        update_offers(rules, ctx, settings, &mut events, rng);
        Ok(events)
    }

    /// A seat, or the Narrator for it, answers what the waiting action asks it.
    fn answer(
        &self,
        ctx: &ModuleContext<'_>,
        settings: &Settings,
        seat: SeatId,
        given: &Value,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let mut queue = waiting(ctx.state);
        // A seat answers the first thing it was asked; anything else for it waits its turn. The
        // refusal is the same whether or not anyone else has been asked something.
        let at = queue
            .iter()
            .position(|w| w.asked == Some(seat))
            .ok_or(Refusal(name!("not-asked")))?;
        let Waiting {
            mut action,
            question: q,
            ..
        } = queue.remove(at);
        let answer = read_answer(&q.options, given);
        if !answer_fits(ctx.state, &q.options, q.n, q.optional, &answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        let data = map([
            (BY, Value::Seat(action.by)),
            (SEAT, Value::Seat(seat)),
            (ANSWER, answer.clone()),
        ]);
        let event = if action.public {
            module_event(DAY_ANSWERED, data, Visibility::Public)
        } else {
            module_event(DAY_ANSWERED_SECRET, data, Visibility::seat(seat))
        };
        action.answers.0.insert(q.key, answer);
        self.proceed(ctx, settings, action, queue, vec![event], rng)
    }

    /// The Narrator answers what the waiting action leaves to them.
    fn decide(
        &self,
        ctx: &ModuleContext<'_>,
        settings: &Settings,
        given: &Value,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let mut queue = waiting(ctx.state);
        // `{by, answer}` names the action; the answer alone goes to the one waiting longest.
        let (by, given) = match given.get(&BY).and_then(Value::as_seat) {
            Some(by) => (Some(by), given.get(&ANSWER).unwrap_or(&Value::Unit)),
            None => (None, given),
        };
        let at = queue
            .iter()
            .position(|w| w.asked.is_none() && by.is_none_or(|by| w.action.by == by))
            .ok_or(Refusal(name!("nothing-to-decide")))?;
        let Waiting {
            mut action,
            question: q,
            ..
        } = queue.remove(at);
        let (given, note) = judged_answer(q.note, given)?;
        let answer = read_answer(&q.options, &given);
        if !answer_fits(ctx.state, &q.options, q.n, q.optional, &answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        let noted = note.map(|words| judge_noted(DAY_ACTIONS, &q.key.ability, q.key.holder, words));
        action.answers.0.insert(q.key, answer);
        self.proceed(
            ctx,
            settings,
            action,
            queue,
            noted.into_iter().collect(),
            rng,
        )
    }
}

impl Module for DayActions {
    fn id(&self) -> ModuleId {
        DAY_ACTIONS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(DAY_OFFERS, VisibilityClass::Seats),
            EventDecl::new(DAY_ACTION, VisibilityClass::Public),
            EventDecl::new(DAY_ACTION_SECRET, VisibilityClass::Seats),
            EventDecl::new(DAY_ASKED, VisibilityClass::Seats),
            EventDecl::new(DAY_ANSWERED, VisibilityClass::Public),
            EventDecl::new(DAY_ANSWERED_SECRET, VisibilityClass::Seats),
            EventDecl::new(DAY_DEATH, VisibilityClass::Public),
            EventDecl::new(DAY_RESULT, VisibilityClass::Public),
            EventDecl::new(JUDGE_NOTED, VisibilityClass::TruthOnly),
        ]
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, phase: &PhaseId, settings: &Value) -> Result<(), String> {
        let settings = Settings::parse(settings).map_err(|e| e.to_string())?;
        let mut seen = BTreeSet::new();
        for action in &settings.actions {
            let id = &action.ability;
            if !seen.insert(id) {
                return Err(format!("{id} is listed twice"));
            }
            let Some(rules) = &self.rules else {
                continue;
            };
            let ability = rules
                .ability(id)
                .ok_or_else(|| format!("there's no ability {id}"))?;
            if !matches!(ability.trigger, Trigger::Act { .. }) || !takes_turns(ability, phase) {
                return Err(format!("{id} can't be used in this phase"));
            }
            check_asks(rules, id, claim(ability).is_some(), action.public)?;
            if settings.narrator == NarratorChoices::Defaults && judged(rules, ability) {
                return Err(narrator_needed(id));
            }
        }
        Ok(())
    }

    /// On hearing anything, every seat's offers are told again where they've changed, so a seat
    /// another module killed is offered its `dead-ok` actions at once. Answering for the rules, it
    /// tells the deaths a Narrator's correction announced or revealed, and asks for the end check
    /// as for any death by day ([ADR 0042](../../../../../docs/adr/0042-modules-hear-each-other.md)).
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let (Some(rules), Ok(settings)) = (&self.rules, Settings::parse(ctx.settings)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if *from == (Heard::Narrator { answers: true }) {
            let told = Table::new(rules, ctx).hear_correction(events, rng);
            let mut dead: Vec<Value> = Vec::new();
            for seat in events.iter().chain(&told).filter_map(death_announced) {
                if !dead.contains(&Value::Seat(seat)) {
                    dead.push(Value::Seat(seat));
                }
            }
            out.extend(told);
            if !dead.is_empty() {
                out.push(module_event(
                    DAY_DEATH,
                    map([(SEATS, Value::List(dead))]),
                    Visibility::Public,
                ));
            }
        }
        let told_anything = !out.is_empty();
        update_offers(rules, ctx, &settings, &mut out, rng);
        let offers_changed = out
            .iter()
            .any(|e| matches!(e, Event::Module { name, .. } if *name == DAY_OFFERS));
        if !told_anything && !offers_changed {
            return Vec::new();
        }
        out
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let mut events = vec![set_game(PENDING, Value::Unit)];
        // Bad settings are caught when the pack is compiled; here they mean nothing is offered.
        if let (Some(rules), Ok(settings)) = (&self.rules, Settings::parse(ctx.settings)) {
            update_offers(rules, ctx, &settings, &mut events, rng);
        }
        events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let settings = Settings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let args = &command.args;
        let for_seat = || args.get(&SEAT).and_then(Value::as_seat);
        match (&command.actor, command.action.as_str()) {
            (Actor::Seat(seat), "use") => self.use_action(ctx, &settings, *seat, args, rng),
            (Actor::Facilitator, "use") => {
                let seat = for_seat().ok_or(Refusal(name!("bad-args")))?;
                let inner = args.get(&USE).ok_or(Refusal(name!("bad-args")))?;
                self.use_action(ctx, &settings, seat, inner, rng)
            }
            (Actor::Seat(seat), "answer") => self.answer(ctx, &settings, *seat, args, rng),
            (Actor::Facilitator, "answer") => {
                let seat = for_seat().ok_or(Refusal(name!("bad-args")))?;
                let answer = args.get(&ANSWER).unwrap_or(&Value::Unit);
                self.answer(ctx, &settings, seat, answer, rng)
            }
            (Actor::Facilitator, "decide") => self.decide(ctx, &settings, args, rng),
            (_, "use" | "answer" | "decide") => Err(Refusal(name!("not-allowed"))),
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        let events: Vec<(&Name, &Value)> = of_module(view.this_phase(), &DAY_ACTIONS).collect();
        let mut offers = Vec::new();
        if let Some(ask) = asked_of(&events, view.seat) {
            offers.push(ask_offer(view, ask));
        }
        let listed = events
            .iter()
            .rev()
            .find(|(name, _)| **name == DAY_OFFERS)
            .and_then(|(_, data)| data.get(&ACTIONS)?.as_list())
            .unwrap_or_default();
        for offer in listed {
            offers.extend(use_offer(view, offer));
        }
        offers
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        NarratorParts {
            offers: waiting(state)
                .iter()
                .filter(|w| w.asked.is_none())
                .map(decision)
                .collect(),
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        // The end check announces the result straight after, so it needs no line of its own.
        if *name == DAY_OFFERS || *name == DAY_RESULT {
            return None;
        }
        if *name == JUDGE_NOTED {
            return Some(judge_noted_story(data));
        }
        let alone = data.get(&CHOICE) == Some(&Value::Unit);
        if alone && (*name == DAY_ACTION || *name == DAY_ACTION_SECRET) {
            let mut text = describe::story(name, data);
            "day-action-alone".clone_into(&mut text.key);
            return Some(text);
        }
        Some(describe::story(name, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        let language = WORKING.into_iter().map(Fact);
        [PENDING, OFFERED].into_iter().chain(language).collect()
    }
}

/// Checks what an action asks: its user once at most, other seats one at a time, and the
/// Narrator. A claimed action is public and asks its user for one seat at most.
fn check_asks(rules: &Rules, id: &Name, claimed: bool, public: bool) -> Result<(), String> {
    if claimed && !public {
        return Err(format!("{id} can be claimed, so it must be public"));
    }
    for version in rules.versions(id) {
        let picks = needs(&version).picks;
        let mine: Vec<_> = picks.iter().filter(|p| p.by == Chooser::Me).collect();
        if mine.len() > 1 {
            return Err(format!("{id} asks its user more than once"));
        }
        if picks
            .iter()
            .any(|p| matches!(p.by, Chooser::Team(_) | Chooser::Each(_)))
        {
            return Err(format!(
                "{id} asks a team or everyone, which day actions can't yet"
            ));
        }
        if claimed && mine.iter().any(|pick| !is_one_seat(pick)) {
            return Err(format!(
                "{id} can be claimed, so it may ask its user one seat at most"
            ));
        }
    }
    Ok(())
}
