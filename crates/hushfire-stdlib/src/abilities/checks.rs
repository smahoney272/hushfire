//! Checking, as a pack compiles, that its plan gives its abilities what they need.

use std::collections::BTreeSet;

use hushfire_engine::id::Name;
use hushfire_engine::language::ast::{Ability, Chooser, Pick, PromptKind, Set, Trigger, Until};
use hushfire_engine::language::events;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::survey::{Needs, needs};
use hushfire_engine::plan::PhasePlan;

use crate::bluffs;
use crate::cards;
use crate::choices;
use crate::cues;
use crate::day::{actions, end_check, trial, vote};
use crate::missions::{proposals, tracks};
use crate::{last_shot, night, polls, scores};

/// The choices an ability asks someone for.
pub(super) fn choices(needs: &Needs) -> Vec<Pick> {
    let asks = |pick: &&Pick| pick.by != Chooser::Rand;
    needs.picks.iter().filter(asks).cloned().collect()
}

/// Why a judged ability can't be used where the Narrator's choices use their defaults.
pub(crate) fn narrator_needed(id: &Name) -> String {
    format!("{id} is carried out by the Narrator, so it needs narrator-choices: ask")
}

/// Checks that these abilities ask their holder for one choice at most between them, and ask
/// nobody but the holder, other seats one at a time (ADR 0039), and the Narrator: never a team,
/// or every member of a set. Returns whether the holder is asked.
///
/// # Errors
///
/// Says which ability asks for more.
pub(crate) fn check_turn<'r>(
    rules: &Rules,
    abilities: impl IntoIterator<Item = &'r Ability>,
) -> Result<bool, String> {
    let mut asking: Option<&Name> = None;
    for ability in abilities {
        let id = &ability.id;
        let mut asks = false;
        for version in rules.versions(id) {
            let picks = choices(&needs(&version));
            let mut holder = 0;
            for pick in &picks {
                match pick.by {
                    Chooser::Me => holder += 1,
                    Chooser::Fac | Chooser::Seat(_) => {}
                    _ => {
                        return Err(format!(
                            "{id} asks someone other than its holder or the Narrator"
                        ));
                    }
                }
            }
            if holder > 1 {
                return Err(format!("{id} asks its holder more than once"));
            }
            asks |= holder > 0;
        }
        if asks && let Some(other) = asking.replace(id) {
            return Err(format!("{other} and {id} both ask for a choice"));
        }
    }
    Ok(asking.is_some())
}

/// Checks that these abilities ask no player but their holder, whichever overrides apply.
///
/// # Errors
///
/// Says which ability asks another.
pub(crate) fn check_asks_no_other<'r>(
    rules: &Rules,
    abilities: impl IntoIterator<Item = &'r Ability>,
) -> Result<(), String> {
    for ability in abilities {
        let id = &ability.id;
        let versions = rules.versions(id);
        let picks = versions.iter().flat_map(|version| choices(&needs(version)));
        if picks
            .into_iter()
            .any(|pick| matches!(pick.by, Chooser::Seat(_)))
        {
            return Err(format!(
                "{id} asks another player, which a night with a timer can't wait for"
            ));
        }
    }
    Ok(())
}

/// Checks that a turn's one prompt, for one seat, is all these abilities need, whichever overrides
/// apply. Returns whether they need it.
///
/// # Errors
///
/// Says which ability asks for more.
pub(crate) fn check_one_seat<'r>(
    rules: &Rules,
    abilities: impl IntoIterator<Item = &'r Ability>,
) -> Result<bool, String> {
    let mut asking: Option<&Name> = None;
    for ability in abilities {
        let id = &ability.id;
        let mut asks = false;
        for version in rules.versions(id) {
            let picks = choices(&needs(&version));
            asks |= !picks.is_empty();
            if picks.len() > 1 {
                return Err(format!("{id} asks for more than one choice"));
            }
            if !picks.iter().all(is_one_seat) {
                return Err(format!(
                    "{id} asks for something other than one seat, chosen by its holder"
                ));
            }
        }
        if asks && let Some(other) = asking.replace(id) {
            return Err(format!("{other} and {id} both ask for a choice"));
        }
    }
    Ok(asking.is_some())
}

pub(crate) fn is_one_seat(pick: &Pick) -> bool {
    pick.by == Chooser::Me
        && pick.n == 1
        && pick.kind == PromptKind::Pick
        && holds_seats(&pick.from)
}

/// Whether a set can only hold seats, as far as its shape says.
fn holds_seats(set: &Set) -> bool {
    match set {
        Set::Players(_) | Set::Ring { .. } => true,
        Set::Where(set, _) | Set::Minus(set, _) | Set::Take { set, .. } => holds_seats(set),
        Set::Union(sets) => sets.iter().all(holds_seats),
        Set::Inter(sets) => sets.iter().any(holds_seats),
        _ => false,
    }
}

/// Every ability the plan's modules can't play as written, with what's wrong. A pack with any
/// doesn't compile.
///
/// Each module's own settings check covers the abilities it gives turns to. This covers the rest:
/// abilities that would never run, and parts of the language no standard module supports yet.
#[must_use]
pub fn problems(plan: &PhasePlan, rules: &Rules) -> Vec<(Name, String)> {
    let turns = turns(plan, rules);
    let surveys: Vec<(&Ability, Needs)> = rules
        .abilities()
        .flat_map(|ability| {
            let versions = rules.versions(&ability.id);
            versions.into_iter().map(move |v| (ability, needs(&v)))
        })
        .collect();
    let used: BTreeSet<&Name> = surveys.iter().flat_map(|(_, n)| &n.uses).collect();
    let raised = raised(plan);

    let mut found = BTreeSet::new();
    for (ability, needs) in &surveys {
        let id = &ability.id;
        let mut wrong = |problem: String| {
            found.insert((id.clone(), problem));
        };
        match &ability.trigger {
            Trigger::Act { .. } | Trigger::Phase { .. }
                if !turns.contains(id) && !used.contains(id) =>
            {
                wrong("no phase gives anyone a turn with it".to_owned());
            }
            Trigger::Event { event, .. }
                if !events::is_core(event)
                    && !rules.decls().events.contains_key(event)
                    && !raised.heard.contains(event) =>
            {
                wrong(format!("nothing raises {event}"));
            }
            Trigger::Intercept { event, .. }
                if !events::is_core(event)
                    && !rules.decls().events.contains_key(event)
                    && !raised.intercepted.contains(event) =>
            {
                wrong(format!("nothing raises {event}"));
            }
            _ => {}
        }
        // The secret choices tool asks the Narrator for the choices of abilities hearing its
        // results, where its settings say so.
        let heard_from_choices = matches!(&ability.trigger,
            Trigger::Event { event, .. } if choices::RESULTS.contains(event));
        let asked = |pick: &Pick| {
            !(pick.by == Chooser::Fac && heard_from_choices && raised.choices_ask_narrator)
        };
        if !turns.contains(id) && choices(needs).iter().any(asked) {
            wrong("it asks for a choice outside a turn".to_owned());
        }
        let next = needs.ends.iter().any(|end| matches!(end, Until::Next(_)));
        let parts = [
            (needs.later, "after"),
            (needs.calls, "call"),
            (needs.wins && !raised.results, "win"),
            (next, "until: next"),
        ];
        for (_, part) in parts.iter().filter(|(present, _)| *present) {
            wrong(format!("no module runs `{part}` yet"));
        }
    }
    found.into_iter().collect()
}

/// The events the plan's modules let abilities hear, and those they let intercepts change.
#[derive(Debug, Default)]
pub(super) struct Raised {
    pub(super) heard: BTreeSet<Name>,
    intercepted: BTreeSet<Name>,
    /// Whether an end check honours the `win` step's results.
    results: bool,
    /// Whether the secret choices tool asks the Narrator for abilities' choices in some phase.
    choices_ask_narrator: bool,
}

fn raised(plan: &PhasePlan) -> Raised {
    let mut raised = Raised::default();
    let uses = |module| {
        plan.phases
            .iter()
            .any(|phase| phase.modules.iter().any(|used| used.module == module))
    };
    if uses(vote::VOTE) {
        raised.heard.extend(vote::HEARD);
        raised.intercepted.extend(vote::INTERCEPTED);
    }
    if uses(trial::TRIAL) {
        raised.heard.extend(trial::HEARD);
    }
    if uses(cues::CUES) {
        raised.heard.extend(cues::HEARD);
    }
    if uses(polls::POLLS) {
        raised.heard.extend(polls::HEARD);
    }
    if uses(scores::SCORES) {
        raised.heard.extend(scores::HEARD);
    }
    if uses(choices::CHOICES) {
        raised.heard.extend(choices::RESULTS);
    }
    if uses(tracks::TRACKS_MODULE) {
        raised.heard.insert(tracks::TRACK_REACHED);
    }
    if uses(proposals::PROPOSALS) {
        raised.heard.extend(proposals::HEARD);
    }
    if uses(cards::CARDS) {
        raised.heard.insert(cards::CARD_PLAYED);
    }
    if uses(bluffs::BLUFFS) {
        raised.heard.extend(bluffs::HEARD);
    }
    raised.choices_ask_narrator = plan.phases.iter().any(|phase| {
        phase.modules.iter().any(|used| {
            used.module == choices::CHOICES && choices::asks_narrator(&used.settings) == Ok(true)
        })
    });
    if uses(end_check::END_CHECK) {
        raised.intercepted.insert(end_check::TEAM_WON);
        raised.results = true;
    }
    raised
}

/// Every ability some module in the plan gives a turn.
fn turns(plan: &PhasePlan, rules: &Rules) -> BTreeSet<Name> {
    let mut turns = BTreeSet::new();
    for phase in &plan.phases {
        for used in &phase.modules {
            if used.module == night::MODULE {
                turns.extend(night::turns(rules, &phase.id, &used.settings));
            } else if used.module == last_shot::LAST_SHOT_MODULE {
                turns.extend(last_shot::turn(&used.settings));
            } else if used.module == actions::DAY_ACTIONS {
                turns.extend(actions::turns(&used.settings));
            }
        }
    }
    turns
}
