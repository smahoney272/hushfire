//! The Narrator's changes to a deal before it's revealed.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::Name;
use hushfire_engine::input::Command;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::setup::config::RoleId;
use crate::setup::{deal, knowledge, screen};

use super::{
    ADJUSTMENT_PICKED, CHOSEN_BELIEF, CHOSEN_BLUFFS, CHOSEN_MARKS, FIXED, REVIEW, Settings,
    SetupModule, reason, role_arg,
};

impl SetupModule {
    pub(super) fn handle_facilitator(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let settings = Settings::parse(ctx.settings).map_err(|e| Refusal(reason(&e)))?;
        if !settings.review {
            return Err(Refusal(name!("no-review")));
        }
        if Self::stage(ctx.state) != Some(&REVIEW) {
            return Err(Refusal(name!("already-revealed")));
        }
        let state = ctx.state;
        let seat_arg = |key: Name| {
            command
                .args
                .get(&key)
                .and_then(Value::as_seat)
                .filter(|s| state.has_seat(*s))
                .ok_or(Refusal(name!("bad-seat")))
        };
        let mut events = Vec::new();
        match command.action.as_str() {
            "assign" => {
                let seat = seat_arg(name!("seat"))?;
                let role = command
                    .args
                    .get(&name!("role"))
                    .and_then(Value::as_name)
                    .map(|n| RoleId(n.clone()))
                    .filter(|r| self.config.role(r).is_some())
                    .ok_or(Refusal(name!("unknown-role")))?;
                self.set_role(seat, &role, &mut events);
                events.push(Event::TruthSet {
                    subject: Subject::Seat(seat),
                    fact: FIXED,
                    value: Value::Bool(true),
                });
            }
            "swap" => {
                let (a, b) = (seat_arg(name!("seat"))?, seat_arg(name!("with"))?);
                let roles = Self::assigned(state);
                let (Some(role_a), Some(role_b)) = (roles.get(&a), roles.get(&b)) else {
                    return Err(Refusal(name!("seat-unassigned")));
                };
                self.set_role(a, role_b, &mut events);
                self.set_role(b, role_a, &mut events);
                for (seat, from) in [(a, b), (b, a)] {
                    events.push(Event::TruthSet {
                        subject: Subject::Seat(seat),
                        fact: FIXED,
                        value: Value::Bool(Self::seat_flag(state, from, &FIXED)),
                    });
                }
            }
            "redeal" => {
                let fixed = Self::fixed(state);
                // Picks the Narrator made for fixed roles stay; the rest are drawn again.
                let mut given = Self::picks(state);
                given.retain(|role, _| fixed.values().any(|r| r == role));
                let dealt = deal::deal(
                    &self.config,
                    &state.seats,
                    &fixed,
                    &given,
                    &self.leanings,
                    rng,
                )
                .map_err(|e| Refusal(Self::failure_reason(&e)))?;
                self.drawn(&dealt, &mut events);
            }
            "adjust" => events.extend(self.adjust(state, command)?),
            "believe" => return self.believe(state, command),
            "bluffs" => return self.choose_bluffs(state, command),
            "mark" => return self.mark(state, command),
            "reveal" => {
                let roles = Self::assigned(state);
                if roles.len() != state.seats.len() {
                    return Err(Refusal(name!("deal-incomplete")));
                }
                return Ok(self.reveal(state, &roles, rng));
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        }
        events.push(self.problems_event(state, &events));
        Ok(events)
    }

    /// Picks the role a seat believes it holds. See the `believe` command.
    fn believe(&self, state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let roles = Self::assigned(state);
        let seat = command
            .args
            .get(&name!("seat"))
            .and_then(Value::as_seat)
            .filter(|s| state.has_seat(*s))
            .ok_or(Refusal(name!("bad-seat")))?;
        let holder = roles.get(&seat).ok_or(Refusal(name!("seat-unassigned")))?;
        let role = role_arg(command, &name!("role"))?;
        knowledge::can_believe(&self.config, holder, &role, &roles).map_err(Refusal)?;
        Ok(vec![Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: CHOSEN_BELIEF,
            value: Value::Name(role.0),
        }])
    }

    /// Picks the bluffs. See the `bluffs` command.
    fn choose_bluffs(&self, state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let roles = Self::assigned(state);
        let most = self
            .config
            .bluffs
            .as_ref()
            .map(|b| usize::from(b.count))
            .ok_or(Refusal(name!("no-bluffs")))?;
        // One pick from the board arrives alone, several as a list.
        let one;
        let list = match command.args.get(&name!("roles")) {
            Some(Value::List(list)) => list.as_slice(),
            Some(single @ Value::Name(_)) => {
                one = [single.clone()];
                one.as_slice()
            }
            _ => return Err(Refusal(name!("bad-roles"))),
        };
        if list.len() > most {
            return Err(Refusal(name!("too-many")));
        }
        let mut picked = Vec::new();
        for value in list {
            let role = value
                .as_name()
                .map(|n| RoleId(n.clone()))
                .ok_or(Refusal(name!("unknown-role")))?;
            knowledge::can_bluff(&self.config, &role, &roles).map_err(Refusal)?;
            if picked.contains(&Value::Name(role.0.clone())) {
                return Err(Refusal(name!("bad-roles")));
            }
            picked.push(Value::Name(role.0));
        }
        Ok(vec![Event::TruthSet {
            subject: Subject::Game,
            fact: CHOSEN_BLUFFS,
            value: Value::List(picked),
        }])
    }

    /// Picks the seat a mark goes on. See the `mark` command.
    fn mark(&self, state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let kind = command
            .args
            .get(&name!("mark"))
            .and_then(Value::as_name)
            .ok_or(Refusal(name!("unknown-mark")))?;
        let rule = self
            .config
            .marks
            .iter()
            .find(|m| &m.mark == kind)
            .ok_or(Refusal(name!("unknown-mark")))?;
        let roles = Self::assigned(state);
        let seat = command
            .args
            .get(&name!("seat"))
            .and_then(Value::as_seat)
            .filter(|s| {
                knowledge::matches(&rule.on, roles.get(s).and_then(|r| self.config.role(r)))
            })
            .ok_or(Refusal(name!("bad-seat")))?;
        let mut chosen = state
            .truth
            .get(Subject::Game, &CHOSEN_MARKS)
            .and_then(Value::as_map)
            .cloned()
            .unwrap_or_default();
        chosen.insert(kind.clone(), Value::Seat(seat));
        Ok(vec![Event::TruthSet {
            subject: Subject::Game,
            fact: CHOSEN_MARKS,
            value: Value::Map(chosen),
        }])
    }

    /// Picks which count change a role in play applies. See the `adjust` command.
    fn adjust(&self, state: &GameState, command: &Command) -> Result<Vec<Event>, Refusal> {
        let role = command
            .args
            .get(&name!("role"))
            .and_then(Value::as_name)
            .map(|n| RoleId(n.clone()))
            .filter(|r| Self::assigned(state).values().any(|a| a == r))
            .ok_or(Refusal(name!("role-not-in-play")))?;
        let def = self
            .config
            .role(&role)
            .filter(|d| d.needs_a_pick())
            .ok_or(Refusal(name!("nothing-to-pick")))?;
        let option = command
            .args
            .get(&name!("option"))
            .and_then(screen::option_index)
            .filter(|i| *i < def.adjusts.len())
            .ok_or(Refusal(name!("bad-option")))?;
        let mut picks = Self::picks(state);
        picks.insert(role.clone(), option);
        let data = BTreeMap::from([
            (name!("role"), Value::Name(role.0.clone())),
            (
                name!("option"),
                Value::Int(i64::try_from(option).unwrap_or(i64::MAX)),
            ),
        ]);
        Ok(vec![
            Self::set_picks(&picks),
            Self::module_event(ADJUSTMENT_PICKED, Value::Map(data), Visibility::TruthOnly),
        ])
    }
}
