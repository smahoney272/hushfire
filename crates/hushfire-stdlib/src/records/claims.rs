//! Claims: who said they were which role, kept as a history everyone can read.
//!
//! The Narrator picks who claimed (`claim-who`), then the role they claimed (`claim-role`), from
//! the roles everyone was told are in the game. A claim was said in front of everyone, so it's
//! public: `claimed {seat, role}`. The seat's `claimed` truth fact lists every role it has
//! claimed, in order, for abilities that care whether a claim is new.
//!
//! # Commands
//!
//! The Narrator sends `pick` with a seat, `claim` with a role, and `cancel` to pick nobody.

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

use crate::day::seat_fact;

use super::{
    SEAT, about, event, narrator_only, pick, picking, role_choices, roles, set_seat, then, who,
};

/// The claims module's identifier.
pub const CLAIMS: ModuleId = ModuleId(name!("claims"));

/// Someone claimed a role. Public. Data: `{seat, role}`.
pub const CLAIMED_EVENT: Name = name!("claimed");

/// Every role a seat has claimed, in order: a list of names. A truth fact.
pub const CLAIMED: Fact = Fact(name!("claimed"));

/// The command that records a claim.
pub const CLAIM: Name = name!("claim");

/// Who the next claim is by.
const PICKED: Fact = Fact(name!("claims-picked"));

/// Records claims. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Claims;

impl Module for Claims {
    fn id(&self) -> ModuleId {
        CLAIMS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(CLAIMED_EVENT, VisibilityClass::Public)]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        match settings {
            Value::Unit => Ok(()),
            _ => Err("the claims module has no settings".to_owned()),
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
        if command.action != CLAIM {
            return Err(Refusal(name!("unknown-action")));
        }
        let seat = about(state, &PICKED)?;
        let role = command
            .args
            .as_name()
            .filter(|role| roles(state).contains(role))
            .ok_or(Refusal(name!("bad-answer")))?
            .clone();
        let mut claimed = seat_fact(state, seat, &CLAIMED)
            .as_list()
            .map_or_default(<[Value]>::to_vec);
        claimed.push(Value::Name(role.clone()));
        Ok(vec![
            event(
                CLAIMS,
                CLAIMED_EVENT,
                vec![
                    (SEAT, Value::Seat(seat)),
                    (name!("role"), Value::Name(role)),
                ],
                Visibility::Public,
            ),
            set_seat(seat, CLAIMED, Value::List(claimed)),
            pick(PICKED, None),
        ])
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        let roles = roles(state);
        // Before anyone is told the roles, there's nothing to claim.
        if roles.is_empty() {
            return NarratorParts::default();
        }
        let mut offers = vec![who("claim-who", &name!("claim-who"), state, &PICKED)];
        if let Some(seat) = super::picked(state, &PICKED) {
            let kind = PromptKind::ChooseOptions {
                choices: role_choices(&roles),
                least: 1,
                most: 1,
            };
            let reply = Reply::new(CLAIM, Args::Answer);
            offers.push(then("claim-role", name!("claim-role"), kind, reply, seat));
        }
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        (*name == CLAIMED_EVENT).then(|| story(name, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![PICKED]
    }
}
