//! Building a viewer's view and story from a game's modules, and turning answers into inputs.

use std::borrow::Cow;
use std::collections::BTreeMap;

use thiserror::Error;

use super::ALIVE;
use super::describe::{self, TableParts};
use super::message::PromptAnswer;
use super::prompt::{Answer, Offer, Prompt, PromptKind, Reply};
use super::reveal::reveal;
use super::text::{Detail, Text};
use super::view::{
    FactValue, Host, Line, Narrator, NarratorSeat, Seat, Status, Table, Told, ToldTruth, View, You,
};
use crate::deadline::DeadlineChange;
use crate::deciding::Decider;
use crate::engine::{Game, Rejection};
use crate::event::{Event, PhaseEntry, PlayerEvent};
use crate::id::{BatchIndex, Fact, FreeTextRef, ModuleId, Name, SeatId};
use crate::input::{Actor, Command, Input};
use crate::language::events::{ABILITIES, CHAIN_STOPPED, SCRIPT_FAILED};
use crate::language::store::markers;
use crate::layers::{Chooser, Subject};
use crate::log::{Batch, GameLog};
use crate::module::Module;
use crate::name;
use crate::plan::Trigger;
use crate::projection::{Projection, PublicView, SeatView, project};
use crate::state::{GameState, PhaseStatus};
use crate::steps;
use crate::timing::{TimeUp, Timing, Timings};
use crate::value::Value;
use crate::visibility::{Viewer, Visibility};

/// Why an answer to a prompt didn't count.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AnswerError {
    /// The sender has no open prompt with that identifier.
    #[error("that prompt isn't open")]
    Closed,
    /// The prompt doesn't offer that answer.
    #[error("that isn't one of the answers")]
    BadAnswer,
    /// The sender can't answer for another seat.
    #[error("not allowed")]
    NotAllowed,
    /// The answer is written words, and this authority has nowhere to keep them outside the log
    /// ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)).
    #[error("written words can't be kept here")]
    TextNotKept,
    /// The engine refused what the answer does.
    #[error(transparent)]
    Rejected(#[from] Rejection),
}

impl AnswerError {
    /// The reason as a name a screen words, with the message `refused-<reason>`.
    #[must_use]
    pub fn reason(&self) -> Name {
        match self {
            Self::Closed => name!("prompt-closed"),
            Self::BadAnswer => name!("bad-answer"),
            Self::NotAllowed => name!("not-allowed"),
            Self::TextNotKept => name!("text-not-kept"),
            Self::Rejected(rejection) => rejection.reason(),
        }
    }
}

/// What an open prompt's answer does.
#[derive(Debug, Clone)]
enum Action {
    /// Starts the game.
    Start,
    /// Takes the phase's advance exit.
    Advance,
    /// Shows everyone how the game went.
    Reveal,
    /// Sends a module a command.
    Module(ModuleId, Box<Reply>),
}

/// An open prompt and what its answer does.
#[derive(Debug, Clone)]
struct Open {
    prompt: Prompt,
    action: Action,
}

impl Open {
    fn module(id: &ModuleId, offer: Offer) -> Self {
        Self {
            prompt: offer.prompt,
            action: Action::Module(id.clone(), Box::new(offer.reply)),
        }
    }
}

impl Game {
    /// Builds what `viewer`'s screen draws.
    ///
    /// A seat that isn't in the game gets the public view.
    #[must_use]
    pub fn view(&self, log: &GameLog, state: &GameState, viewer: Viewer) -> View {
        let public = public_view(log, state);
        let mut view = View {
            table: self.table(&public),
            you: None,
            narrator: None,
            host: self.hosted().then(|| Host {
                prompts: prompts(self.host_prompts(&public)),
            }),
            reveal: reveal(
                log,
                state,
                &|id, name, data| {
                    let module = self.modules().get(id);
                    module.map_or_default(|module| module.deeds(name, data))
                },
                &|id, name, data| self.modules().get(id)?.aside(name, data),
            ),
        };
        match project(log, state, viewer) {
            Projection::Seat(seat) => view.you = Some(self.you(&seat)),
            Projection::Truth(_) => view.narrator = Some(self.narrator(log, state)),
            Projection::Public(_) => {}
        }
        view
    }

    /// Builds the whole story log as `viewer` sees it, oldest first.
    #[must_use]
    pub fn story(&self, log: &GameLog, state: &GameState, viewer: Viewer) -> Vec<Line> {
        let public = |events: &[PlayerEvent], seat: Option<SeatId>| {
            events
                .iter()
                .filter_map(|e| self.line(e, seat))
                .map(|text| Line {
                    text,
                    to: Vec::new(),
                    step: None,
                })
                .collect()
        };
        match project(log, state, viewer) {
            Projection::Public(view) => public(&view.events, None),
            Projection::Seat(view) => public(&view.events, Some(view.seat)),
            Projection::Truth(view) => {
                let steps = steps::beginnings(log);
                view.batches
                    .iter()
                    .flat_map(|b| self.narrator_lines(b, steps.get(&b.index).copied()))
                    .collect()
            }
        }
    }

    /// The modules running in the current phase, with their settings there.
    fn running<'g>(
        &'g self,
        phase: &PhaseStatus,
        changed: &Timings,
    ) -> Vec<(&'g ModuleId, &'g dyn Module, Cow<'g, Value>)> {
        let Some(phase) = phase.current().and_then(|id| self.plan().phase(id)) else {
            return Vec::new();
        };
        let uses = phase.modules.iter();
        uses.filter_map(|used| {
            let module = self.modules().get(&used.module)?;
            let settings = self.settings(changed, &phase.id, used);
            Some((&used.module, module.as_ref(), settings))
        })
        .collect()
    }

    /// A module's settings in the first phase that uses it.
    fn first_settings(&self, id: &ModuleId) -> Option<&Value> {
        let uses = self.plan().phases.iter().flat_map(|p| &p.modules);
        uses.filter(|used| used.module == *id)
            .map(|used| &used.settings)
            .next()
    }

    /// The public table. Given only the public projection, so it's the same for every viewer.
    fn table(&self, view: &PublicView) -> Table {
        let mut all = TableParts::default();
        let running = self.running(&view.phase, &view.timings());
        for (id, module) in self.modules() {
            let running = running
                .iter()
                .find_map(|(running, _, settings)| (*running == id).then_some(settings.as_ref()));
            let Some(settings) = running.or_else(|| self.first_settings(id)) else {
                continue;
            };
            let parts = module.table(view, settings);
            all.day = parts.day.or(all.day);
            all.night = parts.night.or(all.night);
            all.roles.extend(parts.roles);
            all.vote = parts.vote.or(all.vote);
            all.leading = parts.leading.or(all.leading);
            all.ready = parts.ready.or(all.ready);
            all.tracks.extend(parts.tracks);
            all.winner = parts.winner.or(all.winner);
            all.badges.extend(parts.badges);
        }
        let alive = view.alive();
        let seats = view
            .seats
            .iter()
            .map(|seat| Seat {
                seat: *seat,
                alive: alive.contains(seat),
                badges: all
                    .badges
                    .iter()
                    .filter(|(s, _)| s == seat)
                    .map(|(_, badge)| badge.clone())
                    .collect(),
                revealed: revealed(&view.events, *seat),
            })
            .collect();
        Table {
            status: match view.phase {
                PhaseStatus::NotStarted => Status::NotStarted,
                PhaseStatus::In { .. } => Status::Playing,
                PhaseStatus::Ended => Status::Ended,
            },
            phase: view.phase.current().cloned(),
            day: all.day,
            night: all.night,
            seats,
            roles: all.roles,
            deadlines: view.deadlines(),
            paused: view.paused(),
            vote: all.vote,
            leading: all.leading,
            ready: all.ready,
            tracks: all.tracks,
            winner: all.winner,
        }
    }

    /// A player's private section. Given only that player's projection.
    fn you(&self, view: &SeatView) -> You {
        let told = view
            .events
            .iter()
            .filter_map(|e| match e {
                PlayerEvent::Learned { about, fact, value } => Some(Told {
                    about: *about,
                    fact: fact.clone(),
                    value: value.into(),
                }),
                _ => None,
            })
            .collect();
        You {
            seat: view.seat,
            told,
            prompts: prompts(self.seat_prompts(view)),
            by_hand: Vec::new(),
        }
    }

    /// A seat's prompts. Only the Narrator is asked to write (ADR 0025), so a write prompt a
    /// module offers a seat is dropped: words a player types would reach someone before reports
    /// can cover them.
    fn seat_prompts(&self, view: &SeatView) -> Vec<Open> {
        self.running(&view.phase, &view.timings())
            .into_iter()
            .flat_map(|(id, module, settings)| {
                module
                    .prompts(view, &settings)
                    .into_iter()
                    .filter(|offer| !matches!(offer.prompt.kind, PromptKind::Write { .. }))
                    .map(|offer| Open::module(id, offer))
            })
            .collect()
    }

    /// What a host can do. Given only the public projection, so it's the same for every viewer.
    fn host_prompts(&self, view: &PublicView) -> Vec<Open> {
        self.running(&view.phase, &view.timings())
            .into_iter()
            .flat_map(|(id, module, settings)| {
                let offers = module.host(view, &settings).into_iter();
                offers.map(|offer| Open::module(id, offer))
            })
            .collect()
    }

    /// The Narrator's section. The one part built from the truth.
    fn narrator(&self, log: &GameLog, state: &GameState) -> Narrator {
        let public = public_view(log, state);
        let working: Vec<Fact> = self
            .modules()
            .values()
            .flat_map(|m| m.working_facts())
            .collect();
        let seats = state
            .seats
            .iter()
            .filter_map(|seat| {
                let Projection::Seat(own) = project(log, state, Viewer::Seat(*seat)) else {
                    return None;
                };
                let layer = |facts: Option<&BTreeMap<Fact, Value>>| {
                    facts
                        .into_iter()
                        .flatten()
                        .filter(|(fact, _)| !working.contains(fact))
                        .map(|(fact, value)| FactValue {
                            fact: fact.clone(),
                            value: value.into(),
                        })
                        .collect()
                };
                let mut facts: Vec<FactValue> = layer(state.truth.seats.get(seat));
                facts.extend(layer(Some(&markers(state, Subject::Seat(*seat)))));
                Some(NarratorSeat {
                    seat: *seat,
                    facts,
                    appears: layer(state.appearance.seats.get(seat)),
                    told: everything_told(log, *seat),
                    extra_time: state.extra_time.get(seat).copied().unwrap_or(0),
                    you: self.you(&own),
                })
            })
            .collect();
        let mut section = Narrator {
            seats,
            night: None,
            waiting: Vec::new(),
            warnings: Vec::new(),
            prompts: prompts(self.narrator_prompts(state, &public)),
            timers: self.timings(&state.timings),
            decisions: self.decisions(&state.deciders),
            back: self.went_back(log),
        };
        for (_, module, settings) in self.running(&state.phase, &state.timings) {
            let parts = module.narrator(state, &public, &settings);
            section.night = parts.night.or(section.night);
            section.waiting.extend(parts.waiting);
            section.warnings.extend(parts.warnings);
        }
        section
    }

    fn narrator_prompts(&self, state: &GameState, public: &PublicView) -> Vec<Open> {
        let mut open: Vec<Open> = self
            .running(&state.phase, &state.timings)
            .into_iter()
            .flat_map(|(id, module, settings)| {
                module
                    .narrator(state, public, &settings)
                    .offers
                    .into_iter()
                    .map(|offer| Open::module(id, offer))
            })
            .collect();
        match &state.phase {
            PhaseStatus::NotStarted => open.push(Open {
                prompt: Prompt::offered(
                    "start",
                    name!("start"),
                    PromptKind::Acknowledge,
                    Text::new("start-game"),
                ),
                action: Action::Start,
            }),
            PhaseStatus::In { phase, .. } => {
                let advances = self
                    .plan()
                    .phase(phase)
                    .is_some_and(|p| p.exits.iter().any(|e| e.when == Trigger::Advance));
                if advances {
                    open.push(Open {
                        prompt: Prompt::offered(
                            format!("advance-{}", public.phases_entered()),
                            name!("advance"),
                            PromptKind::Acknowledge,
                            Text::new(format!("advance-{phase}"))
                                .or("advance-phase")
                                .with(name!("phase"), &Value::Name(phase.0.clone())),
                        ),
                        action: Action::Advance,
                    });
                }
            }
            PhaseStatus::Ended if state.revealed => {}
            PhaseStatus::Ended => open.push(Open {
                prompt: Prompt::offered(
                    "reveal-game",
                    name!("reveal-game"),
                    PromptKind::Acknowledge,
                    Text::new("reveal-game"),
                ),
                action: Action::Reveal,
            }),
        }
        open
    }

    /// Turns an answer into the input it stands for, or says why it doesn't count.
    ///
    /// A seat can answer its own prompts. The truth viewer is taken to be the Narrator, who can
    /// answer their own prompts and, with `for_seat`, any seat's. The caller makes sure that
    /// other truth viewers, such as spectators, can't send answers.
    ///
    /// # Errors
    ///
    /// Returns an [`AnswerError`] if the prompt isn't open for them or doesn't offer the answer,
    /// or the answer is written words, which this keeps nowhere.
    pub fn respond(
        &self,
        log: &GameLog,
        state: &GameState,
        by: Viewer,
        given: &PromptAnswer,
    ) -> Result<Input, AnswerError> {
        self.respond_keeping(log, state, by, given, None)
    }

    /// Like [`respond`](Self::respond), for an authority that keeps written words outside the log
    /// ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)). If the answer is words,
    /// `kept` says where the authority keeps them, and the command names them only by that.
    ///
    /// # Errors
    ///
    /// Returns an [`AnswerError`] if the prompt isn't open for them or doesn't offer the answer,
    /// or the answer is words and `kept` is `None`.
    pub fn respond_keeping(
        &self,
        log: &GameLog,
        state: &GameState,
        by: Viewer,
        given: &PromptAnswer,
        kept: Option<FreeTextRef>,
    ) -> Result<Input, AnswerError> {
        let (open, actor) = match (by, given.for_seat) {
            (Viewer::Seat(seat), for_seat) => {
                if for_seat.is_some_and(|s| s != seat) {
                    return Err(AnswerError::NotAllowed);
                }
                (self.prompts_of(log, state, seat), Actor::Seat(seat))
            }
            (Viewer::Truth, Some(seat)) => (self.prompts_of(log, state, seat), Actor::Facilitator),
            (Viewer::Truth, None) => {
                let public = public_view(log, state);
                (self.narrator_prompts(state, &public), Actor::Facilitator)
            }
            (Viewer::Public, _) => return Err(AnswerError::NotAllowed),
        };
        Self::input_of(open, actor, given, kept)
    }

    /// Turns the host's answer to one of their own prompts into the input it stands for, or says why it doesn't count.
    /// The caller makes sure that it came from the host.
    ///
    /// # Errors
    ///
    /// Returns an [`AnswerError`] if the prompt isn't open or doesn't offer the answer, or it's for a seat.
    pub fn respond_as_host(
        &self,
        log: &GameLog,
        state: &GameState,
        given: &PromptAnswer,
    ) -> Result<Input, AnswerError> {
        if !self.hosted() || given.for_seat.is_some() {
            return Err(AnswerError::NotAllowed);
        }
        let open = self.host_prompts(&public_view(log, state));
        Self::input_of(open, Actor::Host, given, None)
    }

    /// The input that `actor`'s answer to one of the `open` prompts stands for.
    fn input_of(
        open: Vec<Open>,
        actor: Actor,
        given: &PromptAnswer,
        kept: Option<FreeTextRef>,
    ) -> Result<Input, AnswerError> {
        let open = open
            .into_iter()
            .find(|o| o.prompt.id == given.prompt)
            .ok_or(AnswerError::Closed)?;
        if !open.prompt.accepts(&given.answer) {
            return Err(AnswerError::BadAnswer);
        }
        let answer = match (&given.answer, kept) {
            (Answer::Text(_), Some(kept)) => Answer::Written(kept.0.to_string()),
            (Answer::Text(_), None) => return Err(AnswerError::TextNotKept),
            (answer, _) => answer.clone(),
        };
        match open.action {
            Action::Start => Ok(Input::Start),
            Action::Advance => Ok(Input::Advance { by: actor }),
            Action::Reveal => Ok(Input::Reveal { by: actor }),
            Action::Module(module, reply) => {
                let on_behalf = given.for_seat.filter(|_| actor == Actor::Facilitator);
                let (action, args) = reply
                    .command(&answer, on_behalf)
                    .ok_or(AnswerError::BadAnswer)?;
                Ok(Input::Command(Command {
                    actor,
                    module,
                    action,
                    args,
                }))
            }
        }
    }

    fn prompts_of(&self, log: &GameLog, state: &GameState, seat: SeatId) -> Vec<Open> {
        match project(log, state, Viewer::Seat(seat)) {
            Projection::Seat(view) => self.seat_prompts(&view),
            Projection::Public(_) | Projection::Truth(_) => Vec::new(),
        }
    }

    /// The wording of one event as a viewer sees it, or `None` for an event not worth a line.
    /// `seat` is the viewer's seat, if they have one.
    pub(super) fn line(&self, event: &PlayerEvent, seat: Option<SeatId>) -> Option<Text> {
        Some(match event {
            PlayerEvent::PhaseEntered { phase, entry } => {
                let began = match entry {
                    PhaseEntry::Next | PhaseEntry::Interrupt => "phase-began",
                    PhaseEntry::Resume => "phase-resumed",
                };
                Text::new(format!("{began}-{phase}"))
                    .or(began)
                    .with(name!("phase"), &Value::Name(phase.0.clone()))
            }
            PlayerEvent::GameEnded => Text::new("game-ended"),
            PlayerEvent::Revealed => Text::new("game-revealed"),
            PlayerEvent::Learned { about, fact, value } => {
                let own = seat.is_some_and(|s| *about == Subject::Seat(s));
                let told = if own { "told-own" } else { "told" };
                fact_text(told, *about, fact, value)
            }
            PlayerEvent::Announced { about, fact, value } => {
                fact_text("announced", *about, fact, value)
            }
            PlayerEvent::Deadline { change, .. } => match change {
                // The table shows a deadline being set, and ending is told by what it ends.
                DeadlineChange::Set { .. } | DeadlineChange::Ended => return None,
                DeadlineChange::RanOut => Text::new("deadline-ran-out"),
                DeadlineChange::Paused => Text::new("deadline-paused"),
                DeadlineChange::Resumed => Text::new("deadline-resumed"),
                DeadlineChange::Extended { seconds } => Text::new("deadline-extended")
                    .with(name!("seconds"), &Value::Int(i64::from(*seconds))),
            },
            PlayerEvent::Paused { why } => {
                Text::new(format!("game-paused-{why}")).or("game-paused-asked")
            }
            PlayerEvent::Resumed => Text::new("game-resumed"),
            PlayerEvent::TimingSet { phase, timing } => {
                let how = match timing {
                    Timing { seconds: None, .. } => "timing-off",
                    Timing {
                        then: TimeUp::Wait, ..
                    } => "timing-waits",
                    Timing {
                        then: TimeUp::GoOn, ..
                    } => "timing-set",
                };
                let seconds = Value::Int(i64::from(timing.seconds.unwrap_or(0)));
                Text::new(how)
                    .with(name!("phase"), &Value::Name(phase.0.clone()))
                    .with(name!("seconds"), &seconds)
            }
            PlayerEvent::ExtraTimeSet { percent } => {
                let id = if *percent == 0 {
                    "extra-time-off"
                } else {
                    "extra-time"
                };
                Text::new(id).with(name!("percent"), &Value::Int(i64::from(*percent)))
            }
            PlayerEvent::SeatJoined { seat, after } => seat_text("seat-joined", *seat, *after),
            PlayerEvent::SeatLeft { seat } => {
                Text::new("seat-left").with(name!("seat"), &Value::Seat(*seat))
            }
            PlayerEvent::SeatMoved { seat, after } => seat_text("seat-moved", *seat, *after),
            PlayerEvent::Module { module, name, data } => {
                return match self.modules().get(module) {
                    Some(module) => module.story(name, data),
                    // A pack's own event, worded by the pack.
                    None if *module == ABILITIES => Some(describe::story(name, data)),
                    None => None,
                };
            }
        })
    }

    /// One batch's lines for the Narrator: everything anyone was told, marked with who saw it,
    /// and what only the Narrator can see.
    fn narrator_lines(&self, batch: &Batch, step: Option<BatchIndex>) -> Vec<Line> {
        let edited = matches!(batch.input, Input::Edit { .. });
        let why = match &batch.input {
            Input::Edit {
                reason: Some(id), ..
            } => Some(Text::new("edited-because").with(name!("why"), &Value::Text(*id))),
            _ => None,
        };
        let line = |text: Option<Text>, to: Vec<SeatId>| text.map(|text| Line { text, to, step });
        batch
            .outcomes
            .iter()
            .filter_map(|event| match event {
                Event::TruthSet {
                    subject,
                    fact,
                    value,
                } if edited => line(Some(fact_text("edited", *subject, fact, value)), vec![]),
                Event::AppearanceSet {
                    seat,
                    fact,
                    appears_as,
                } if edited => {
                    let value = appears_as.as_ref().unwrap_or(&Value::Unit);
                    let text = fact_text("edited-appearance", Subject::Seat(*seat), fact, value);
                    line(Some(text), vec![])
                }
                Event::TruthSet { .. } | Event::AppearanceSet { .. } => None,
                Event::DeciderSet { ability, by } => {
                    let id = match by {
                        Decider::Narrator => "decider-narrator",
                        Decider::Random => "decider-random",
                        Decider::TrueWhenAllowed => "decider-true-when-allowed",
                        Decider::MostMisleading => "decider-most-misleading",
                    };
                    let ability = Value::Name(ability.clone());
                    line(Some(Text::new(id).with(name!("ability"), &ability)), vec![])
                }
                Event::Rewound { .. } => line(Some(Text::new("rewound")), vec![]),
                Event::ChainStopped => line(Some(Text::new("chain-stopped")), vec![]),
                // What went wrong inside an ability, which the Narrator may want to put right.
                Event::Module {
                    module, name, data, ..
                } if *module == ABILITIES && [CHAIN_STOPPED, SCRIPT_FAILED].contains(name) => {
                    line(Some(describe::story(name, data)), vec![])
                }
                Event::Module {
                    module,
                    name,
                    data,
                    visibility: Visibility::TruthOnly,
                } => {
                    let module = self.modules().get(module)?;
                    line(module.story(name, data), vec![])
                }
                _ => {
                    let to: Vec<SeatId> = match event.visibility() {
                        Visibility::Seats(seats) => seats.into_iter().collect(),
                        Visibility::Public | Visibility::TruthOnly => Vec::new(),
                    };
                    let first = to.first().copied();
                    let seen = event.project(first.map_or(Viewer::Public, Viewer::Seat))?;
                    line(self.line(&seen, first), to)
                }
            })
            .chain(why.and_then(|why| line(Some(why), vec![])))
            .collect()
    }
}

fn prompts(open: Vec<Open>) -> Vec<Prompt> {
    open.into_iter().map(|o| o.prompt).collect()
}

fn public_view(log: &GameLog, state: &GameState) -> PublicView {
    match project(log, state, Viewer::Public) {
        Projection::Public(view) => view,
        // `project` always gives the public viewer the public view.
        Projection::Seat(_) | Projection::Truth(_) => PublicView {
            phase: state.phase.clone(),
            seats: state.seats.clone(),
            known: Vec::new(),
            events: Vec::new(),
        },
    }
}

/// The facts announced about a seat, each with its latest value. Being alive has its own field.
fn revealed(events: &[PlayerEvent], seat: SeatId) -> Vec<FactValue> {
    let mut facts: Vec<FactValue> = Vec::new();
    for event in events {
        if let PlayerEvent::Announced { about, fact, value } = event
            && *about == Subject::Seat(seat)
            && *fact != ALIVE
        {
            facts.retain(|f| f.fact != *fact);
            facts.push(FactValue {
                fact: fact.clone(),
                value: value.into(),
            });
        }
    }
    facts
}

/// A seat joining or moving: who, and whom they now sit after, or `-first` when nobody.
fn seat_text(key: &str, seat: SeatId, after: Option<SeatId>) -> Text {
    let text = Text::new(key).with(name!("seat"), &Value::Seat(seat));
    match after {
        Some(after) => text.with(name!("after"), &Value::Seat(after)),
        None => Text::new(format!("{key}-first")).with(name!("seat"), &Value::Seat(seat)),
    }
}

/// Wording for a fact, such as `told-role`: the fact's value goes under the fact's name.
pub(super) fn fact_text(prefix: &str, about: Subject, fact: &Fact, value: &Value) -> Text {
    let mut text = Text::new(format!("{prefix}-{fact}")).or(format!("{prefix}-fact"));
    text = text
        .with(name!("fact"), &Value::Name(fact.0.clone()))
        .with(fact.0.clone(), value);
    if let Subject::Seat(seat) = about {
        text = text.with(name!("seat"), &Value::Seat(seat));
    }
    text
}

/// Everything `seat` has been told, with the truth beside it.
fn everything_told(log: &GameLog, seat: SeatId) -> Vec<ToldTruth> {
    let events = log.effective().into_iter().flat_map(|b| &b.outcomes);
    events
        .filter(|event| matches!(event, Event::Told { seat: to, .. } if *to == seat))
        .filter_map(told_truth)
        .collect()
}

/// Something a seat was told, with the truth beside it, if that's what the event is.
pub(super) fn told_truth(event: &Event) -> Option<ToldTruth> {
    let Event::Told {
        about, fact, look, ..
    } = event
    else {
        return None;
    };
    Some(ToldTruth {
        told: Told {
            about: *about,
            fact: fact.clone(),
            value: Detail::from(&look.shown),
        },
        truth: Detail::from(&look.truth),
        correct: look.truth == look.shown,
        chosen_by: match &look.chosen_by {
            Chooser::Truth => name!("truth"),
            Chooser::Appearance => name!("appearance"),
            Chooser::Facilitator => name!("facilitator"),
            Chooser::Random => name!("random"),
            Chooser::Policy(policy) => policy.clone(),
        },
    })
}
