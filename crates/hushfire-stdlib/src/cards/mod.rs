//! Cards: decks, hands, and choosing which cards to give up
//! ([ADR 0118](../../../../docs/adr/0118-decks-and-hands.md)).
//!
//! When its phase starts the module does its `steps` in order, waiting wherever a player has to
//! choose, and then publishes [`CARDS_DONE`], which a plan needs an exit on.
//!
//! Cards are kept where the ability language keeps them, in zones: a player's are in their
//! [`HAND`], and decks and discards belong to the game. So abilities can move them too. A player
//! always knows their own hand: it's told to them each time it changes. When an ability changed it,
//! they're told when this module next runs. Everyone sees how many cards each player has.
//!
//! **Nobody else is told which cards a player gets, or gives up unseen,** and until everyone has
//! chosen nobody is told who has.
//!
//! Who plays a part is whoever is shown alive ([ADR 0040]).
//!
//! # Settings
//!
//! `seconds` is how long each choice has. Then it's made at random. `steps` (needed) is a list:
//!
//! ```yaml
//! steps:
//!   - fill: deck # shuffled, in place of what was there
//!     with: { steward: 3, thief: 3, guard: 3 }
//!   - deal: 2 # from the top of the deck
//!     who: everyone
//!   - put: 1 # each picks one from their hand
//!     who: { marked: owes }
//!     to: discard
//!     shown: true
//!   - hand-to: team # the leader's whole hand
//!     who: leader
//!   - turns: { turncoat: raiders } # whoever holds the card joins the team
//!   - out: empty-handed # whoever has none left
//! ```
//!
//! - `who` is `everyone` (the default), `leader`, `team` (the last one approved), or
//!   `{ marked: <kind> }`: whoever abilities gave a marker of that kind, once for each marker. The
//!   step takes the markers away.
//! - `deal` also has `from` (`deck`, unless it's set), `up-to: true` to deal only as many as they're
//!   short of, and `refill`, the zone shuffled in when there aren't enough cards.
//! - `turns` changes the team of whoever holds the card, and tells nobody else.
//! - `put` also has `to` (`discard`, unless it's set), `shown` and `shuffle`. Someone with no more cards
//!   than they have to put down isn't asked.
//!
//! `kept-in` names another zone to keep these cards in, apart from the hand, such as `loyalty`. Players
//! are told what's there as a fact of that name.
//!
//! Dealing in stages is this module in more than one phase
//! ([ADR 0120](../../../../docs/adr/0120-staged-dealing.md)).
//!
//! # Commands
//!
//! | Action  | From               | Args                                         |
//! | ------- | ------------------ | -------------------------------------------- |
//! | `pick`  | someone who's asked | a card, or a list of them, as `card-1` for the first |
//! | `close` | the Narrator       | unit: the rest is picked at random           |
//!
//! The Narrator sends `pick` with `{seat, cards}`.
//!
//! # Events
//!
//! | Event           | Who sees it | Data                                 |
//! | --------------- | ----------- | ------------------------------------ |
//! | `deck-filled`   | everyone    | `{zone, count}`                      |
//! | `deck-refilled` | everyone    | `{zone, count}`                      |
//! | `cards-dealt`   | everyone    | `{seats, count}`: how many in all    |
//! | `cards-asked`   | everyone    | `{step, seats, to}`                  |
//! | `cards-offered` | the player  | `{seat, cards, count}`               |
//! | `cards-picked`  | the player  | `{seat, cards}`                      |
//! | `card-played`   | everyone    | `{seat, card, to}`, for each shown   |
//! | `cards-put`     | everyone    | `{seat, count, to}`, if not shown    |
//! | `hand-given`    | everyone    | `{seat, to, count}`                  |
//! | `hands-counted` | everyone    | `{seats, counts, zone}`              |
//! | `cards-done`    | everyone    | nothing                              |
//!
//! With a pack's rules ([`Cards::with_rules`]), abilities hear [`CARD_PLAYED`], and a death for
//! having no cards left, whose `cause` is [`NO_CARDS`].
//!
//! [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md

use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::{WORKING, ZONES};
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{PhasePlan, PlanError};
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module, story};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::answer_correction;
use crate::data::{event, int, map, read_seats};
use crate::missions::{own, players};
use crate::records::narrator_only;

mod picking;
mod play;
mod settings;

use picking::{Open, place, place_name};
use play::Play;
pub use settings::{CardsSettings, Step, Who};

/// The module's identifier.
pub const CARDS: ModuleId = ModuleId(name!("cards"));
/// The zone a player's cards are in.
pub const HAND: Name = name!("hand");
/// What a player is told their hand is: a list of cards, or [`NO_CARD`] alone when it's empty.
pub const CARD: Fact = Fact(name!("card"));
/// What an empty hand is told as.
pub const NO_CARD: Name = name!("none");
/// The `cause` of a death for having no cards left.
pub const NO_CARDS: Name = name!("no-cards");

/// A deck was made and shuffled. Public. Data: `{zone, count}`.
pub const DECK_FILLED: Name = name!("deck-filled");
/// Used cards were shuffled in under a deck that ran short. Public. Data: `{zone, count}`.
pub const DECK_REFILLED: Name = name!("deck-refilled");
/// Cards were dealt. Public. Data: `{seats, count}`.
pub const CARDS_DEALT: Name = name!("cards-dealt");
/// These seats pick cards. Public. Data: `{step, seats, to}`.
pub const CARDS_ASKED: Name = name!("cards-asked");
/// What one player picks from. Seen by that seat. Data: `{seat, cards, count}`.
pub const CARDS_OFFERED: Name = name!("cards-offered");
/// A player picked. Seen by that seat. Data: `{seat, cards}`, each by its place, from 1.
pub const CARDS_PICKED: Name = name!("cards-picked");
/// A card was put down for everyone to see. Public. Data: `{seat, card, to}`.
pub const CARD_PLAYED: Name = name!("card-played");
/// Cards were put down unseen. Public. Data: `{seat, count, to}`.
pub const CARDS_PUT: Name = name!("cards-put");
/// A player gave another their hand. Public. Data: `{seat, to, count}`.
pub const HAND_GIVEN: Name = name!("hand-given");
/// How many cards each player has. Public. Data: `{seats, counts, zone}`.
pub const HANDS_COUNTED: Name = name!("hands-counted");
/// Every step is done. Public.
pub const CARDS_DONE: Name = name!("cards-done");

/// The timer for each choice, when the settings give it one.
pub const CARDS_TIMER: DeadlineId = DeadlineId(name!("cards-timer"));

const PICK: Name = name!("pick");
const CLOSE: Name = name!("close");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const COUNT: Name = name!("count");
const COUNTS: Name = name!("counts");
const ZONE: Name = name!("zone");
const TO: Name = name!("to");
const STEP: Name = name!("step");
const CARDS_KEY: Name = name!("cards");
const CARD_KEY: Name = name!("card");

/// Deals, collects and counts cards. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Cards {
    rules: Option<Arc<Rules>>,
}

impl Cards {
    /// Cards whose playing a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    fn play<'a>(&'a self, ctx: &'a ModuleContext<'a>) -> Option<Play<'a>> {
        // Bad settings are caught when the pack is compiled.
        let settings = CardsSettings::parse(ctx.settings).ok()?;
        Some(Play {
            ctx,
            rules: self.rules.as_deref(),
            settings,
            state: ctx.state.clone(),
            events: Vec::new(),
        })
    }

    /// Goes on with the cards as they've been picked.
    fn go_on(&self, ctx: &ModuleContext<'_>, open: &Open, rng: &mut DetRng) -> Vec<Event> {
        self.play(ctx).map_or_default(|mut play| {
            play.go_on(open, rng);
            play.events
        })
    }
}

fn open(ctx: &ModuleContext<'_>) -> Option<Open> {
    Open::read(own(ctx.history, &CARDS))
}

/// What's wrong with the cards in a plan, which the module can't see alone: every team a card sends
/// someone to has to be one of the pack's.
#[must_use]
pub fn problems(plan: &PhasePlan, is_team: impl Fn(&Name) -> bool) -> Vec<PlanError> {
    let mut found = Vec::new();
    for phase in &plan.phases {
        for used in phase.modules.iter().filter(|used| used.module == CARDS) {
            let Ok(settings) = CardsSettings::parse(&used.settings) else {
                continue;
            };
            for team in settings.teams().filter(|team| !is_team(team)) {
                found.push(PlanError::BadSettings {
                    phase: phase.id.clone(),
                    module: CARDS,
                    problem: format!(
                        "a card turns players to {team}, which isn't a team in the pack"
                    ),
                });
            }
        }
    }
    found
}

impl Module for Cards {
    fn id(&self) -> ModuleId {
        CARDS
    }

    fn events(&self) -> Vec<EventDecl> {
        let public = [
            DECK_FILLED,
            DECK_REFILLED,
            CARDS_DEALT,
            CARDS_ASKED,
            CARD_PLAYED,
            CARDS_PUT,
            HAND_GIVEN,
            HANDS_COUNTED,
            CARDS_DONE,
        ];
        let public = public.map(|name| EventDecl::new(name, VisibilityClass::Public));
        let private = [CARDS_OFFERED, CARDS_PICKED];
        let private = private.map(|name| EventDecl::new(name, VisibilityClass::Seats));
        public.into_iter().chain(private).collect()
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = CardsSettings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match CardsSettings::parse(settings) {
            Ok(s) if s.seconds.is_some() || !s.asks() => Unattended::Ends(vec![CARDS_DONE]),
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        self.play(ctx).map_or_default(|mut play| {
            play.run(0, rng);
            play.events
        })
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let mut open = open(ctx).ok_or(Refusal(name!("not-now")))?;
        match command.action.as_str() {
            "close" => {
                narrator_only(command)?;
                return Ok(self.go_on(ctx, &open, rng));
            }
            "pick" => {}
            _ => return Err(Refusal(name!("unknown-action"))),
        }
        let playing = players(ctx.state);
        let (seat, cards) = match command.actor {
            Actor::Seat(seat) => (Some(seat), Some(&command.args)),
            Actor::Facilitator => (
                command.args.get(&SEAT).and_then(Value::as_seat),
                command.args.get(&CARDS_KEY),
            ),
            _ => (None, None),
        };
        let seat = seat
            .filter(|seat| open.seats.contains(seat) && playing.contains(seat))
            .ok_or(Refusal(name!("not-allowed")))?;
        let (offered, count) = open.offered.get(&seat).cloned().unwrap_or_default();
        let picked = match cards {
            Some(Value::List(cards)) => cards.iter().map(place).collect(),
            Some(card) => place(card).map(|place| vec![place]),
            None => None,
        };
        let mut picked: Vec<usize> = picked.unwrap_or_default();
        picked.sort_unstable();
        picked.dedup();
        if picked.len() != count || picked.iter().any(|at| *at >= offered.len()) {
            return Err(Refusal(name!("bad-answer")));
        }
        let names = picked.iter().filter_map(|at| place_name(*at));
        let data = map([
            (SEAT, Value::Seat(seat)),
            (CARDS_KEY, Value::List(names.map(Value::Name).collect())),
        ]);
        let mut events = vec![event(CARDS, CARDS_PICKED, data, Visibility::seat(seat))];
        open.picked.insert(seat, picked);
        if open.all_picked(&playing) {
            events.extend(self.go_on(ctx, &open, rng));
        }
        Ok(events)
    }

    /// Someone who died or left isn't waited for.
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let told = answer_correction(self.rules.as_deref(), ctx, from, events, rng);
        if !told.is_empty() {
            return told;
        }
        match open(ctx) {
            Some(open) if open.all_picked(&players(ctx.state)) => self.go_on(ctx, &open, rng),
            _ => Vec::new(),
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        match open(ctx).filter(|_| *deadline == CARDS_TIMER) {
            Some(open) => self.go_on(ctx, &open, rng),
            None => Vec::new(),
        }
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        // Only the hand itself has a badge: other cards are told of as they're dealt.
        let hand = Value::Name(HAND);
        let counted = of_module(&view.events, &CARDS)
            .rfind(|(name, data)| **name == HANDS_COUNTED && data.get(&ZONE) == Some(&hand));
        let badges = counted.map_or_default(|(_, data)| {
            let counts = data.get(&COUNTS).and_then(Value::as_list);
            let counts = counts.unwrap_or_default().iter().cloned();
            let seats = read_seats(data.get(&SEATS)).into_iter();
            seats
                .zip(counts)
                .filter(|(seat, _)| view.seats.contains(seat))
                .map(|(seat, n)| (seat, Text::new("cards-in-hand").with(COUNT, &n)))
                .collect()
        });
        TableParts {
            badges,
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let open = Open::read(of_module(view.this_phase(), &CARDS));
        let Some(open) = open.filter(|_| view.alive().contains(&view.seat)) else {
            return Vec::new();
        };
        let Some((cards, count)) = open.offered.get(&view.seat) else {
            return Vec::new();
        };
        let most = u32::try_from(*count).unwrap_or(u32::MAX);
        let choice = |(at, card): (usize, &Name)| {
            Some(Choice {
                id: place_name(at)?,
                wording: Text::new("pick-card").with(CARD_KEY, &Value::Name(card.clone())),
            })
        };
        let step = CardsSettings::parse(settings).ok();
        let step = step.and_then(|s| Some((s.steps.get(open.step)?.clone(), s.seconds)));
        let (to, shown, timed) = match step {
            Some((Step::Put { to, shown, .. }, seconds)) => (to, shown, seconds.is_some()),
            _ => return Vec::new(),
        };
        let key = if shown {
            "pick-cards-shown"
        } else {
            "pick-cards"
        };
        let mut prompt = Prompt::asked(
            format!("cards-{}-{}", view.phases_entered(), open.step),
            name!("pick-cards"),
            PromptKind::ChooseOptions {
                choices: cards.iter().enumerate().filter_map(choice).collect(),
                least: most,
                most,
            },
            Text::new(key)
                .with(COUNT, &int(*count))
                .with(ZONE, &Value::Name(to)),
        );
        prompt.can_change = true;
        prompt.current = open.picked.get(&view.seat).map(|places| {
            let names = places.iter().filter_map(|at| place_name(*at));
            Answer::Options(names.collect())
        });
        prompt.deadline = timed.then_some(CARDS_TIMER);
        vec![Offer {
            prompt,
            reply: Reply::new(PICK, Args::Answer).for_seat(SEAT, Some(CARDS_KEY)),
        }]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, _: &Value) -> NarratorParts {
        let open = Open::read(of_module(view.this_phase(), &CARDS));
        let close = open.map(|open| Offer {
            prompt: Prompt::offered(
                format!("cards-close-{}-{}", view.phases_entered(), open.step),
                name!("cards-close"),
                PromptKind::Acknowledge,
                Text::new("cards-close"),
            ),
            reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
        });
        NarratorParts {
            offers: close.into_iter().collect(),
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        // A player's hand is told to them as their own, and the table shows how many each has.
        let told = [DECK_FILLED, DECK_REFILLED, CARDS_DEALT, CARDS_ASKED];
        let told = told.contains(name) || [CARD_PLAYED, CARDS_PUT, HAND_GIVEN].contains(name);
        let mut text = told.then(|| story(name, data))?;
        // Zones are worded as `zone-discard`, wherever they are in an event.
        if ![HAND_GIVEN].contains(name)
            && let Some(to) = data.get(&TO)
        {
            text = text.with(ZONE, to);
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        // The Narrator sees each hand in what its player was told.
        let language = WORKING.into_iter().chain([ZONES]);
        language.map(Fact).collect()
    }
}
