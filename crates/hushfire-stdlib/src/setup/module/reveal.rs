//! Telling players their roles, what they know and the marks they start with.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{BatchIndex, SeatId};
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::setup::config::RoleId;
use crate::setup::knowledge;
use crate::setup::knowledge::Learned;

use super::{
    BELIEVES, BLUFFS, CATEGORY, REVEALED, ROLE, ROLES_REVEALED, SetupModule, TEAM, look, told,
};

impl SetupModule {
    /// Tells every seat its role and team, and teammates who know each other their team. Then
    /// settles what the setup's knowledge rules tell, the bluffs, beliefs and marks, keeping what
    /// the Narrator picked where it still fits.
    pub(super) fn reveal(
        &self,
        state: &GameState,
        roles: &BTreeMap<SeatId, RoleId>,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let (beliefs, bluffs) = self.settle(state, roles, rng);
        // What each seat is told it holds: its belief, if it has one.
        let shown: BTreeMap<SeatId, RoleId> = roles
            .iter()
            .map(|(seat, role)| (*seat, beliefs.get(seat).unwrap_or(role).clone()))
            .collect();
        for (seat, belief) in &beliefs {
            events.push(Event::TruthSet {
                subject: Subject::Seat(*seat),
                fact: BELIEVES,
                value: Value::Name(belief.0.clone()),
            });
        }
        self.tell_roles(roles, &shown, &mut events);
        self.tell_knowledge(roles, &shown, &mut events);
        self.tell_bluffs(&shown, &bluffs, &mut events);
        self.place_marks(state, roles, rng, &mut events);
        events.push(Self::set_stage(REVEALED));
        events.push(Self::module_event(
            ROLES_REVEALED,
            Value::Unit,
            Visibility::Public,
        ));
        events
    }

    /// Each seat's role as it's shown, its team, and its teammates' team for teams that know each
    /// other. A seat's teammates are found by their real roles.
    fn tell_roles(
        &self,
        roles: &BTreeMap<SeatId, RoleId>,
        shown: &BTreeMap<SeatId, RoleId>,
        events: &mut Vec<Event>,
    ) {
        for (seat, role) in shown {
            events.push(told(*seat, *seat, ROLE, Value::Name(role.0.clone())));
            let Some(def) = self.config.role(role) else {
                continue;
            };
            let team = Value::Name(def.team.0.clone());
            events.push(told(*seat, *seat, TEAM, team.clone()));
            if self.config.teams_that_know_each_other.contains(&def.team) {
                for (other, other_role) in roles {
                    let same_team = self
                        .config
                        .role(other_role)
                        .is_some_and(|d| d.team == def.team);
                    if other != seat && same_team {
                        events.push(told(*seat, *other, TEAM, team.clone()));
                    }
                }
            }
        }
    }

    /// What the setup's `knows` rules tell. A seat learns as the role it's shown; it's learned
    /// about by its real role.
    fn tell_knowledge(
        &self,
        roles: &BTreeMap<SeatId, RoleId>,
        shown: &BTreeMap<SeatId, RoleId>,
        events: &mut Vec<Event>,
    ) {
        let players = u16::try_from(roles.len()).unwrap_or(u16::MAX);
        for rule in &self.config.knows {
            let too_few = rule.players_at_least.is_some_and(|least| players < least);
            let too_many = rule.players_at_most.is_some_and(|most| players > most);
            if too_few || too_many {
                continue;
            }
            for (seat, role) in shown {
                if !knowledge::matches(&rule.who, self.config.role(role)) {
                    continue;
                }
                for (other, other_role) in roles {
                    let Some(def) = self.config.role(other_role) else {
                        continue;
                    };
                    if other == seat || !rule.learns.matches(def) {
                        continue;
                    }
                    let (fact, value) = match rule.fact {
                        Learned::Role => (ROLE, def.id.0.clone()),
                        Learned::Team => (TEAM, def.team.0.clone()),
                        Learned::Category => (CATEGORY, def.category.0.clone()),
                    };
                    events.push(told(*seat, *other, fact, Value::Name(value)));
                }
            }
        }
    }

    /// The bluffs, for the Narrator and for the seats the setup shows them to.
    fn tell_bluffs(
        &self,
        shown: &BTreeMap<SeatId, RoleId>,
        bluffs: &[RoleId],
        events: &mut Vec<Event>,
    ) {
        let Some(rule) = &self.config.bluffs else {
            return;
        };
        let list = Value::List(bluffs.iter().map(|r| Value::Name(r.0.clone())).collect());
        events.push(Event::TruthSet {
            subject: Subject::Game,
            fact: BLUFFS,
            value: list.clone(),
        });
        for (seat, role) in shown {
            if knowledge::matches(&rule.to, self.config.role(role)) {
                events.push(Event::Told {
                    seat: *seat,
                    about: Subject::Game,
                    fact: BLUFFS,
                    look: look(list.clone()),
                });
            }
        }
    }

    /// Places the setup's marks for the roles in play.
    fn place_marks(
        &self,
        state: &GameState,
        roles: &BTreeMap<SeatId, RoleId>,
        rng: &mut DetRng,
        events: &mut Vec<Event>,
    ) {
        let chosen = Self::chosen(state).marks;
        let mut marked = state.clone();
        for (seat, kind, owner) in knowledge::marks(&self.config, roles, &chosen, rng) {
            let event = store::place_marker(&marked, seat, &kind, owner);
            // Later marks on the same seat build on this one.
            if marked.apply(&event, BatchIndex(0)).is_ok() {
                events.push(event);
            }
        }
    }
}
