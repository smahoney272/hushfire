//! Which abilities of a setup can have more than one answer to choose from, and who chooses
//! before a Narrator changes it ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)).

use std::collections::BTreeSet;

use hushfire_engine::deciding::{Decider, Decision};
use hushfire_engine::id::Name;
use hushfire_engine::language::information::Policy;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::MALFUNCTION;
use hushfire_engine::language::survey::{Answers, answers, makes_others_fail};
use hushfire_engine::name;
use hushfire_engine::plan::PhasePlan;
use hushfire_engine::timing::Layer;
use hushfire_engine::value::Value;
use hushfire_schema::pack::{CompiledPack, Setup};
use hushfire_stdlib::narrators::NARRATORS;
use hushfire_stdlib::setup::config::SetupConfig;

/// Who decides each open answer in a game with a Narrator, played to `plan`. Empty where nothing
/// anyone is told can be false.
pub(crate) fn decisions(
    pack: &CompiledPack,
    (setup, settings): (&Setup, &SetupConfig),
    rules: &Rules,
    in_play: &BTreeSet<Name>,
    plan: &PhasePlan,
) -> Vec<Decision> {
    let can_fail = can_fail(settings, rules, in_play, plan);
    let asks = asks(plan);
    let open = in_play.iter().filter(|ability| {
        let versions = rules.versions(ability);
        let answers = versions.iter().map(answers).max();
        match answers.unwrap_or_default() {
            Answers::True => false,
            Answers::OpenWhileFailing => can_fail,
            Answers::Open => true,
        }
    });
    let mut decisions: Vec<Decision> = open
        .map(|ability| {
            let suited = rules.policies_for(ability);
            let policies = suited.iter().copied().map(Decider::from);
            let (by, from) = if asks {
                let from = if self::asks(&pack.plan) {
                    Layer::Pack
                } else {
                    Layer::Setup
                };
                (Decider::Narrator, from)
            } else {
                let by = rules.policy_for(ability);
                (by.into(), policy_from(setup, ability, by))
            };
            let holders = setup.roles.iter().chain(&setup.drop_ins);
            let holders = holders.filter(|role| {
                let role = pack.roles.get(*role);
                role.is_some_and(|role| role.abilities.contains(ability))
            });
            Decision {
                ability: ability.clone(),
                roles: holders.map(|role| role.0.clone()).collect(),
                by,
                from,
                choices: asks
                    .then_some(Decider::Narrator)
                    .into_iter()
                    .chain(policies)
                    .collect(),
            }
        })
        .collect();
    // In the setup's order, so one role's abilities are together. The game's own come last.
    let place = |decision: &Decision| {
        let mut dealt = setup.roles.iter().chain(&setup.drop_ins);
        let place = dealt.position(|role| decision.roles.contains(&role.0));
        (place.is_none(), place)
    };
    decisions.sort_by_key(place);
    decisions
}

/// Which layer a policy comes from: the setup if it names this one, and otherwise the pack.
fn policy_from(setup: &Setup, ability: &Name, by: Policy) -> Layer {
    let own = setup.information.abilities.get(ability).copied();
    let named = own.or_else(|| {
        let all = setup.information.policy;
        (all != Policy::default()).then_some(all)
    });
    if named == Some(by) {
        Layer::Setup
    } else {
        Layer::Pack
    }
}

/// Whether anything in a setup's games can make what an ability learns false.
fn can_fail(
    settings: &SetupConfig,
    rules: &Rules,
    in_play: &BTreeSet<Name>,
    plan: &PhasePlan,
) -> bool {
    let mut versions = in_play.iter().flat_map(|ability| rules.versions(ability));
    let mut modules = plan.phases.iter().flat_map(|phase| &phase.modules);
    versions.any(|ability| makes_others_fail(&ability))
        || !settings.believes.is_empty()
        || settings.marks.iter().any(|mark| mark.mark == MALFUNCTION)
        || modules.any(|used| {
            // Packs can list the rule for every setup, and turn it on in some.
            let off = used.settings.get(&name!("in-play")) == Some(&Value::Bool(false));
            used.module == NARRATORS && !off
        })
}

/// Whether a game played to this plan asks the Narrator to choose what abilities tell.
fn asks(plan: &PhasePlan) -> bool {
    let mut modules = plan.phases.iter().flat_map(|phase| &phase.modules);
    modules.any(|used| {
        used.settings.get(&name!("narrator-choices")) == Some(&Value::Name(name!("ask")))
    })
}
