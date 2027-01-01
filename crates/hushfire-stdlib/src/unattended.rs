//! Whether a plan can be played without a Narrator, for the pack compiler
//! ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).
//!
//! Nobody is there to move such a game on or to make a choice the rules leave open. So every
//! phase needs a way out that's sure to come, and no ability may need someone's judgement.

use std::collections::BTreeSet;

use hushfire_engine::id::{ModuleId, Name};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::plan::{Phase, PhasePlan, Trigger};

use crate::day::clock::{ClockSettings, DAY_CLOCK};

/// Why this plan can't be played without a Narrator, with these abilities in play. Empty if it
/// can.
#[must_use]
pub fn problems(
    plan: &PhasePlan,
    modules: &[&dyn Module],
    rules: &Rules,
    in_play: &BTreeSet<Name>,
) -> Vec<String> {
    let needs = &rules.report().needs_facilitator;
    let judged = needs
        .iter()
        .filter(|id| in_play.contains(*id))
        .map(|id| format!("the ability `{id}` needs a Narrator's judgement"));
    let phases = plan.phases.iter().filter_map(|p| stuck(p, modules));
    judged.chain(phases).collect()
}

/// Why a game could stay in this phase for ever, or need a Narrator in it.
fn stuck(phase: &Phase, modules: &[&dyn Module]) -> Option<String> {
    let id = &phase.id;
    let module = |id: &ModuleId| modules.iter().find(|m| m.id() == *id);
    let runs: Vec<(&ModuleId, Unattended)> = phase
        .modules
        .iter()
        .filter_map(|used| {
            Some((
                &used.module,
                module(&used.module)?.unattended(&used.settings),
            ))
        })
        .collect();
    let needed = runs.iter().find_map(|(_, how)| match how {
        Unattended::NeedsNarrator(why) => Some(why),
        _ => None,
    });
    if let Some(why) = needed {
        return Some(format!("in `{id}`, {why}"));
    }

    let leaves = |by: &ModuleId, event: &Name| {
        phase.exits.iter().any(
            |exit| matches!(&exit.when, Trigger::Event { module, name } if module == by && name == event),
        )
    };
    let ends = runs.iter().any(|(by, how)| match how {
        Unattended::Ends(events) => events.iter().all(|event| leaves(by, event)),
        _ => false,
    });
    (!ends && !timed(phase)).then(|| {
        format!(
            "nothing is sure to end `{id}`: give it a deadline to leave on, or a module in it a \
             timer (`seconds`) and an exit for each way that module can end"
        )
    })
}

/// Whether the phase leaves on a deadline its day clock sets.
fn timed(phase: &Phase) -> bool {
    let mut set = phase
        .modules
        .iter()
        .filter(|used| used.module == DAY_CLOCK)
        .filter_map(|used| ClockSettings::parse(&used.settings).ok()?.deadline);
    set.any(|(deadline, _)| {
        let mut exits = phase.exits.iter();
        exits.any(|exit| matches!(&exit.when, Trigger::Deadline(on) if *on == deadline))
    })
}
