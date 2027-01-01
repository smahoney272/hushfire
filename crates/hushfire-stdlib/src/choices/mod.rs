//! Secret simultaneous choices: seats choose at once, in secret, and the choices are revealed
//! together.
//!
//! The Narrator starts a round: picks its kind (`choice-kind`), then who is asked (`choice-who`).
//! Each seat asked gets a prompt of its own, never one shared with others, and can change its
//! answer until the Narrator closes the round (`choice-close`). Until then, nobody but the seat
//! and the Narrator knows what it chose, or whether it has chosen at all.
//!
//! | Kind          | Each seat chooses       | When the round closes                                           |
//! | ------------- | ----------------------- | --------------------------------------------------------------- |
//! | `live-or-die` | to live or to die       | The table learns it's closed. The Narrator learns if all lived. |
//! | `poll`        | whether to join, yes/no | The seats asked learn it's closed. The Narrator learns the rest. |
//! | `duel`        | a hand, of two seats    | Everyone sees both hands and who won. A missing hand is random. |
//! | `point`       | a living seat           | Everyone sees who pointed at whom, and who was pointed at most. |
//! | `countdown`   | a living seat           | As `point`, and it closes by itself when its countdown ends.    |
//!
//! A countdown is a deadline ([ADR 0030](../../../../docs/adr/0030-module-timers.md)) of
//! [`COUNTDOWN_SECONDS`], which everyone sees. When its timer fires the round closes and reveals
//! by itself. The Narrator can close it early, after which the timer changes nothing, or give
//! everyone more time (ADR 0005).
//! A poll is asked of its seats alone: the rest of the table never learns it happened. The other
//! kinds are announced, since the table sees who is asked.
//!
//! What follows from a result is the Narrator's to do, as with the [records](crate::records):
//! deaths are corrections, and an execution is the vote's own `execute`. Each seat's answer is
//! its `choice` truth fact, `{round, kind, choice}`, for abilities that read it.
//!
//! # Abilities
//!
//! With a pack's rules ([`Choices::with_rules`]), abilities also hear each round's result as it
//! closes: `live-or-die-result`, `poll-result`, `duel-result` or `pointing-result`, whether the
//! Narrator closed the round or its countdown ran out. What they do is told to the table as the
//! vote tells it: first who died or came back, then what players were told. So a pack can make a
//! result do something itself, such as a death for whoever is pointed at most.
//!
//! An ability's choice for the Narrator (a pick `by: fac`) takes its default, unless the phase's
//! settings say `narrator-choices: ask`, as the night order's do. Then the Narrator is asked, with
//! the default filled in (a seeded random draw for a random pick), and what the result does waits
//! for their answer, `decide`. Nobody else sees the question, and no round starts until it's
//! answered.
//!
//! # Events
//!
//! | Event                | Who sees it        | Data                                  |
//! | -------------------- | ------------------ | ------------------------------------- |
//! | `choice-asked`       | everyone           | `{round, kind, seats}`                |
//! | `poll-asked`         | the seats asked    | `{round, kind, seats}`                |
//! | `chose`              | the seat that chose | `{round, seat, choice}`              |
//! | `choice-closed`      | everyone           | `{round}`, for `live-or-die`          |
//! | `poll-closed`        | the seats asked    | `{round}`                             |
//! | `live-or-die-result` | the Narrator       | `{round, live, die, all-live}`        |
//! | `poll-result`        | the Narrator       | `{round, joined, declined, all-joined}` |
//! | `duel-result`        | everyone           | `{round, hands, winner}`              |
//! | `pointing-result`    | everyone           | `{round, points, most}`               |
//!
//! # Commands
//!
//! The Narrator sends `pick-kind` with a kind, `start` with the seats to ask, `cancel` to drop
//! the kind picked, `more-time` to add [`COUNTDOWN_SECONDS`] to a countdown, `close`, and `decide`
//! with their answer to an ability's choice. A seat sends `choose` with its answer. The Narrator
//! can answer for a seat with `choose` and `{seat, choice}`, as at a real table.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, of_module, story};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use hushfire_engine::language::run::{Asked, Choices as LangChoices, Resolution};

use crate::abilities::Table;
use crate::abilities::answer_correction;
use crate::data::{seats, set_game};
use crate::day::game_fact;
use crate::night::{fits as fits_question, offers_seats, option_value};
use crate::records::{event, narrator_only};

mod reveal;
mod round;

use round::{Deciding, Round, open};

/// The choices module's identifier.
pub const CHOICES: ModuleId = ModuleId(name!("choices"));

/// Each seat chooses to live or to die.
pub const LIVE_OR_DIE: Name = name!("live-or-die");
/// Each seat chooses, yes or no, whether to join.
pub const POLL: Name = name!("poll");
/// Two seats each play a hand.
pub const DUEL: Name = name!("duel");
/// Each seat points at a living seat.
pub const POINT: Name = name!("point");
/// Each seat points at a living seat before a countdown runs out.
pub const COUNTDOWN: Name = name!("countdown");
/// The kinds of round, in the order the Narrator is offered them.
pub const KINDS: [Name; 5] = [LIVE_OR_DIE, POLL, DUEL, POINT, COUNTDOWN];

/// A countdown round's deadline.
pub const COUNTDOWN_DEADLINE: DeadlineId = DeadlineId(name!("choice-countdown"));
/// How long a countdown runs, and how much more time the Narrator gives it, in seconds.
pub const COUNTDOWN_SECONDS: u32 = 20;

/// The hands of a duel. Each beats the next, and the last beats the first.
pub const HANDS: [Name; 3] = [name!("stone"), name!("blade"), name!("net")];

/// A round was announced. Public. Data: `{round, kind, seats}`.
pub const CHOICE_ASKED: Name = name!("choice-asked");
/// A poll was asked. Seen by the seats asked. Data: `{round, kind, seats}`.
pub const POLL_ASKED: Name = name!("poll-asked");
/// A seat chose. Seen by that seat. Data: `{round, seat, choice}`.
pub const CHOSE: Name = name!("chose");
/// A live-or-die round closed. Public. Data: `{round}`.
pub const CHOICE_CLOSED: Name = name!("choice-closed");
/// A poll closed. Seen by the seats asked. Data: `{round}`.
pub const POLL_CLOSED: Name = name!("poll-closed");
/// Who chose to live or die. Truth only. Data: `{round, live, die, all-live}`.
pub const LIVE_OR_DIE_RESULT: Name = name!("live-or-die-result");
/// Who joined. Truth only. Data: `{round, joined, declined, all-joined}`.
pub const POLL_RESULT: Name = name!("poll-result");
/// The hands played and who won, or nothing on a draw. Public. Data: `{round, hands, winner}`.
pub const DUEL_RESULT: Name = name!("duel-result");
/// Who pointed at whom, and who was pointed at most, or nothing on a tie. Public. Data:
/// `{round, points, most}`.
pub const POINTING_RESULT: Name = name!("pointing-result");

/// The results abilities hear as a round closes.
pub const RESULTS: [Name; 4] = [
    LIVE_OR_DIE_RESULT,
    POLL_RESULT,
    DUEL_RESULT,
    POINTING_RESULT,
];

/// A seat's latest answer: `{round, kind, choice}`. A truth fact.
pub const CHOICE: Fact = Fact(name!("choice"));

/// The labels of the Narrator's prompts, which the Narrator answers only when they choose.
pub const NARRATOR_PROMPTS: [Name; 4] = [
    name!("choice-kind"),
    name!("choice-who"),
    name!("choice-close"),
    name!("choice-more-time"),
];

/// The round that's open: `{round, kind, seats}`.
const OPEN: Fact = Fact(name!("choices-open"));
/// How many rounds there have been.
const ROUNDS: Fact = Fact(name!("choices-rounds"));
/// The kind picked for the next round.
const KIND_PICKED: Fact = Fact(name!("choices-kind-picked"));
/// The ability's choice the Narrator is asked for: `{round, question, given, default}`.
const DECIDING: Fact = Fact(name!("choices-deciding"));

/// The label of the Narrator's question about an ability's choice.
pub const DECIDE_PROMPT: Name = name!("choice-decide");
const DECIDE: Name = name!("decide");
const NARRATOR_CHOICES: Name = name!("narrator-choices");
const QUESTION: Name = name!("question");
const GIVEN: Name = name!("given");
const DEFAULT: Name = name!("default");

const ROUND: Name = name!("round");
const KIND: Name = name!("kind");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const ANSWER: Name = name!("choice");

/// Runs secret simultaneous choices. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Choices {
    rules: Option<Arc<Rules>>,
}

/// Whether the phase's settings ask the Narrator for abilities' choices, or what's wrong with them.
pub(crate) fn asks_narrator(settings: &Value) -> Result<bool, String> {
    let map = match settings {
        Value::Unit => return Ok(false),
        Value::Map(map) => map,
        _ => return Err("the choices module's settings are a map".to_owned()),
    };
    if let Some(other) = map.keys().find(|key| **key != NARRATOR_CHOICES) {
        return Err(format!("the choices module has no setting {other}"));
    }
    match map.get(&NARRATOR_CHOICES).map(Value::as_name) {
        None => Ok(false),
        Some(Some(choices)) if choices.as_str() == "defaults" => Ok(false),
        Some(Some(choices)) if choices.as_str() == "ask" => Ok(true),
        Some(_) => Err("narrator-choices is defaults or ask".to_owned()),
    }
}

/// Whether a countdown's deadline is set. Entering a phase ends it, and the round stays open for
/// the Narrator to close.
fn countdown_running(state: &GameState) -> bool {
    state.deadlines.contains_key(&COUNTDOWN_DEADLINE)
}

/// Whether an answer fits a round of this kind.
fn fits(state: &GameState, kind: &Name, answer: &Value) -> bool {
    match kind.as_str() {
        "live-or-die" => matches!(answer.as_name().map(Name::as_str), Some("live" | "die")),
        "poll" => matches!(answer.as_name().map(Name::as_str), Some("yes" | "no")),
        "duel" => answer.as_name().is_some_and(|hand| HANDS.contains(hand)),
        "point" | "countdown" => answer.as_seat().is_some_and(|seat| state.has_seat(seat)),
        _ => false,
    }
}

impl Choices {
    /// The module, with a pack's abilities to hear each round's result.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    fn start(state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        if open(state).is_some() {
            return Err(Refusal(name!("choice-open")));
        }
        if Deciding::read(state).is_some() {
            return Err(Refusal(name!("choice-deciding")));
        }
        let kind = game_fact(state, &KIND_PICKED)
            .as_name()
            .ok_or(Refusal(name!("no-kind")))?
            .clone();
        let picked: Vec<SeatId> = match &command.args {
            Value::Seat(seat) => vec![*seat],
            Value::List(items) => items.iter().filter_map(Value::as_seat).collect(),
            _ => Vec::new(),
        };
        let unique: BTreeSet<SeatId> = picked.iter().copied().collect();
        let fine = !picked.is_empty()
            && unique.len() == picked.len()
            && picked.iter().all(|seat| state.has_seat(*seat))
            && (kind != DUEL || picked.len() == 2);
        if !fine {
            return Err(Refusal(name!("bad-target")));
        }
        let number = game_fact(state, &ROUNDS).as_int().unwrap_or(0) + 1;
        let round = Round {
            number,
            kind,
            seats: picked,
        };
        let asked = if round.kind == POLL {
            POLL_ASKED
        } else {
            CHOICE_ASKED
        };
        let timed = (round.kind == COUNTDOWN).then_some(Event::Deadline {
            module: CHOICES,
            deadline: COUNTDOWN_DEADLINE,
            change: DeadlineChange::Set {
                seconds: state.time_to_answer(COUNTDOWN_SECONDS),
            },
        });
        let events = vec![
            event(
                CHOICES,
                asked,
                vec![
                    (ROUND, Value::Int(number)),
                    (KIND, Value::Name(round.kind.clone())),
                    (SEATS, seats(&round.seats)),
                ],
                round.audience(),
            ),
            set_game(OPEN, round.value()),
            set_game(ROUNDS, Value::Int(number)),
            set_game(KIND_PICKED, Value::Unit),
        ];
        Ok(events.into_iter().chain(timed).collect())
    }

    fn choose(state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let (seat, answer) = match command.actor {
            Actor::Seat(seat) => (seat, &command.args),
            Actor::Facilitator => (
                command
                    .args
                    .get(&SEAT)
                    .and_then(Value::as_seat)
                    .ok_or(Refusal(name!("bad-target")))?,
                command.args.get(&ANSWER).unwrap_or(&Value::Unit),
            ),
            _ => return Err(Refusal(name!("not-allowed"))),
        };
        let round = open(state).ok_or(Refusal(name!("no-choice")))?;
        if !round.seats.contains(&seat) {
            return Err(Refusal(name!("not-asked")));
        }
        if !fits(state, &round.kind, answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        let record = Value::Map(BTreeMap::from([
            (ROUND, Value::Int(round.number)),
            (KIND, Value::Name(round.kind.clone())),
            (ANSWER, answer.clone()),
        ]));
        Ok(vec![
            event(
                CHOICES,
                CHOSE,
                vec![
                    (ROUND, Value::Int(round.number)),
                    (SEAT, Value::Seat(seat)),
                    (ANSWER, answer.clone()),
                ],
                Visibility::seat(seat),
            ),
            Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: CHOICE,
                value: record,
            },
        ])
    }

    /// Closes the open round, then lets abilities hear its result.
    fn close(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Result<Vec<Event>, Refusal> {
        let events = Self::reveal(ctx.state, rng)?;
        Ok(self.heard(ctx, events, rng))
    }

    /// What abilities do on hearing a round's result, told to the table after `events`.
    fn heard(
        &self,
        ctx: &ModuleContext<'_>,
        mut events: Vec<Event>,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let Some(rules) = self.rules.as_deref() else {
            return events;
        };
        let results: Vec<Event> = events
            .iter()
            .filter(|e| matches!(e, Event::Module { name, .. } if RESULTS.contains(name)))
            .cloned()
            .collect();
        if results.is_empty() {
            return events;
        }
        let mut state = ctx.state.clone();
        for event in &events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, ctx.at);
        }
        let history: Vec<Event> = ctx.history.iter().chain(&events).cloned().collect();
        let table = Table {
            rules,
            state: &state,
            history: &history,
            at: ctx.at,
        };
        if !asks_narrator(ctx.settings).unwrap_or(false) {
            let done = table.hear(results, rng);
            events.extend(table.tell(done, None, rng));
            return events;
        }
        let round = results
            .iter()
            .find_map(|e| match e {
                Event::Module { data, .. } => data.get(&ROUND)?.as_int(),
                _ => None,
            })
            .unwrap_or(0);
        let given = LangChoices::default();
        events.extend(Self::answered(&table, round, results, given, rng).unwrap_or_default());
        events
    }

    /// What abilities do on hearing a round's result with the Narrator's answers so far: what
    /// they did, told to the table, or the next choice the Narrator is asked for. `None` if the
    /// answers don't fit.
    fn answered(
        table: &Table<'_>,
        round: i64,
        results: Vec<Event>,
        given: LangChoices,
        rng: &mut DetRng,
    ) -> Option<Vec<Event>> {
        match table.hear_asking(results, &given, rng)? {
            Resolution::Done(done) => {
                let mut events = table.tell(done.events, None, rng);
                events.push(set_game(DECIDING, Value::Unit));
                Some(events)
            }
            Resolution::Asks(prompt) if prompt.asked == Asked::Facilitator => {
                Some(vec![Deciding::asked(round, &prompt, given).event()])
            }
            Resolution::Asks(_) => None,
        }
    }

    /// The Narrator's answer to an ability's choice: the abilities hear the round's result again,
    /// with it.
    fn decide(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let nothing = || Refusal(name!("nothing-to-decide"));
        let deciding = Deciding::read(ctx.state).ok_or_else(nothing)?;
        let rules = self.rules.as_deref().ok_or_else(nothing)?;
        let q = &deciding.question;
        let answer = if offers_seats(&q.options) {
            command.args.clone()
        } else {
            option_value(&q.options, &command.args).unwrap_or_else(|| command.args.clone())
        };
        if !fits_question(&q.options, q.n, q.optional, &answer) {
            return Err(Refusal(name!("bad-answer")));
        }
        let mut given = deciding.given.clone();
        given.0.insert(q.key.clone(), answer);
        let of_round =
            |data: &Value| data.get(&ROUND).and_then(Value::as_int) == Some(deciding.round);
        let results: Vec<Event> = ctx
            .history
            .iter()
            .filter(|e| {
                matches!(e, Event::Module { module, name, data, .. }
                    if *module == CHOICES && RESULTS.contains(name) && of_round(data))
            })
            .cloned()
            .collect();
        let table = Table {
            rules,
            state: ctx.state,
            history: ctx.history,
            at: ctx.at,
        };
        Self::answered(&table, deciding.round, results, given, rng)
            .ok_or(Refusal(name!("bad-answer")))
    }

    /// Gives a running countdown more time.
    fn more_time(state: &GameState) -> Result<Vec<Event>, Refusal> {
        if !countdown_running(state) {
            return Err(Refusal(name!("no-countdown")));
        }
        Ok(vec![Event::Deadline {
            module: CHOICES,
            deadline: COUNTDOWN_DEADLINE,
            change: DeadlineChange::Extended {
                seconds: COUNTDOWN_SECONDS,
            },
        }])
    }
}

impl Module for Choices {
    fn id(&self) -> ModuleId {
        CHOICES
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(CHOICE_ASKED, VisibilityClass::Public),
            EventDecl::new(POLL_ASKED, VisibilityClass::Seats),
            EventDecl::new(CHOSE, VisibilityClass::Seats),
            EventDecl::new(CHOICE_CLOSED, VisibilityClass::Public),
            EventDecl::new(POLL_CLOSED, VisibilityClass::Seats),
            EventDecl::new(LIVE_OR_DIE_RESULT, VisibilityClass::TruthOnly),
            EventDecl::new(POLL_RESULT, VisibilityClass::TruthOnly),
            EventDecl::new(DUEL_RESULT, VisibilityClass::Public),
            EventDecl::new(POINTING_RESULT, VisibilityClass::Public),
        ]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        asks_narrator(settings).map(|_| ())
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let state = ctx.state;
        if command.action == ANSWER_ACTION {
            return Self::choose(state, command);
        }
        narrator_only(command)?;
        match command.action.as_str() {
            "pick-kind" => {
                let kind = command
                    .args
                    .as_name()
                    .filter(|kind| KINDS.contains(kind))
                    .ok_or(Refusal(name!("bad-answer")))?;
                Ok(vec![set_game(KIND_PICKED, Value::Name(kind.clone()))])
            }
            "cancel" => Ok(vec![set_game(KIND_PICKED, Value::Unit)]),
            "start" => Self::start(state, command),
            "close" => self.close(ctx, rng),
            "more-time" => Self::more_time(state),
            "decide" => self.decide(ctx, command, rng),
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        answer_correction(self.rules.as_deref(), ctx, from, events, rng)
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let counting = open(ctx.state).is_some_and(|round| round.kind == COUNTDOWN);
        if *deadline != COUNTDOWN_DEADLINE || !counting {
            return Vec::new();
        }
        // Time's up: the round closes as if the Narrator had closed it.
        self.close(ctx, rng).unwrap_or_default()
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        let events: Vec<(&Name, &Value)> = of_module(&view.events, &CHOICES).collect();
        let Some(asked) = events
            .iter()
            .rev()
            .find(|(name, _)| **name == CHOICE_ASKED || **name == POLL_ASKED)
            .and_then(|(_, data)| Round::read(data))
        else {
            return Vec::new();
        };
        let of_round =
            |data: &Value| data.get(&ROUND).and_then(Value::as_int) == Some(asked.number);
        let closed = events.iter().any(|(name, data)| {
            [CHOICE_CLOSED, POLL_CLOSED, DUEL_RESULT, POINTING_RESULT].contains(name)
                && of_round(data)
        });
        if closed || !asked.seats.contains(&view.seat) {
            return Vec::new();
        }
        let current = events
            .iter()
            .rev()
            .find(|(name, data)| **name == CHOSE && of_round(data))
            .and_then(|(_, data)| data.get(&ANSWER))
            .and_then(|answer| match (asked.kind.as_str(), answer) {
                ("poll", Value::Name(yes)) => Some(Answer::YesNo(yes.as_str() == "yes")),
                (_, Value::Name(option)) => Some(Answer::Options(vec![option.clone()])),
                (_, Value::Seat(seat)) => Some(Answer::Seats(vec![*seat])),
                _ => None,
            });
        let options = |names: &[Name]| PromptKind::ChooseOptions {
            choices: names
                .iter()
                .map(|id| Choice {
                    id: id.clone(),
                    wording: Text::new(format!("choice-{id}")),
                })
                .collect(),
            least: 1,
            most: 1,
        };
        let kind = match asked.kind.as_str() {
            "live-or-die" => options(&[name!("live"), name!("die")]),
            "poll" => PromptKind::YesNo,
            "duel" => options(&HANDS),
            _ => PromptKind::ChooseSeats {
                choices: view.alive(),
                least: 1,
                most: 1,
            },
        };
        let mut prompt = Prompt::asked(
            format!("choice-{}", asked.number),
            asked.kind.clone(),
            kind,
            Text::new(format!("choice-{}", asked.kind)),
        );
        prompt.can_change = true;
        prompt.current = current;
        if asked.kind == COUNTDOWN {
            prompt.deadline = Some(COUNTDOWN_DEADLINE);
        }
        vec![Offer {
            prompt,
            reply: Reply::new(ANSWER_ACTION, Args::Answer).for_seat(SEAT, Some(ANSWER)),
        }]
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        if let Some(deciding) = Deciding::read(state) {
            return NarratorParts {
                offers: vec![deciding.offer()],
                ..NarratorParts::default()
            };
        }
        if let Some(round) = open(state) {
            let waiting: Vec<SeatId> = round
                .seats
                .iter()
                .copied()
                .filter(|seat| round.answer(state, *seat).is_none())
                .collect();
            let warnings = if waiting.is_empty() {
                Vec::new()
            } else {
                vec![Text::new("choice-waiting").with(SEATS, &seats(&waiting))]
            };
            let close = Prompt::offered(
                format!("choice-close-{}", round.number),
                name!("choice-close"),
                PromptKind::Acknowledge,
                Text::new("choice-close"),
            );
            let mut offers = vec![Offer {
                prompt: close,
                reply: Reply::new(name!("close"), Args::Fixed(Value::Unit)),
            }];
            if let Some(set) = state.deadlines.get(&COUNTDOWN_DEADLINE) {
                // Each extension makes a new button, so a double tap counts once.
                let more = Prompt::offered(
                    format!("choice-more-time-{}-{}", round.number, set.seconds),
                    name!("choice-more-time"),
                    PromptKind::Acknowledge,
                    Text::new("choice-more-time")
                        .with(name!("seconds"), &Value::Int(i64::from(COUNTDOWN_SECONDS))),
                );
                offers.push(Offer {
                    prompt: more,
                    reply: Reply::new(name!("more-time"), Args::Fixed(Value::Unit)),
                });
            }
            return NarratorParts {
                warnings,
                offers,
                ..NarratorParts::default()
            };
        }
        let picked = game_fact(state, &KIND_PICKED).as_name().cloned();
        let mut kind = Prompt::offered(
            "choice-kind",
            name!("choice-kind"),
            PromptKind::ChooseOptions {
                choices: KINDS
                    .iter()
                    .map(|id| Choice {
                        id: id.clone(),
                        wording: Text::new(format!("choice-kind-{id}")),
                    })
                    .collect(),
                least: 1,
                most: 1,
            },
            Text::new("choice-kind"),
        );
        kind.can_change = true;
        kind.current = picked.clone().map(|kind| Answer::Options(vec![kind]));
        let mut offers = vec![Offer {
            prompt: kind,
            reply: Reply::new(name!("pick-kind"), Args::Answer),
        }];
        if let Some(picked) = picked {
            let (least, most) = if picked == DUEL {
                (2, 2)
            } else {
                (1, u32::try_from(state.seats.len()).unwrap_or(u32::MAX))
            };
            let mut who = Prompt::offered(
                "choice-who",
                name!("choice-who"),
                PromptKind::ChooseSeats {
                    choices: state.seats.clone(),
                    least,
                    most,
                },
                Text::new(format!("choice-who-{picked}")),
            );
            who.pass = Some(Text::new("record-cancel"));
            offers.push(Offer {
                prompt: who,
                reply: Reply::new(name!("start"), Args::Answer)
                    .passing(name!("cancel"), Value::Unit),
            });
        }
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        let mut text = story(name, data);
        let kind = data.get(&KIND).and_then(Value::as_name);
        if *name == CHOICE_ASKED {
            text.key = format!("choice-asked-{}", kind.map_or("", Name::as_str));
        }
        let nobody = |key: Name| data.get(&key) == Some(&Value::Unit);
        if *name == DUEL_RESULT && nobody(name!("winner")) {
            "duel-drawn".clone_into(&mut text.key);
        }
        if *name == POINTING_RESULT && nobody(name!("most")) {
            "pointing-tied".clone_into(&mut text.key);
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![OPEN, ROUNDS, KIND_PICKED, DECIDING]
    }
}

/// The command a seat answers with.
const ANSWER_ACTION: Name = name!("choose");
