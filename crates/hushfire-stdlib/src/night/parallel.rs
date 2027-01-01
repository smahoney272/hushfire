//! Which of a night's steps can choose at the same time
//! ([ADR 0078](../../../../docs/adr/0078-choosing-at-the-same-time.md)).
//!
//! Two slots can be one if nothing the first does could change who wakes in the second, what
//! they're asked, or what they know as they choose. The steps still resolve one after another, in
//! the pack's order, so the night comes out the same. It's worked out from the pack and the
//! settings alone, never from the game, so it tells nobody anything.

use std::collections::BTreeSet;

use hushfire_engine::id::PhaseId;
use hushfire_engine::language::ast::{Edge, Trigger};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::survey::{Reach, asks_alike, grants, reach};

use super::order::role_turns;
use super::schedule::Slot;
use super::settings::{KilledEarlier, NightSettings, Release};

/// The steps that can share a slot with others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Parallel {
    /// Those that change nothing for whoever chooses after them.
    settle: BTreeSet<usize>,
    /// Those whose choice is the same whatever the steps before did.
    alike: BTreeSet<usize>,
}

impl Parallel {
    /// Works it out for a pack's abilities. None can without them.
    pub(super) fn of(rules: Option<&Rules>, settings: &NightSettings, phase: &PhaseId) -> Self {
        let Some(rules) = rules else {
            return Self::default();
        };
        // Any ability that reacts could be set off by any step, and one that hands out copies
        // could give a seat two turns.
        let mut reactions = Reach::default();
        for ability in rules.abilities() {
            let id = &ability.id;
            for version in rules.versions(id) {
                let does = reach(&version);
                if reacts(&version.trigger) {
                    reactions.kills |= does.kills;
                    reactions.shifts |= does.shifts;
                }
                reactions.shifts |= grants(&version);
            }
        }
        if reactions.shifts {
            return Self::default();
        }
        let mut found = Self::default();
        for (index, step) in settings.steps.iter().enumerate() {
            let turns: Vec<_> = role_turns(rules, &step.role, phase)
                .flat_map(|ability| rules.versions(&ability.id))
                .collect();
            let does: Vec<Reach> = turns.iter().map(reach).collect();
            // A death told as the slot closes would leave its seat out of the next.
            let kills = reactions.kills || does.iter().any(|d| d.kills);
            if !does.iter().any(|d| d.shifts) && (!kills || step.release == Release::Dawn) {
                found.settle.insert(index);
            }
            if step.killed_earlier == KilledEarlier::Acts && turns.iter().all(asks_alike) {
                found.alike.insert(index);
            }
        }
        found
    }

    /// Makes one slot of each run of slots whose steps can choose at the same time.
    pub(super) fn join(&self, settings: &NightSettings, slots: Vec<Slot>) -> Vec<Slot> {
        let mut joined: Vec<Slot> = Vec::new();
        for slot in slots {
            if let (Some(Slot::Steps(before)), Slot::Steps(next)) = (joined.last_mut(), &slot)
                && self.can_join(settings, before, next)
            {
                before.extend(next);
            } else {
                joined.push(slot);
            }
        }
        joined
    }

    fn can_join(&self, settings: &NightSettings, before: &[usize], next: &[usize]) -> bool {
        // Tiers count within a slot, so a lower one in the later slot would now go first.
        let tier = |step: &usize| settings.steps.get(*step).map(|s| s.priority);
        before.iter().all(|step| self.settle.contains(step))
            && next.iter().all(|step| self.alike.contains(step))
            && before.iter().map(tier).max() <= next.iter().map(tier).min()
    }
}

/// Whether an ability runs because of something that happened, rather than in a turn or at a fixed
/// time.
fn reacts(trigger: &Trigger) -> bool {
    match trigger {
        Trigger::Event { .. } | Trigger::When { .. } | Trigger::Intercept { .. } => true,
        Trigger::Phase { edge, .. } => matches!(edge, Edge::Step(_)),
        Trigger::Act { .. } | Trigger::Static { .. } => false,
    }
}
