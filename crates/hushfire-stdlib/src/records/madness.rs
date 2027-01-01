//! The madness ledger: who must keep up what, and whether they broke it.
//!
//! The Narrator picks a seat (`mad-who`) and writes what it must keep up (`mad-about`), such as
//! "is the Seer" or "isn't a wanderer". That's the seat's `mad-about` truth fact, a stored text.
//! Writing about the same seat again replaces it, and passing on it once the seat is in the
//! ledger takes the seat out. Each day, the Narrator is asked about every seat in the ledger:
//! did it break madness (`madness-verdict`)? The answer is the seat's `madness-verdict` truth
//! fact, `{day, broke}`, and can be changed that day.
//!
//! The ledger and the verdicts are the Narrator's alone. A player learns they're mad from the
//! ability that made them so, and the table learns the verdict from what the Narrator does about
//! it, such as executing them with the vote's own `execute`.
//!
//! # Commands
//!
//! The Narrator sends `pick` with a seat, `mad` with a stored text, `cancel` to pick nobody or
//! take the picked seat out of the ledger, and `verdict` with `{seat, broke}`.

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::Command;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, story};
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::day::seat_fact;

use super::{
    CANCEL, SEAT, event, narrator_only, pick, picked, set_seat, then, todays, verdict, who,
};

/// The madness module's identifier.
pub const MADNESS: ModuleId = ModuleId(name!("madness"));

/// A seat was put in the ledger. Truth only. Data: `{seat, about}`, `about` a stored text.
pub const MADNESS_NOTED: Name = name!("madness-noted");
/// A seat was taken out of the ledger. Truth only. Data: `{seat}`.
pub const MADNESS_ENDED: Name = name!("madness-ended");
/// The Narrator judged whether a seat broke madness today. Truth only. Data: `{seat, broke}`.
pub const MADNESS_JUDGED: Name = name!("madness-judged");

/// What a seat must keep up: a stored text. A truth fact.
pub const MAD_ABOUT: Fact = Fact(name!("mad-about"));
/// Whether a seat broke madness, and on which day: `{day, broke}`. A truth fact.
pub const MADNESS_VERDICT: Fact = Fact(name!("madness-verdict"));

/// The command that puts the picked seat in the ledger.
pub const MAD: Name = name!("mad");
/// The command that judges a seat.
pub const VERDICT: Name = name!("verdict");

const BROKE: Name = name!("broke");

/// Who the next ledger entry is about.
const PICKED: Fact = Fact(name!("madness-picked"));

/// The most characters in what a seat must keep up.
const MOST: u32 = 200;

/// Keeps the madness ledger. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Madness;

fn in_ledger(state: &GameState, seat: SeatId) -> bool {
    seat_fact(state, seat, &MAD_ABOUT).as_text().is_some()
}

impl Madness {
    fn note(state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let seat = super::about(state, &PICKED)?;
        let about = command.args.as_text().ok_or(Refusal(name!("bad-answer")))?;
        Ok(vec![
            event(
                MADNESS,
                MADNESS_NOTED,
                vec![
                    (SEAT, Value::Seat(seat)),
                    (name!("about"), Value::Text(about)),
                ],
                Visibility::TruthOnly,
            ),
            set_seat(seat, MAD_ABOUT, Value::Text(about)),
            pick(PICKED, None),
        ])
    }

    fn end(state: &GameState) -> Vec<Event> {
        let mut events = vec![pick(PICKED, None)];
        if let Some(seat) = picked(state, &PICKED).filter(|s| in_ledger(state, *s)) {
            events.push(event(
                MADNESS,
                MADNESS_ENDED,
                vec![(SEAT, Value::Seat(seat))],
                Visibility::TruthOnly,
            ));
            events.push(set_seat(seat, MAD_ABOUT, Value::Unit));
        }
        events
    }

    fn judge(state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let bad = || Refusal(name!("bad-answer"));
        let Value::Map(args) = &command.args else {
            return Err(bad());
        };
        let seat = args
            .get(&SEAT)
            .and_then(Value::as_seat)
            .filter(|seat| in_ledger(state, *seat))
            .ok_or(Refusal(name!("bad-target")))?;
        let broke = match args.get(&BROKE).and_then(Value::as_name).map(Name::as_str) {
            Some("yes") => true,
            Some("no") => false,
            _ => return Err(bad()),
        };
        Ok(vec![
            event(
                MADNESS,
                MADNESS_JUDGED,
                vec![(SEAT, Value::Seat(seat)), (BROKE, Value::Bool(broke))],
                Visibility::TruthOnly,
            ),
            set_seat(seat, MADNESS_VERDICT, verdict(state, BROKE, broke)),
        ])
    }
}

impl Module for Madness {
    fn id(&self) -> ModuleId {
        MADNESS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(MADNESS_NOTED, VisibilityClass::TruthOnly),
            EventDecl::new(MADNESS_ENDED, VisibilityClass::TruthOnly),
            EventDecl::new(MADNESS_JUDGED, VisibilityClass::TruthOnly),
        ]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        match settings {
            Value::Unit => Ok(()),
            _ => Err("the madness module has no settings".to_owned()),
        }
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        narrator_only(command)?;
        let state = ctx.state;
        if command.action == CANCEL {
            return Ok(Self::end(state));
        }
        if let Some(done) = super::picking(state, command, &PICKED) {
            return done;
        }
        match command.action.as_str() {
            "mad" => Self::note(state, command),
            "verdict" => Self::judge(state, command),
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        let mut offers = vec![who("mad-who", &name!("mad-who"), state, &PICKED)];
        if let Some(seat) = picked(state, &PICKED) {
            let reply = Reply::new(MAD, Args::Answer);
            let mut about = then(
                &format!("mad-about-{}", seat.0),
                name!("mad-about"),
                PromptKind::Write { most: MOST },
                reply,
                seat,
            );
            if let Some(words) = seat_fact(state, seat, &MAD_ABOUT).as_text() {
                about.prompt.current = Some(Answer::Written(words.0.to_string()));
                about.prompt.can_change = true;
                about.prompt.pass = Some(Text::new("madness-end"));
            }
            offers.push(about);
        }
        for seat in state.seats.iter().filter(|s| in_ledger(state, **s)) {
            let record = seat_fact(state, *seat, &MADNESS_VERDICT);
            let about = seat_fact(state, *seat, &MAD_ABOUT);
            let wording = Text::new("madness-verdict")
                .with(SEAT, &Value::Seat(*seat))
                .with(name!("about"), about);
            let mut prompt = Prompt::offered(
                format!("madness-verdict-{}", seat.0),
                name!("madness-verdict"),
                PromptKind::YesNo,
                wording,
            );
            prompt.can_change = true;
            prompt.current = todays(state, record, &BROKE).map(Answer::YesNo);
            let fixed = [(SEAT, Value::Seat(*seat))].into_iter().collect();
            offers.push(Offer {
                prompt,
                reply: Reply::new(VERDICT, Args::Under(BROKE, fixed)),
            });
        }
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        [MADNESS_NOTED, MADNESS_ENDED, MADNESS_JUDGED]
            .contains(name)
            .then(|| story(name, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![PICKED]
    }
}
