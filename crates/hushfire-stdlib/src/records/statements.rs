//! Statement verdicts: whether something a player said was true.
//!
//! The Narrator picks who made the statement (`statement-who`), then says whether it was true
//! (`statement-true`). That's the seat's `statement-verdict` truth fact, `{day, true}`, for
//! abilities that act on a statement proving true. The verdict is the Narrator's alone: the table
//! learns of it from what follows.
//!
//! # Commands
//!
//! The Narrator sends `pick` with a seat, `judge` with `yes` or `no`, and `cancel` to pick
//! nobody.

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::Command;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, story};
use hushfire_engine::screen::prompt::{Args, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::{
    SEAT, about, event, narrator_only, pick, picked, picking, set_seat, then, verdict, who,
};

/// The statements module's identifier.
pub const STATEMENTS: ModuleId = ModuleId(name!("statements"));

/// The Narrator judged a statement. Truth only. Data: `{seat, true}`.
pub const STATEMENT_JUDGED: Name = name!("statement-judged");

/// Whether a seat's latest statement was true, and on which day: `{day, true}`. A truth fact.
pub const STATEMENT_VERDICT: Fact = Fact(name!("statement-verdict"));

/// The command that judges the picked seat's statement.
pub const JUDGE: Name = name!("judge");

const TRUE: Name = name!("true");

/// Whose statement is being judged.
const PICKED: Fact = Fact(name!("statements-picked"));

/// Records statement verdicts. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Statements;

impl Module for Statements {
    fn id(&self) -> ModuleId {
        STATEMENTS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(STATEMENT_JUDGED, VisibilityClass::TruthOnly)]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        match settings {
            Value::Unit => Ok(()),
            _ => Err("the statements module has no settings".to_owned()),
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
        if let Some(done) = picking(state, command, &PICKED) {
            return done;
        }
        if command.action != JUDGE {
            return Err(Refusal(name!("unknown-action")));
        }
        let seat = about(state, &PICKED)?;
        let held = match command.args.as_name().map(Name::as_str) {
            Some("yes") => true,
            Some("no") => false,
            _ => return Err(Refusal(name!("bad-answer"))),
        };
        Ok(vec![
            event(
                STATEMENTS,
                STATEMENT_JUDGED,
                vec![(SEAT, Value::Seat(seat)), (TRUE, Value::Bool(held))],
                Visibility::TruthOnly,
            ),
            set_seat(seat, STATEMENT_VERDICT, verdict(state, TRUE, held)),
            pick(PICKED, None),
        ])
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        let mut offers = vec![who(
            "statement-who",
            &name!("statement-who"),
            state,
            &PICKED,
        )];
        if let Some(seat) = picked(state, &PICKED) {
            let reply = Reply::new(JUDGE, Args::Answer);
            let label = name!("statement-true");
            offers.push(then(
                "statement-true",
                label,
                PromptKind::YesNo,
                reply,
                seat,
            ));
        }
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        (*name == STATEMENT_JUDGED).then(|| story(name, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![PICKED]
    }
}
