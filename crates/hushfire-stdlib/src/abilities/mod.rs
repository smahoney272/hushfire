//! Running a pack's abilities from the standard modules
//! ([ADR 0020](../../../../docs/adr/0020-abilities-in-packs.md)).
//!
//! The [vote](crate::day::vote) runs what hears the day's voting, counts ballots, changes a vote's
//! result and reacts to an execution.
//! The [night order](crate::night) and the [last shot](crate::last_shot) decide who has a turn and
//! when. What a turn does is the role's ability, written in the
//! [ability language](hushfire_engine::language). A turn is the seat, its ability and the one
//! choice its prompt gave.
//!
//! - **A choice the ability doesn't allow does nothing.** Refusing it could tell the player
//!   something they don't know, such as that their target died earlier the same night.
//! - **A turn asks its holder one thing at most, and the Narrator as much as it needs.** The holder
//!   answers before the turn runs. The Narrator answers as it runs: which true answer, a false one
//!   for a malfunctioning ability, whether a "might" happens. Without a Narrator those choices use
//!   their defaults. [`problems`] and the modules' own settings checks refuse abilities that would
//!   ask anyone else, along with the parts of the language no standard module supports yet.
//! - **Deaths are kept from the table.** An ability changes the truth. The module that gave the
//!   turn announces the death when its release point comes.
//!
//! # Reacting to a death
//!
//! An ability with the trigger `{ event: { event: death } }` runs when anyone dies, whether an
//! ability killed them or the table voted them out. The event's `cause` is `execution` for a vote,
//! so a filter can ask for one or the other. The seat that died is already dead by then, so an
//! ability that reacts to its own holder's death needs the `dead-ok` flag:
//!
//! ```yaml
//! trigger: { event: { event: death, filter: { cmp: [{ field: { of: event, field: cause } }, eq, { name: execution }] } } }
//! ```
//!
//! An exile's `cause` is `exile`: a death, but not an execution.
//!
//! # Learning of a death
//!
//! An ability with the trigger `{ event: { event: death-told } }` runs when the table is told of
//! a death, rather than when it happened: at the night's release point, at an execution, or when a
//! day action's death is announced ([ADR 0040]). The event's `victim` is the seat. A holder that acts on learning it died needs `dead-ok`, and a
//! filter on the victim:
//!
//! ```yaml
//! trigger: { event: { event: death-told, filter: { cmp: [{ field: { of: event, field: victim } }, eq, me] } } }
//! ```
//!
//! Only truth viewers see the event: the table learns of the death from its announcement. What
//! the ability does is told as the death is.
//!
//! [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md
//!
//! # The Narrator's note on a judged ability
//!
//! When the Narrator says a judged ability is done, they may write a note of what they did, or
//! must, if its `judge` says `note: required`. The words are kept outside the log, like every
//! free text ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)), and the module that
//! asked raises [`JUDGE_NOTED`] with them, which only the Narrator sees.

use std::collections::BTreeMap;

use hushfire_engine::event::{Event, PhaseEntry};
use hushfire_engine::id::{BatchIndex, Fact, FreeTextRef, Name, PhaseId, SeatId};
use hushfire_engine::language::ast::{Ability, Chooser, Edge, Note, Trigger};
use hushfire_engine::language::events;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::run::{
    self, Asked, Choices, Fire, Host, Prompt, Prompts, Resolution,
};
use hushfire_engine::language::store::{Boundary, HIDDEN_DEATH};
use hushfire_engine::language::survey::{self, needs};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Heard, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::day::clock::day_number;
use crate::night;

mod checks;
mod deaths;

use checks::choices;
pub use checks::problems;
pub(crate) use checks::{
    check_asks_no_other, check_one_seat, check_turn, is_one_seat, narrator_needed,
};
use deaths::tell_once;
pub(crate) use deaths::{announce_life, death_announced, life_changed, reveal_hidden_deaths};

/// The game as a pack's abilities find it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Table<'a> {
    pub(crate) rules: &'a Rules,
    pub(crate) state: &'a GameState,
    /// Every event so far, this batch's included.
    pub(crate) history: &'a [Event],
    pub(crate) at: BatchIndex,
}

impl<'a> Table<'a> {
    pub(crate) fn new(rules: &'a Rules, ctx: &ModuleContext<'a>) -> Self {
        Self {
            rules,
            state: ctx.state,
            history: ctx.history,
            at: ctx.at,
        }
    }

    /// The choice a seat's turn with an ability would ask it for now, if any. The Narrator's
    /// choices aren't asked here, and the random stream doesn't move.
    pub(crate) fn asks(
        &self,
        seat: SeatId,
        ability: &Name,
        which: Which,
        even_if_dead: bool,
        rng: &DetRng,
    ) -> Option<Prompt> {
        let fire = which.fire(seat, ability, even_if_dead);
        let mut rng = rng.clone();
        let asked = self.resolve(&fire, &Choices::default(), Prompts::Ask, false, &mut rng);
        match asked {
            Some(Resolution::Asks(prompt)) if prompt.asked == Asked::Seat(seat) => Some(*prompt),
            _ => None,
        }
    }

    /// Gives a seat its turn with an ability and returns what it did. `choice` is the seat's answer
    /// to what the ability asks it, or unit for nothing. `others` says whom else it asks. The
    /// random stream moves on only if the ability ran.
    #[expect(clippy::too_many_arguments, reason = "one argument per part of a turn")]
    pub(crate) fn turn(
        &self,
        seat: SeatId,
        ability: &Name,
        which: Which,
        choice: &Value,
        even_if_dead: bool,
        others: Others<'_>,
        rng: &mut DetRng,
    ) -> Turn {
        let mut asked = self
            .rules
            .versions(ability)
            .into_iter()
            .flat_map(|version| choices(&needs(&version)))
            .filter(|pick| pick.by == Chooser::Me);
        if *choice == Value::Unit && asked.any(|pick| !pick.optional) {
            return Turn::Done(Vec::new());
        }
        let fire = which.fire(seat, ability, even_if_dead);
        let before = rng.clone();
        let (mut given, prompts, narrator) = match others {
            Others::Nobody => (Choices::default(), Prompts::Defaults, false),
            Others::Asked { given, narrator } => (given.clone(), Prompts::Ask, narrator),
        };
        // The first run finds what the seat is asked, and the second runs with its answer.
        if let Some(Resolution::Asks(prompt)) =
            self.resolve(&fire, &given, Prompts::Ask, false, rng)
            && prompt.asked == Asked::Seat(seat)
        {
            given.0.insert(prompt.key, choice.clone());
        }
        rng.clone_from(&before);
        match self.resolve(&fire, &given, prompts, narrator, rng) {
            Some(Resolution::Done(done)) => Turn::Done(done.events),
            Some(Resolution::Asks(prompt)) => {
                *rng = before;
                Turn::Asks(prompt)
            }
            // An answer the ability doesn't allow: nothing comes of it.
            None => {
                *rng = before;
                Turn::Done(Vec::new())
            }
        }
    }

    /// The game takes a turn with one of its own abilities, as a rule the night runs. What it
    /// asks, it asks the Narrator: `narrator` holds what they've decided so far, or is `None` if
    /// their choices use their defaults. The random stream moves on only if the ability ran.
    pub(crate) fn game_turn(
        &self,
        ability: &Name,
        narrator: Option<&Choices>,
        rng: &mut DetRng,
    ) -> Turn {
        let fire = Fire::GameTurn {
            ability: ability.clone(),
        };
        let before = rng.clone();
        let given = narrator.cloned().unwrap_or_default();
        let (prompts, facilitator) = match narrator {
            Some(_) => (Prompts::Narrator, true),
            None => (Prompts::Defaults, false),
        };
        match self.resolve(&fire, &given, prompts, facilitator, rng) {
            Some(Resolution::Done(done)) => Turn::Done(done.events),
            Some(Resolution::Asks(prompt)) => {
                *rng = before;
                Turn::Asks(prompt)
            }
            None => {
                *rng = before;
                Turn::Done(Vec::new())
            }
        }
    }

    /// Whether a seat could use an ability it activates now, and what the ability first asks it.
    /// It can't if it doesn't hold the ability, the ability isn't used in this phase, or its
    /// guard or use limit rules it out. Whether its holder is dead is the caller's to decide, from
    /// what the table was told (ADR 0040). The Narrator's choices aren't asked, and the random
    /// stream doesn't move.
    pub(crate) fn usable(&self, seat: SeatId, ability: &Name, rng: &DetRng) -> Usable {
        let fire = Fire::Act {
            seat,
            ability: ability.clone(),
            even_if_dead: true,
        };
        let mut rng = rng.clone();
        match self.resolve(&fire, &Choices::default(), Prompts::Ask, false, &mut rng) {
            None => Usable::No,
            Some(Resolution::Asks(prompt)) if prompt.asked == Asked::Seat(seat) => {
                Usable::Asking(prompt)
            }
            Some(Resolution::Asks(_) | Resolution::Done(_)) => Usable::Yes,
        }
    }

    /// A seat activates an ability, with the answers given so far. It asks whoever the ability
    /// asks next, the Narrator only if `narrator` is true, or runs. `None` if it can't run, or an
    /// answer doesn't fit. The random stream moves on only if it ran.
    pub(crate) fn activate(
        &self,
        seat: SeatId,
        ability: &Name,
        answers: &Choices,
        narrator: bool,
        rng: &mut DetRng,
    ) -> Option<Resolution> {
        let fire = Fire::Act {
            seat,
            ability: ability.clone(),
            even_if_dead: false,
        };
        self.resolve(&fire, answers, Prompts::Ask, narrator, rng)
    }

    /// Executes a seat and runs whatever reacts to it. Nothing if abilities couldn't run.
    pub(crate) fn execute(&self, victim: SeatId, rng: &mut DetRng) -> Option<Vec<Event>> {
        self.kill(victim, events::EXECUTION, rng)
    }

    /// Kills a seat with this cause, and runs whatever prevents or reacts to it. Nothing if
    /// abilities couldn't run.
    pub(crate) fn kill(&self, victim: SeatId, cause: Name, rng: &mut DetRng) -> Option<Vec<Event>> {
        let fire = Fire::Death { victim, cause };
        match self.resolve(&fire, &Choices::default(), Prompts::Defaults, false, rng)? {
            Resolution::Done(done) => Some(done.events),
            Resolution::Asks(_) => None,
        }
    }

    /// What the game's rules make of the Narrator's correction, for the module that answers for
    /// them ([ADR 0042](../../../../docs/adr/0042-modules-hear-each-other.md)): a death it announced
    /// is told, and a hidden death it revealed by clearing `hidden-death` is announced and told,
    /// each raising `death-told` and running what hears it. The correction's own events, already
    /// committed, aren't returned again.
    pub(crate) fn hear_correction(&self, events: &[Event], rng: &mut DetRng) -> Vec<Event> {
        // A correction to the truth alone tells nobody, as before, unless it reveals a hidden
        // death: the Narrator's board announces a death it sets with a correction of its own.
        let revealed = |event: &Event| match event {
            Event::TruthSet {
                subject: Subject::Seat(seat),
                fact,
                value: Value::Unit,
            } if fact.0 == HIDDEN_DEATH => Some(*seat),
            _ => None,
        };
        let mut done: Vec<Event> = events
            .iter()
            .filter_map(revealed)
            .flat_map(|seat| announce_life(self.state, seat, None))
            .collect();
        let announced: Vec<Event> = events
            .iter()
            .filter(|e| death_announced(e).is_some())
            .cloned()
            .collect();
        done.extend(announced.iter().cloned());
        if done.is_empty() {
            return Vec::new();
        }
        let mut told = self.tell(done, None, rng);
        for event in &announced {
            if let Some(at) = told.iter().position(|e| e == event) {
                told.remove(at);
            }
        }
        told
    }

    /// Runs what listens to events another module has just committed. The table's state holds
    /// them already, and its history doesn't yet. Returns what the abilities did.
    pub(crate) fn hear(&self, events: Vec<Event>, rng: &mut DetRng) -> Vec<Event> {
        let fire = Fire::Events(events);
        match self.resolve(&fire, &Choices::default(), Prompts::Defaults, false, rng) {
            Some(Resolution::Done(done)) => done.events,
            _ => Vec::new(),
        }
    }

    /// As [`Table::hear`], asking the Narrator for their choices, with the answers given so far.
    /// The random stream moves on only if the abilities ran. `None` if they couldn't, or an answer
    /// doesn't fit.
    pub(crate) fn hear_asking(
        &self,
        events: Vec<Event>,
        answers: &Choices,
        rng: &mut DetRng,
    ) -> Option<Resolution> {
        let fire = Fire::Events(events);
        self.resolve(&fire, answers, Prompts::Narrator, true, rng)
    }

    /// Lets intercepts see an event another module is about to commit. Returns its data
    /// afterwards, or `None` if one cancelled it, and what the abilities did.
    pub(crate) fn intercept(
        &self,
        event: Name,
        data: Value,
        rng: &mut DetRng,
    ) -> (Option<Value>, Vec<Event>) {
        let fire = Fire::Pending {
            event,
            data: data.clone(),
        };
        match self.resolve(&fire, &Choices::default(), Prompts::Defaults, false, rng) {
            Some(Resolution::Done(done)) => (done.pending, done.events),
            _ => (Some(data), Vec::new()),
        }
    }

    /// Who the rules and abilities put in a channel now. `None` if it's closed, or the rules can't
    /// say.
    pub(crate) fn channel(&self, channel: &Name) -> Option<run::ChannelSeats> {
        let host = Host {
            rules: self.rules,
            history: self.history,
            counters: &self.counters(),
            choices: &Choices::default(),
            prompts: Prompts::Defaults,
            facilitator: false,
            at: self.at,
        };
        run::channel_seats(&host, self.state, channel)
            .ok()
            .flatten()
    }

    /// Answers a query that abilities' statics contribute to, such as `vote-weight`. `None` if
    /// the rules couldn't answer it.
    pub(crate) fn query(&self, query: &Name, args: Vec<Value>) -> Option<Value> {
        let host = Host {
            rules: self.rules,
            history: self.history,
            counters: &self.counters(),
            choices: &Choices::default(),
            prompts: Prompts::Defaults,
            facilitator: false,
            at: self.at,
        };
        run::query(&host, self.state, query, args).ok()
    }

    /// What everyone sees of something abilities did in a phase with no secrets to keep: first who
    /// died or came back, then what players were told. Whatever lasts until the end of the phase
    /// then ends.
    pub(crate) fn settle(
        &self,
        done: Vec<Event>,
        reveal: Option<&Fact>,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let mut events = self.tell(done, reveal, rng);
        let mut state = self.state.clone();
        for event in &events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, self.at);
        }
        let history: Vec<Event> = self.history.iter().chain(&events).cloned().collect();
        let after = Table {
            state: &state,
            history: &history,
            ..*self
        };
        events.extend(after.expire(Boundary::PhaseEnd, rng));
        events
    }

    /// What everyone sees of something abilities did in a phase with no secrets to keep: first who
    /// died or came back, then what players were told. Each death the table is told of then raises
    /// [`DEATH_TOLD`](events::DEATH_TOLD), which abilities hear, and what they do is told the same way.
    pub(crate) fn tell(
        &self,
        done: Vec<Event>,
        reveal: Option<&Fact>,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let mut state = self.state.clone();
        let mut history = self.history.to_vec();
        let mut out = Vec::new();
        let mut done = done;
        // Each round tells a death, so a round for each seat is enough unless abilities keep
        // bringing seats back. Any deaths left over are still told, but nothing hears them.
        let mut rounds = self.state.seats.len();
        loop {
            let told = tell_once(&mut state, done, reveal, self.at);
            history.extend(told.iter().cloned());
            let deaths: Vec<Event> = told
                .iter()
                .filter_map(death_announced)
                .map(events::death_told)
                .collect();
            out.extend(told);
            if deaths.is_empty() {
                break;
            }
            for event in &deaths {
                // The engine reports an event that doesn't fit when it applies it.
                let _ = state.apply(event, self.at);
            }
            out.extend(deaths.iter().cloned());
            let Some(left) = rounds.checked_sub(1) else {
                break;
            };
            rounds = left;
            let heard = Table {
                state: &state,
                history: &history,
                ..*self
            };
            done = heard.hear(deaths.clone(), rng);
            history.extend(deaths);
            if done.is_empty() {
                break;
            }
        }
        out
    }

    /// Ends whatever lasts until this boundary.
    pub(crate) fn expire(&self, boundary: Boundary, rng: &mut DetRng) -> Vec<Event> {
        let fire = Fire::Expire(boundary);
        match self.resolve(&fire, &Choices::default(), Prompts::Defaults, false, rng) {
            Some(Resolution::Done(done)) => done.events,
            _ => Vec::new(),
        }
    }

    fn resolve(
        &self,
        fire: &Fire,
        choices: &Choices,
        prompts: Prompts,
        facilitator: bool,
        rng: &mut DetRng,
    ) -> Option<Resolution> {
        let host = Host {
            rules: self.rules,
            history: self.history,
            counters: &self.counters(),
            choices,
            prompts,
            facilitator,
            at: self.at,
        };
        run::resolve(&host, self.state, fire, rng).ok()
    }

    /// How many times each phase has started, how many phases have in all, and the night and day
    /// numbers players see.
    fn counters(&self) -> BTreeMap<Name, i64> {
        let mut counters: BTreeMap<Name, i64> = BTreeMap::new();
        for event in self.history {
            if let Event::PhaseEntered { phase, entry } = event
                && *entry != PhaseEntry::Resume
            {
                for name in [phase.0.clone(), name!("phase")] {
                    let count = counters.entry(name).or_default();
                    *count = count.saturating_add(1);
                }
            }
        }
        let numbers = [
            (name!("night"), night::number(self.state)),
            (name!("day"), day_number(self.state)),
        ];
        for (name, number) in numbers {
            if number > 0 {
                counters.insert(name, i64::from(number));
            }
        }
        counters
    }
}

/// Which of a seat's copies of an ability a turn runs, and whether it's the seat's owed first night
/// as the ability's role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Which {
    /// The copy, counting from 0 in the order the language lists what a seat holds.
    pub(crate) copy: usize,
    /// Whether what runs on the first night runs too.
    pub(crate) first: bool,
}

impl Which {
    fn fire(self, seat: SeatId, ability: &Name, even_if_dead: bool) -> Fire {
        Fire::Turn {
            seat,
            ability: ability.clone(),
            even_if_dead,
            copy: self.copy,
            first: self.first,
        }
    }
}

/// Whether a seat could use an ability now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Usable {
    /// It couldn't.
    No,
    /// It could, and the ability asks its user nothing first.
    Yes,
    /// It could, and the ability first asks its user this.
    Asking(Box<Prompt>),
}

/// Whom a seat's turn asks, besides the seat itself.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Others<'c> {
    /// Nobody: every choice left to anyone else uses its default.
    Nobody,
    /// Other seats it asks (ADR 0039), and the Narrator if `narrator`, with the answers `given`
    /// so far.
    Asked {
        /// The answers so far.
        given: &'c Choices,
        /// Whether the Narrator is asked, or their choices use their defaults.
        narrator: bool,
    },
}

/// What a turn came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Turn {
    /// It ran, or did nothing, with these events.
    Done(Vec<Event>),
    /// Someone has to answer this before it can run: the Narrator, or a seat other than the one
    /// taking the turn. Nothing is committed.
    Asks(Box<Prompt>),
}

impl Turn {
    /// The events, treating a question as nothing done.
    pub(crate) fn events(self) -> Vec<Event> {
        match self {
            Self::Done(events) => events,
            Self::Asks(_) => Vec::new(),
        }
    }
}

/// What a module that runs abilities does on hearing: if it answers for the rules, what the
/// game's rules make of the Narrator's correction ([`Table::hear_correction`]), and otherwise
/// nothing ([ADR 0042](../../../../docs/adr/0042-modules-hear-each-other.md)).
pub(crate) fn answer_correction(
    rules: Option<&Rules>,
    ctx: &ModuleContext<'_>,
    from: &Heard,
    events: &[Event],
    rng: &mut DetRng,
) -> Vec<Event> {
    match (rules, from) {
        (Some(rules), Heard::Narrator { answers: true }) => {
            Table::new(rules, ctx).hear_correction(events, rng)
        }
        _ => Vec::new(),
    }
}

/// Events a module publishes, and what abilities do on hearing of them, told to the table. `before`
/// is what the module has done already in this batch.
pub(crate) fn raise(
    rules: Option<&Rules>,
    ctx: &ModuleContext<'_>,
    before: &[Event],
    raised: Vec<Event>,
    rng: &mut DetRng,
) -> Vec<Event> {
    let Some(rules) = rules.filter(|_| !raised.is_empty()) else {
        return raised;
    };
    let mut state = ctx.state.clone();
    for event in before.iter().chain(&raised) {
        // The engine reports an event that doesn't fit when it applies it.
        let _ = state.apply(event, ctx.at);
    }
    let mut history: Vec<Event> = ctx.history.iter().chain(before).cloned().collect();
    let at = ctx.at;
    let hears = Table {
        rules,
        state: &state,
        history: &history,
        at,
    };
    let done = hears.hear(raised.clone(), rng);
    history.extend(raised.iter().cloned());
    let tells = Table {
        rules,
        state: &state,
        history: &history,
        at,
    };
    let told = tells.tell(done, None, rng);
    raised.into_iter().chain(told).collect()
}

/// Puts a seat to death for a module, with this cause, and tells the table. Abilities may stop it or
/// react to it. `reveal` is the fact everyone is told about whoever died. `before` is what the module
/// has done already in this batch.
pub(crate) fn put_out(
    rules: Option<&Rules>,
    ctx: &ModuleContext<'_>,
    before: &[Event],
    seat: SeatId,
    (cause, reveal): (Name, Option<&Fact>),
    rng: &mut DetRng,
) -> Vec<Event> {
    let mut state = ctx.state.clone();
    for event in before {
        // The engine reports an event that doesn't fit when it applies it.
        let _ = state.apply(event, ctx.at);
    }
    let Some(rules) = rules else {
        let death = Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: crate::day::ALIVE,
            value: Value::Bool(false),
        };
        let _ = state.apply(&death, ctx.at);
        let news = announce_life(&state, seat, reveal);
        return std::iter::once(death).chain(news).collect();
    };
    let history: Vec<Event> = ctx.history.iter().chain(before).cloned().collect();
    let table = Table {
        rules,
        state: &state,
        history: &history,
        at: ctx.at,
    };
    let done = table.kill(seat, cause, rng).unwrap_or_default();
    table.tell(done, reveal, rng)
}

/// Whether a seat's turn in `phase` can run an ability: it's used in that phase or in any, or runs
/// when it starts.
pub(crate) fn takes_turns(ability: &Ability, phase: &PhaseId) -> bool {
    match &ability.trigger {
        Trigger::Act { window, .. } => *window == phase.0 || window.as_str() == "any",
        Trigger::Phase { phase: p, edge, .. } => p == phase && *edge == Edge::Start,
        _ => false,
    }
}

/// Whether any version of an ability is carried out by the Narrator, with `judge`.
pub(crate) fn judged(rules: &Rules, ability: &Ability) -> bool {
    rules.versions(&ability.id).iter().any(survey::judges)
}

/// The Narrator wrote a note as they said a judged ability was done. Truth viewers only. Data:
/// `{ability, holder, words}`: the ability, the seat that holds it or unit for the game's own
/// rule, and the stored text.
pub const JUDGE_NOTED: Name = name!("judge-noted");

/// The most characters in a note on a judged ability, as in any of the Narrator's notes.
pub(crate) const NOTE_MOST: u32 = crate::notes::MOST;

/// The Narrator's answer to a question, split into the answer the ability is given and the note
/// written with it. A judged ability's question takes written words, which say it's done, or
/// nothing when its note is optional. No other question takes words.
pub(crate) fn judged_answer(
    note: Option<Note>,
    answer: &Value,
) -> Result<(Value, Option<FreeTextRef>), Refusal> {
    match (note, answer) {
        (Some(_), Value::Text(words)) => Ok((Value::Unit, Some(*words))),
        (Some(Note::Required), Value::Unit) => Err(Refusal(name!("note-needed"))),
        (None, Value::Text(_)) => Err(Refusal(name!("bad-answer"))),
        (_, answer) => Ok((answer.clone(), None)),
    }
}

/// The event that keeps the Narrator's note on a judged ability, for them alone.
pub(crate) fn judge_noted(
    module: hushfire_engine::id::ModuleId,
    ability: &Name,
    holder: Option<SeatId>,
    words: FreeTextRef,
) -> Event {
    Event::Module {
        module,
        name: JUDGE_NOTED,
        data: Value::Map(BTreeMap::from([
            (name!("ability"), Value::Name(ability.clone())),
            (name!("holder"), holder.map_or(Value::Unit, Value::Seat)),
            (name!("words"), Value::Text(words)),
        ])),
        visibility: Visibility::TruthOnly,
    }
}

/// The story line for a note on a judged ability, worded for the game's own rule when no seat
/// holds it.
pub(crate) fn judge_noted_story(data: &Value) -> hushfire_engine::screen::text::Text {
    let mut text = hushfire_engine::screen::describe::story(&JUDGE_NOTED, data);
    if data.get(&name!("holder")) == Some(&Value::Unit) {
        "judge-noted-game".clone_into(&mut text.key);
    }
    text
}
