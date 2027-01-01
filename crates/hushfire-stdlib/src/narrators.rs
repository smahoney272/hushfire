//! Two Narrators, one who tells the truth and one who lies: a game rule one Narrator runs
//! ([ADR 0041](../../../docs/adr/0041-two-narrators-as-a-game-rule.md)).
//!
//! Each seat asks one of the two, `narrator-1` or `narrator-2`, and can change whom it asks at any
//! time in a phase that has this module, in front of everyone, as a player at a real table walks
//! over to the one they ask. A seat that doesn't choose keeps its last choice, and the `first`
//! setting gives everyone's choice to begin with. A game puts the module in the phases where
//! seats may choose, which must include the first phase in which anyone learns anything, such as
//! the first night: the module sets the rule up when it first enters.
//!
//! What a seat asking the lying Narrator learns from its abilities is false. The module keeps
//! the language's [`lied-to`](hushfire_engine::language::store::LIED_TO) fact on each seat in
//! step with whom it asks, so its information results go through the malfunction path: the
//! Narrator picks among false answers, with the same prompt and release as a true one. Answers
//! the Narrator gives aloud are kept with the Narrator's tools, as before.
//!
//! Once a game the Narrator may swap the two (`swap`). The `swap` setting says what the table
//! learns: `secret`, the default, tells nobody, and `announced` tells everyone. Either way the
//! table is told once, as the rule is set up, which one tells the truth.
//!
//! # Facts
//!
//! - `asks`, on each seat: whom it asks, announced to everyone and kept in the truth.
//! - `truthful`, on the game: the Narrator who tells the truth. Announced as the rule is set up,
//!   and again after an announced swap. The truth always holds the current one.
//! - `narrators-swapped`, on the game: whether the swap is spent. Truth only.
//!
//! # Commands
//!
//! A seat sends `ask` with `narrator-1` or `narrator-2`. The Narrator sends `swap`.
//!
//! # Settings
//!
//! `{ in-play, first, truthful, swap }`: whether the rule is played (`true` by default), whom
//! every seat asks to begin with (`narrator-1` by default), who tells the truth to begin with
//! (`narrator-1`, `narrator-2` or `random`, the default), and what the table learns of a swap
//! (`secret` or `announced`). A pack whose phases all its setups share can put the module in
//! with `in-play: false`, and a setup that plays the rule turns it on (ADR 0036). Until the rule
//! is set up, the module offers nothing and refuses every command.

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::store::LIED_TO;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView, SeenKnown};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, story};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::data::{event, map, set_truth};
use crate::day::{game_fact, seat_fact};

/// The two Narrators module's identifier.
pub const NARRATORS: ModuleId = ModuleId(name!("narrators"));

/// The rule was set up. Public. Data: `{truthful}`.
pub const NARRATORS_READY: Name = name!("narrators-ready");
/// A seat chose whom to ask. Public. Data: `{seat, narrator}`.
pub const ASKED: Name = name!("asked-narrator");
/// The Narrators swapped, and everyone is told. Public. Data: `{truthful}`.
pub const SWAPPED: Name = name!("narrators-swapped");
/// The Narrators swapped, and nobody is told. Truth only. Data: `{truthful}`.
pub const SWAPPED_SECRETLY: Name = name!("narrators-swapped-secretly");

/// Whom a seat asks. A seat fact, announced and kept in the truth.
pub const ASKS: Fact = Fact(name!("asks"));
/// The Narrator who tells the truth. A game fact.
pub const TRUTHFUL: Fact = Fact(name!("truthful"));
/// Whether the swap is spent. A game truth fact.
pub const SPENT: Fact = Fact(name!("narrators-swapped"));

/// The command a seat sends to choose whom it asks.
pub const ASK: Name = name!("ask");
/// The command the Narrator sends to swap the two.
pub const SWAP: Name = name!("swap");

/// The first Narrator.
pub const NARRATOR_1: Name = name!("narrator-1");
/// The second Narrator.
pub const NARRATOR_2: Name = name!("narrator-2");

const SEAT: Name = name!("seat");
const NARRATOR: Name = name!("narrator");

/// Who tells the truth to begin with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    One,
    Two,
    Random,
}

/// What the table learns of a swap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwapNews {
    Secret,
    Announced,
}

#[derive(Debug, Clone)]
struct Settings {
    in_play: bool,
    first: Name,
    truthful: Start,
    swap: SwapNews,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, String> {
        let mut parsed = Self {
            in_play: true,
            first: NARRATOR_1,
            truthful: Start::Random,
            swap: SwapNews::Secret,
        };
        let entries = match settings {
            Value::Unit => return Ok(parsed),
            Value::Map(entries) => entries,
            _ => return Err("the narrators module's settings are a map".to_owned()),
        };
        for (key, value) in entries {
            if key.as_str() == "in-play" {
                parsed.in_play = match value {
                    Value::Bool(on) => *on,
                    _ => {
                        return Err(format!(
                            "the narrators module's `in-play` can't be {value:?}"
                        ));
                    }
                };
                continue;
            }
            let word = value.as_name().map(Name::as_str);
            match (key.as_str(), word) {
                ("first", Some("narrator-1")) => parsed.first = NARRATOR_1,
                ("first", Some("narrator-2")) => parsed.first = NARRATOR_2,
                ("truthful", Some("narrator-1")) => parsed.truthful = Start::One,
                ("truthful", Some("narrator-2")) => parsed.truthful = Start::Two,
                ("truthful", Some("random")) => parsed.truthful = Start::Random,
                ("swap", Some("secret")) => parsed.swap = SwapNews::Secret,
                ("swap", Some("announced")) => parsed.swap = SwapNews::Announced,
                ("first" | "truthful" | "swap", _) => {
                    return Err(format!("the narrators module's `{key}` can't be {value:?}"));
                }
                _ => return Err(format!("the narrators module has no setting `{key}`")),
            }
        }
        Ok(parsed)
    }
}

/// Runs two Narrators. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Narrators;

fn other(narrator: &Name) -> Name {
    if *narrator == NARRATOR_1 {
        NARRATOR_2
    } else {
        NARRATOR_1
    }
}

fn is_narrator(name: &Name) -> bool {
    *name == NARRATOR_1 || *name == NARRATOR_2
}

/// The Narrator who tells the truth, once the rule is set up.
fn truthful(state: &GameState) -> Option<&Name> {
    game_fact(state, &TRUTHFUL).as_name()
}

/// Whom a seat asks, once it has a choice.
fn asks(state: &GameState, seat: SeatId) -> Option<&Name> {
    seat_fact(state, seat, &ASKS).as_name()
}

fn module_event(name: Name, data: Vec<(Name, Value)>, visibility: Visibility) -> Event {
    event(NARRATORS, name, map(data), visibility)
}

fn announce(about: Subject, fact: Fact, value: Value) -> Event {
    Event::Announced { about, fact, value }
}

/// What a seat asking `narrator` is told, when `truthful` tells the truth.
fn lied_to(seat: SeatId, narrator: &Name, truthful: &Name) -> Event {
    set_truth(
        Subject::Seat(seat),
        Fact(LIED_TO),
        Value::Bool(narrator != truthful),
    )
}

/// A seat's choice: in the truth, to everyone, and whether it's lied to.
fn choose(seat: SeatId, narrator: &Name, truthful: &Name) -> Vec<Event> {
    let choice = Value::Name(narrator.clone());
    vec![
        set_truth(Subject::Seat(seat), ASKS, choice.clone()),
        announce(Subject::Seat(seat), ASKS, choice),
        lied_to(seat, narrator, truthful),
    ]
}

/// The last value a viewer knows for a fact.
fn known<'v>(known: &'v [SeenKnown], about: Subject, fact: &Fact) -> Option<&'v Value> {
    known
        .iter()
        .rev()
        .find(|k| k.about == about && k.fact == *fact)
        .map(|k| &k.value)
}

fn narrator_choices() -> Vec<Choice> {
    [NARRATOR_1, NARRATOR_2]
        .into_iter()
        .map(|id| Choice {
            wording: Text::new(id.as_str()),
            id,
        })
        .collect()
}

impl Narrators {
    /// Sets the rule up the first time, and gives any seat without a choice the first one.
    fn set_up(state: &GameState, settings: &Settings, rng: &mut DetRng) -> Vec<Event> {
        let mut events = Vec::new();
        let truthful = if let Some(name) = truthful(state) {
            name.clone()
        } else {
            let first = match settings.truthful {
                Start::One => NARRATOR_1,
                Start::Two => NARRATOR_2,
                Start::Random => rng
                    .choose(&[NARRATOR_1, NARRATOR_2])
                    .cloned()
                    .unwrap_or(NARRATOR_1),
            };
            let value = Value::Name(first.clone());
            events.push(set_truth(Subject::Game, TRUTHFUL, value.clone()));
            events.push(announce(Subject::Game, TRUTHFUL, value.clone()));
            events.push(module_event(
                NARRATORS_READY,
                vec![(name!("truthful"), value)],
                Visibility::Public,
            ));
            first
        };
        for seat in &state.seats {
            if asks(state, *seat).is_none() {
                events.extend(choose(*seat, &settings.first, &truthful));
            }
        }
        events
    }
}

impl Module for Narrators {
    fn id(&self) -> ModuleId {
        NARRATORS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(NARRATORS_READY, VisibilityClass::Public),
            EventDecl::new(ASKED, VisibilityClass::Public),
            EventDecl::new(SWAPPED, VisibilityClass::Public),
            EventDecl::new(SWAPPED_SECRETLY, VisibilityClass::TruthOnly),
        ]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        Settings::parse(settings).map(|_| ())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        if Settings::parse(settings).is_ok_and(|s| !s.in_play) {
            return Unattended::Waits;
        }
        Unattended::NeedsNarrator("players ask one of two Narrators".to_owned())
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        Settings::parse(ctx.settings)
            .ok()
            .filter(|s| s.in_play)
            .map_or_default(|s| Self::set_up(ctx.state, &s, rng))
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let state = ctx.state;
        let settings = Settings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let truthful = truthful(state).ok_or(Refusal(name!("not-now")))?.clone();
        match (command.action.as_str(), &command.actor) {
            ("ask", actor) => {
                // A seat asks for itself; the Narrator answers for a seat at a real table.
                let (seat, answer) = match *actor {
                    Actor::Seat(seat) => (seat, &command.args),
                    Actor::Facilitator => (
                        command
                            .args
                            .get(&SEAT)
                            .and_then(Value::as_seat)
                            .ok_or(Refusal(name!("bad-target")))?,
                        command.args.get(&NARRATOR).unwrap_or(&Value::Unit),
                    ),
                    _ => return Err(Refusal(name!("not-allowed"))),
                };
                if !state.has_seat(seat) {
                    return Err(Refusal(name!("bad-target")));
                }
                let narrator = answer
                    .as_name()
                    .filter(|name| is_narrator(name))
                    .ok_or(Refusal(name!("bad-answer")))?;
                // Asking the one already asked changes nothing.
                if asks(state, seat) == Some(narrator) {
                    return Ok(Vec::new());
                }
                let mut events = vec![module_event(
                    ASKED,
                    vec![
                        (SEAT, Value::Seat(seat)),
                        (NARRATOR, Value::Name(narrator.clone())),
                    ],
                    Visibility::Public,
                )];
                events.extend(choose(seat, narrator, &truthful));
                Ok(events)
            }
            ("swap", Actor::Facilitator) => {
                if game_fact(state, &SPENT) == &Value::Bool(true) {
                    return Err(Refusal(name!("spent")));
                }
                let now = other(&truthful);
                let value = Value::Name(now.clone());
                let data = vec![(name!("truthful"), value.clone())];
                let mut events = match settings.swap {
                    SwapNews::Secret => {
                        vec![module_event(SWAPPED_SECRETLY, data, Visibility::TruthOnly)]
                    }
                    SwapNews::Announced => vec![
                        module_event(SWAPPED, data, Visibility::Public),
                        announce(Subject::Game, TRUTHFUL, value.clone()),
                    ],
                };
                events.push(set_truth(Subject::Game, TRUTHFUL, value));
                events.push(set_truth(Subject::Game, SPENT, Value::Bool(true)));
                for seat in &state.seats {
                    if let Some(narrator) = asks(state, *seat) {
                        events.push(lied_to(*seat, narrator, &now));
                    }
                }
                Ok(events)
            }
            ("swap", _) => Err(Refusal(name!("not-allowed"))),
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn table(&self, view: &PublicView, _settings: &Value) -> TableParts {
        // Each label says, in words, whether the table believes that Narrator tells the truth.
        // After a secret swap the table still believes what it was told at the start.
        let believed = known(&view.known, Subject::Game, &TRUTHFUL).and_then(Value::as_name);
        let badges = view
            .seats
            .iter()
            .filter_map(|seat| {
                let narrator = known(&view.known, Subject::Seat(*seat), &ASKS)?.as_name()?;
                let text = Text::new("asks-narrator")
                    .with(NARRATOR, &Value::Name(narrator.clone()))
                    .with(name!("truthful"), &Value::Bool(believed == Some(narrator)));
                Some((*seat, text))
            })
            .collect();
        TableParts {
            badges,
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        // Until the rule is set up, there's nobody to ask.
        if known(&view.known, Subject::Game, &TRUTHFUL).is_none() {
            return Vec::new();
        }
        let current = known(&view.known, Subject::Seat(view.seat), &ASKS)
            .and_then(Value::as_name)
            .map(|narrator| Answer::Options(vec![narrator.clone()]));
        let mut prompt = Prompt::offered(
            "ask-narrator",
            name!("ask-narrator"),
            PromptKind::ChooseOptions {
                choices: narrator_choices(),
                least: 1,
                most: 1,
            },
            Text::new("ask-narrator"),
        );
        prompt.can_change = true;
        prompt.current = current;
        vec![Offer {
            prompt,
            reply: Reply::new(ASK, Args::Answer).for_seat(SEAT, Some(NARRATOR)),
        }]
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        let Some(truthful) = truthful(state) else {
            return NarratorParts::default();
        };
        if game_fact(state, &SPENT) == &Value::Bool(true) {
            return NarratorParts::default();
        }
        let wording =
            Text::new("swap-narrators").with(name!("truthful"), &Value::Name(truthful.clone()));
        let prompt = Prompt::offered(
            "swap-narrators",
            name!("swap-narrators"),
            PromptKind::Acknowledge,
            wording,
        );
        NarratorParts {
            offers: vec![Offer {
                prompt,
                reply: Reply::new(SWAP, Args::Fixed(Value::Unit)),
            }],
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        [NARRATORS_READY, ASKED, SWAPPED, SWAPPED_SECRETLY]
            .contains(name)
            .then(|| story(name, data))
    }
}
