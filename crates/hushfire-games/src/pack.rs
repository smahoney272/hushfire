//! Building a game from a compiled pack.
//!
//! Everything comes from the pack: the phase plan, the setup and the roles' abilities, which the
//! [`NightOrder`], [`DayActions`] and [`LastShot`] run.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::engine::{Game, GameError};
use hushfire_engine::id::{ModuleId, Name, SeatId};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::plan::{ModuleUse, PhasePlan, PlanError};
use hushfire_engine::value::Value;
use hushfire_schema::changes::SetupChanges;
use hushfire_schema::compile::{Catalogue, Limits, Output, compile};
use hushfire_schema::diagnostic::{Diagnostic, Diagnostics, Problem};
use hushfire_schema::modifier::{Played, Wish};
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::{CompiledPack, Setup, SetupId};
use hushfire_stdlib::abilities;
use hushfire_stdlib::bluffs::{self, Bluffs};
use hushfire_stdlib::cards::{self, Cards};
use hushfire_stdlib::channels;
use hushfire_stdlib::choices::{CHOICES, Choices};
use hushfire_stdlib::cues::Cues;
use hushfire_stdlib::day::actions::DayActions;
use hushfire_stdlib::day::clock::DayClock;
use hushfire_stdlib::day::end_check::EndCheck;
use hushfire_stdlib::day::ready::Ready;
use hushfire_stdlib::day::trial::Trial;
use hushfire_stdlib::day::vote::Vote;
use hushfire_stdlib::last_shot::LastShot;
use hushfire_stdlib::missions;
use hushfire_stdlib::missions::contributions::Contributions;
use hushfire_stdlib::missions::leader::Leader;
use hushfire_stdlib::missions::proposals::Proposals;
use hushfire_stdlib::missions::tracks::Tracks;
use hushfire_stdlib::narrators::Narrators;
use hushfire_stdlib::night::NightOrder;
use hushfire_stdlib::notes::{NOTES, Notes};
use hushfire_stdlib::polls::Polls;
use hushfire_stdlib::records::claims::{CLAIMS, Claims};
use hushfire_stdlib::records::madness::{MADNESS, Madness};
use hushfire_stdlib::records::secret_word::{SECRET_WORD, SecretWord};
use hushfire_stdlib::records::statements::{STATEMENTS, Statements};
use hushfire_stdlib::scores::{self, Scores};
use hushfire_stdlib::setup::config::{Category, CountTable, RoleDef, RoleId, SetupConfig, Team};
use hushfire_stdlib::setup::deal::{Leanings, Unwished};
use hushfire_stdlib::setup::{SetupModule, Shape};
use hushfire_stdlib::states;
use hushfire_stdlib::unattended;
use hushfire_stdlib::wills;
use thiserror::Error;

use crate::changes::change;
use crate::deciding::decisions;

/// Why a game couldn't be built.
#[derive(Debug, Error)]
pub enum BuildError {
    /// The pack doesn't compile.
    #[error("the pack doesn't compile:\n{0}")]
    Pack(Diagnostics),
    /// The pack's abilities don't work. A pack the compiler wrote never gives this.
    #[error("the pack's abilities are wrong: {0}")]
    Rules(String),
    /// The setup's settings aren't what the setup module needs.
    #[error("setup {0}: {1}")]
    Setup(String, String),
    /// The setup's games always have a Narrator, or never have one.
    #[error("setup {0} can't be played that way: its games need a Narrator, or never have one")]
    RunBy(String),
    /// The setup's games can't have these modifiers, or not together.
    #[error("setup {0} can't be played with those modifiers")]
    Modifiers(String),
    /// The setup can't be dealt with those changes.
    #[error("setup {0} can't be changed that way: {1}")]
    Changes(String, String),
    /// A wish is for a seat that isn't at the table, or about a team that isn't in the setup.
    #[error("setup {0} can't be dealt with those wishes")]
    Wishes(String),
    /// The pack has scripts, and this build has nothing to run them with, as on a phone.
    #[error("the game has scripts, which only a server can run")]
    Scripts,
    /// The engine refused the game.
    #[error(transparent)]
    Game(#[from] GameError),
}

/// Every standard module but setup, whose configuration comes from the pack.
fn modules(rules: &Arc<Rules>) -> Vec<Box<dyn Module>> {
    vec![
        Box::new(NightOrder::with_rules(Arc::clone(rules))),
        Box::new(LastShot::with_rules(Arc::clone(rules))),
        Box::new(DayActions::with_rules(Arc::clone(rules))),
        Box::new(EndCheck::with_rules(Arc::clone(rules))),
        Box::new(DayClock),
        Box::new(Ready),
        Box::new(Vote::with_rules(Arc::clone(rules))),
        Box::new(Notes),
        Box::new(Claims),
        Box::new(Madness),
        Box::new(Statements),
        Box::new(SecretWord),
        Box::new(Choices::with_rules(Arc::clone(rules))),
        Box::new(Narrators),
        Box::new(Leader),
        Box::new(Proposals::with_rules(Arc::clone(rules))),
        Box::new(Contributions),
        Box::new(Tracks::with_rules(Arc::clone(rules))),
        Box::new(Bluffs::with_rules(Arc::clone(rules))),
        Box::new(Cards::with_rules(Arc::clone(rules))),
        Box::new(Trial::with_rules(Arc::clone(rules))),
        Box::new(Scores::with_rules(Arc::clone(rules))),
        Box::new(Polls::with_rules(Arc::clone(rules))),
        Box::new(Cues::with_rules(Arc::clone(rules))),
    ]
}

/// Compiles a pack's files, by path within the pack, against the standard modules.
///
/// # Errors
///
/// Returns the compiler's diagnostics if the pack doesn't compile.
pub fn compile_files(files: &BTreeMap<String, Vec<u8>>) -> Result<Output, Diagnostics> {
    // The setup module's events don't depend on its configuration.
    let setup = SetupModule::new(empty_setup()).map_err(|_| Diagnostics::default())?;
    // These check settings on their own. `check_play` checks them again with the pack's abilities.
    let available: [&dyn Module; 25] = [
        &NightOrder::new(),
        &LastShot::default(),
        &DayActions::default(),
        &EndCheck::default(),
        &DayClock,
        &Ready,
        &Vote::default(),
        &Notes,
        &Claims,
        &Madness,
        &Statements,
        &SecretWord,
        &Choices::default(),
        &Narrators,
        &Leader,
        &Proposals::default(),
        &Contributions,
        &Tracks::default(),
        &Bluffs::default(),
        &Cards::default(),
        &Trial::default(),
        &Scores::default(),
        &Polls::default(),
        &Cues::default(),
        &setup,
    ];
    let output = compile(
        files,
        &Catalogue {
            modules: &available,
            packs: &[],
        },
        &Limits::default(),
    )?;
    let pack = &output.compiled.pack;
    let mut wrong = check_play(pack, files);
    let setups = pack
        .setups
        .keys()
        .filter_map(|id| {
            Some((
                id.as_str(),
                setup_config(pack, id.as_str()).and_then(dealer).err()?,
            ))
        })
        .map(|(id, problem)| {
            let path = file(files, &format!("setups/{id}."));
            Diagnostic::error(path, None, Problem::SetupSettings(problem))
        });
    wrong.extend(setups);
    if wrong.is_empty() {
        Ok(output)
    } else {
        Err(Diagnostics(wrong))
    }
}

/// The file whose path starts with this, if there is one.
fn file<'f>(files: &'f BTreeMap<String, Vec<u8>>, start: &str) -> &'f str {
    let path = files.keys().find(|path| path.starts_with(start));
    path.map_or("", String::as_str)
}

/// Checks that the modules can run the pack's abilities as the plans its setups play use them.
/// An ability is wrong only if no setup's plan can play it.
fn check_play(pack: &CompiledPack, files: &BTreeMap<String, Vec<u8>>) -> Vec<Diagnostic> {
    let rules = match pack.rules() {
        Ok(rules) => Arc::new(rules),
        Err(errors) => {
            let error = |e| Diagnostic::error("", None, Problem::Ability(e));
            return errors.into_iter().map(error).collect();
        }
    };
    // Any setup's dealer takes the same settings and ends the same way, so an empty one stands in.
    let mut modules = modules(&rules);
    if let Ok(setup) = SetupModule::new(empty_setup()) {
        modules.push(Box::new(setup));
    }
    let modules: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    let mut wrong: Vec<Diagnostic> = Vec::new();
    // The plans the setups play, with the Narrator's tools as games have them. The pack's own
    // stands in for a pack without setups.
    let mut plans: Vec<PhasePlan> = Vec::new();
    for (id, setup) in &pack.setups {
        if !pack
            .narrator_for(id)
            .is_some_and(|n| n.allows(RunBy::Narrator))
        {
            continue;
        }
        let plan = with_tools(&setup.plan.applied_to(&pack.plan));
        if !plans.contains(&plan) {
            plans.push(plan);
        }
    }
    for (id, setup) in &pack.setups {
        if !pack
            .narrator_for(id)
            .is_some_and(|n| n.allows(RunBy::Rules))
        {
            continue;
        }
        let Some(plan) = pack.plan_played(id, &RunBy::Rules.into()) else {
            continue;
        };
        let plan = without_narrator(&plan, &modules);
        let in_play = in_play(pack, setup);
        let found = unattended::problems(&plan, &modules, &rules, &in_play);
        wrong.extend(found.into_iter().map(|problem| {
            let setup = id.clone();
            let path = file(files, &format!("setups/{id}."));
            Diagnostic::error(path, None, Problem::NeedsNarrator { setup, problem })
        }));
        if !plans.contains(&plan) {
            plans.push(plan);
        }
    }
    if plans.is_empty() {
        plans.push(with_tools(&pack.plan));
    }
    let settings: BTreeSet<PlanError> = plans
        .iter()
        .flat_map(|plan| {
            let wrong = plan.check_settings(&modules).err().unwrap_or_default();
            let is_team = |name: &Name| pack.teams.iter().any(|id| id.0 == *name);
            let is_role = |name: &Name| pack.roles.keys().any(|id| id.0 == *name);
            wrong
                .into_iter()
                .chain(missions::problems(plan, &modules))
                .chain(bluffs::problems(plan, is_role))
                .chain(cards::problems(plan, is_team))
                .chain(scores::problems(plan, &modules, is_team))
        })
        .collect();
    wrong.extend(check_modifiers(pack, (&modules, &rules), &settings, files));
    wrong.extend(
        settings
            .into_iter()
            .map(|error| Diagnostic::error(file(files, "pack."), None, Problem::Plan(error))),
    );
    let mut unplayable: Option<BTreeSet<(Name, String)>> = None;
    for plan in &plans {
        let found: BTreeSet<_> = abilities::problems(plan, &rules).into_iter().collect();
        unplayable = Some(match unplayable {
            None => found,
            Some(before) => before.intersection(&found).cloned().collect(),
        });
    }
    for (ability, problem) in unplayable.unwrap_or_default() {
        let holder = pack
            .roles
            .iter()
            .find(|(_, role)| role.abilities.contains(&ability));
        let start = holder.map_or("rules/".to_owned(), |(id, _)| format!("roles/{id}."));
        let problem = Problem::AbilityNotPlayable { ability, problem };
        wrong.push(Diagnostic::error(file(files, &start), None, problem));
    }
    wrong.extend(check_channels(pack, &rules, &plans, files));
    wrong
}

/// Every ability that can be in a setup's games.
fn in_play(pack: &CompiledPack, setup: &Setup) -> BTreeSet<Name> {
    let dealt = setup.roles.iter().chain(&setup.drop_ins);
    let held = dealt
        .filter_map(|role| pack.roles.get(role))
        .flat_map(|role| &role.abilities);
    held.chain(&pack.rules.game_abilities).cloned().collect()
}

/// Checks each modifier with every setup it's for, alone and with each other one: the modules take
/// its settings, and it leaves something to end every phase of a game without a Narrator. `known`
/// is what's wrong without any.
fn check_modifiers(
    pack: &CompiledPack,
    (modules, rules): (&[&dyn Module], &Rules),
    known: &BTreeSet<PlanError>,
    files: &BTreeMap<String, Vec<u8>>,
) -> Vec<Diagnostic> {
    let mut wrong = BTreeMap::new();
    for (id, setup) in &pack.setups {
        let in_play = in_play(pack, setup);
        for by in [RunBy::Narrator, RunBy::Rules] {
            if !pack.narrator_for(id).is_some_and(|n| n.allows(by)) {
                continue;
            }
            for modifiers in choices(pack, id) {
                let blamed = modifiers.last().map(|m| format!("modifiers/{m}."));
                let path = file(files, &blamed.unwrap_or_default());
                let Some(plan) = pack.plan_played(
                    id,
                    &Played {
                        by,
                        modifiers,
                        ..Played::default()
                    },
                ) else {
                    continue;
                };
                let plan = match by {
                    RunBy::Narrator => plan,
                    RunBy::Rules => without_narrator(&plan, modules),
                };
                let settings = plan.check_settings(modules).err().unwrap_or_default();
                let settings = settings.into_iter().filter(|error| !known.contains(error));
                let mut found: Vec<Problem> = settings.map(Problem::Plan).collect();
                if by == RunBy::Rules && found.is_empty() {
                    let stalls = unattended::problems(&plan, modules, rules, &in_play);
                    found.extend(stalls.into_iter().map(|problem| Problem::NeedsNarrator {
                        setup: id.clone(),
                        problem,
                    }));
                }
                // What one breaks alone is found again with each it's played with.
                for problem in found {
                    let first = wrong.entry(problem.to_string());
                    first.or_insert((path, problem));
                }
            }
        }
    }
    let wrong = wrong.into_values();
    wrong
        .map(|(path, problem)| Diagnostic::error(path, None, problem))
        .collect()
}

/// Each modifier a setup's games can have, then each two it can have together. Modifiers played
/// together change different settings, so what holds for every two holds for more.
fn choices(pack: &CompiledPack, setup: &SetupId) -> Vec<BTreeSet<Name>> {
    let known: Vec<&Name> = pack.modifiers_for(setup).map(|(id, _)| id).collect();
    let mut choices = Vec::new();
    for (i, one) in known.iter().enumerate() {
        for other in known.get(i..).unwrap_or_default() {
            let both: BTreeSet<Name> = [one, other].map(|id| (*id).clone()).into();
            if pack.takes(setup, &both) {
                choices.push(both);
            }
        }
    }
    choices.sort_by_key(BTreeSet::len);
    choices
}

/// The messages a pack's own player states need and don't have, and why.
fn unworded_states(
    rules: &Rules,
    words: Option<&BTreeMap<String, String>>,
) -> impl Iterator<Item = (String, String)> {
    let own = rules.decls().states.keys();
    let own = own.filter(|id| !states::WORDED.contains(id));
    let needed = own.flat_map(|id| {
        let why = format!("to say who's in state `{id}`");
        [format!("state-{id}"), format!("announced-state-{id}")].map(|key| (key, why.clone()))
    });
    needed.filter(move |(key, _)| !words.is_some_and(|w| w.contains_key(key)))
}

/// Checks a pack's channels: they name its own roles, teams and phases, and have a name to show.
fn check_channels(
    pack: &CompiledPack,
    rules: &Rules,
    plans: &[PhasePlan],
    files: &BTreeMap<String, Vec<u8>>,
) -> Vec<Diagnostic> {
    let teams = pack.teams.iter().map(|t| t.0.clone()).collect();
    let role_ids = pack.roles.keys().map(|r| r.0.clone()).collect();
    // A phase only one setup adds is a phase of the pack's, so each problem has to be in every plan.
    let found = plans.iter().map(|plan| {
        let mut problems = channels::problems(plan, rules, &teams, &role_ids);
        problems.extend(wills::problems(rules, &teams, &role_ids));
        problems.into_iter().collect::<BTreeSet<_>>()
    });
    let shared = found.reduce(|a, b| a.intersection(&b).cloned().collect());
    let words = pack.text.get(&pack.base_language);
    let unworded = rules.decls().channels.keys().filter(|id| {
        let key = format!("channel-{id}");
        !channels::WORDED.contains(id) && !words.is_some_and(|w| w.contains_key(&key))
    });
    let channels = unworded.map(|id| (format!("channel-{id}"), format!("to name channel `{id}`")));
    let mut wrong: Vec<Diagnostic> = channels
        .chain(unworded_states(rules, words))
        .map(|(id, why)| {
            let path = format!("i18n/{}.", pack.base_language);
            Diagnostic::error(
                file(files, &path),
                None,
                Problem::MissingMessage { id, why },
            )
        })
        .collect();
    wrong.extend(
        shared
            .unwrap_or_default()
            .into_iter()
            .map(|(channel, problem)| {
                let problem = Problem::Channel { channel, problem };
                Diagnostic::error(file(files, "rules/"), None, problem)
            }),
    );
    for (id, setup) in &pack.setups {
        for channel in channels::unswitchable(rules, &setup.channels) {
            let problem = Problem::FixedChannel {
                setup: id.clone(),
                channel: channel.clone(),
            };
            let path = format!("setups/{id}.");
            wrong.push(Diagnostic::error(file(files, &path), None, problem));
        }
    }
    wrong
}

/// The setup module for a configuration.
fn dealer(config: SetupConfig) -> Result<SetupModule, String> {
    SetupModule::new(config).map_err(|errors| {
        let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
        errors.join("; ")
    })
}

/// Builds a game from a compiled pack, for one of its setups and a number of seats.
///
/// # Errors
///
/// Returns a [`BuildError`] if the setup can't be read or the engine refuses the game.
pub fn build(pack: &CompiledPack, setup: &str, seats: u16) -> Result<Game, BuildError> {
    build_played(pack, setup, seats, &Played::default())
}

/// Builds a game from a compiled pack, run by a Narrator or by the rules
/// ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)), with its modifiers
/// ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)) and with what its players would rather be dealt
/// ([ADR 0082](../../../docs/adr/0082-preferences-in-the-deal.md)).
///
/// # Errors
///
/// Returns a [`BuildError`] if the setup can't be read, its games aren't played that way, or the
/// engine refuses the game.
pub fn build_played(
    pack: &CompiledPack,
    setup: &str,
    seats: u16,
    played: &Played,
) -> Result<Game, BuildError> {
    let config = changed_config(pack, setup, &played.changes)?;
    let changed = without(pack, setup, &played.changes);
    let pack = &*changed;
    let dealer = dealer(config.clone()).map_err(|e| BuildError::Setup(setup.to_owned(), e))?;
    let rules = Arc::new(rules_for(pack, setup)?);
    if !rules.scripts().can_run() {
        return Err(BuildError::Scripts);
    }
    let mut modules = modules(&rules);
    // The dealer found the setup, so it's there: its games play its plan.
    let id = pack.setups.keys().find(|id| id.as_str() == setup);
    let allowed = id.and_then(|id| pack.narrator_for(id)).unwrap_or_default();
    if !allowed.allows(played.by) {
        return Err(BuildError::RunBy(setup.to_owned()));
    }
    if !id.is_some_and(|id| pack.takes(id, &played.modifiers)) {
        return Err(BuildError::Modifiers(setup.to_owned()));
    }
    let leanings = id.and_then(|id| leanings(pack, id, seats, played));
    let leanings = leanings.ok_or_else(|| BuildError::Wishes(setup.to_owned()))?;
    modules.push(Box::new(dealer.leaning(leanings)));
    let plan = id
        .and_then(|id| pack.plan_played(id, played))
        .unwrap_or_else(|| pack.plan.clone());
    let plan = match played.by {
        RunBy::Narrator => with_tools(&plan),
        RunBy::Rules => {
            let modules: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
            without_narrator(&plan, &modules)
        }
    };
    let timed = id.map_or_else(BTreeSet::new, |id| pack.timed_by(id, played));
    let found = id.and_then(|id| pack.setups.get(id));
    let decisions = found
        .filter(|_| played.by == RunBy::Narrator)
        .map_or_default(|setup| {
            let in_play = in_play(pack, setup);
            decisions(pack, (setup, &config), &rules, &in_play, &plan)
        });
    let game = Game::new(plan, modules, seats)?
        .with_timers(pack.timers.clone(), timed)
        .with_decisions(decisions);
    Ok(match played.by {
        RunBy::Narrator => game,
        RunBy::Rules => game.with_host(),
    })
}

/// The setup module's configuration for one of a pack's setups, with some changes to it.
///
/// # Errors
///
/// Returns a [`BuildError`] if it can't be read or dealt that way.
pub fn changed_config(
    pack: &CompiledPack,
    setup: &str,
    changes: &SetupChanges,
) -> Result<SetupConfig, BuildError> {
    let config = setup_config(pack, setup).map_err(|e| BuildError::Setup(setup.to_owned(), e))?;
    change(config, changes).map_err(|problems| {
        let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
        BuildError::Changes(setup.to_owned(), problems.join("; "))
    })
}

/// A pack whose setup has only the roles these changes leave it.
fn without<'p>(
    pack: &'p CompiledPack,
    setup: &str,
    changes: &SetupChanges,
) -> Cow<'p, CompiledPack> {
    let mut pack = Cow::Borrowed(pack);
    if !changes.without.is_empty() {
        let setups = &mut pack.to_mut().setups;
        for (_, found) in setups.iter_mut().filter(|(id, _)| id.as_str() == setup) {
            found.roles.retain(|role| !changes.without.contains(role));
        }
    }
    pack
}

/// The roles each player would rather not have, and those on the team they were last on. `None` if
/// either is for a seat that isn't at the table, or about a team that nobody in the setup is on.
fn leanings(pack: &CompiledPack, setup: &SetupId, seats: u16, played: &Played) -> Option<Leanings> {
    let last = played.last_teams.iter().map(|(seat, team)| {
        let avoids = BTreeSet::from([team.clone()]);
        let again = Wish {
            avoids,
            ..Wish::default()
        };
        (*seat, again)
    });
    Some(Leanings {
        unwished: against(pack, setup, seats, &played.wishes)?,
        repeats: against(pack, setup, seats, &last.collect())?,
    })
}

/// The roles in a setup that go against each of these wishes.
fn against(
    pack: &CompiledPack,
    setup: &SetupId,
    seats: u16,
    wishes: &BTreeMap<SeatId, Wish>,
) -> Option<Unwished> {
    let teams = pack.teams_in(setup);
    let wishes = wishes.iter().map(|(seat, wish)| {
        let known = seat.0 < seats && wish.avoids.iter().all(|team| teams.contains(team));
        let roles = pack.unwished(setup, wish).into_iter();
        known.then(|| (*seat, roles.map(|r| RoleId(r.0)).collect()))
    });
    wishes.collect()
}

/// The rules a setup's games run on: the pack's, with what the setup says of information,
/// channels and talking in private.
///
/// # Errors
///
/// Returns [`BuildError::Rules`] if the pack's rules don't compile.
pub fn rules_for(pack: &CompiledPack, setup: &str) -> Result<Rules, BuildError> {
    let rules = pack.rules().map_err(|errors| {
        let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
        BuildError::Rules(errors.join("; "))
    })?;
    let found = pack.setups.iter().find(|(id, _)| id.as_str() == setup);
    let Some((_, setup)) = found else {
        return Ok(rules);
    };
    let rules = rules.with_policies(setup.information.clone());
    let rules = rules.with_channels(setup.channels.clone());
    Ok(rules
        .with_private_talk(setup.private_talk)
        .with_cameras(setup.cameras))
}

/// The labels of the records' prompts, which the Narrator answers only when they choose.
pub use hushfire_stdlib::records::PROMPTS as RECORD_PROMPTS;

/// The labels of the Narrator's prompts for secret choices, answered only when they choose.
pub use hushfire_stdlib::choices::NARRATOR_PROMPTS as CHOICE_PROMPTS;

/// The Narrator's tools, which every game with a Narrator has in every phase (research 08, work item E7).
pub const TOOLS: [ModuleId; 6] = [NOTES, CLAIMS, MADNESS, STATEMENTS, SECRET_WORD, CHOICES];

/// The plan with the Narrator's tools in every phase. A Narrator can
/// record whatever the app can't hear at any time: notes, claims, madness, statement verdicts
/// and a secret word.
fn with_tools(plan: &PhasePlan) -> PhasePlan {
    let mut plan = plan.clone();
    for phase in &mut plan.phases {
        for tool in TOOLS {
            if !phase.modules.iter().any(|used| used.module == tool) {
                phase.modules.push(ModuleUse {
                    module: tool,
                    settings: Value::Unit,
                });
            }
        }
    }
    plan
}

/// The plan as a game without a Narrator plays it: whatever a module's settings would leave to one
/// is settled the way that module says.
fn without_narrator(plan: &PhasePlan, modules: &[&dyn Module]) -> PhasePlan {
    let mut plan = plan.clone();
    for used in plan.phases.iter_mut().flat_map(|phase| &mut phase.modules) {
        let module = modules.iter().find(|m| m.id() == used.module);
        if let Some(settings) = module.and_then(|m| m.without_narrator(&used.settings)) {
            used.settings = settings;
        }
    }
    plan
}

fn empty_setup() -> SetupConfig {
    SetupConfig {
        roles: Vec::new(),
        counts: CountTable::default(),
        constraints: Vec::new(),
        shape: Shape::default(),
        seat_rules: Vec::new(),
        teams_that_know_each_other: BTreeSet::new(),
        knows: Vec::new(),
        bluffs: None,
        believes: BTreeMap::new(),
        marks: Vec::new(),
    }
}

/// A setting as plain JSON, for the parts of the configuration serde reads: names become strings.
fn plain(value: &Value) -> serde_json::Value {
    use serde_json::Value as Json;
    match value {
        // Settings never hold free text, which lives outside the log.
        Value::Unit | Value::Text(_) => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(n) => Json::from(*n),
        Value::Name(name) => Json::String(name.to_string()),
        Value::Seat(seat) => Json::from(seat.0),
        Value::List(items) => Json::Array(items.iter().map(plain).collect()),
        Value::Map(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| (key.to_string(), plain(value)))
                .collect(),
        ),
    }
}

/// Reads one setting with serde, or its default if the setup doesn't set it.
fn read<T: serde::de::DeserializeOwned + Default>(
    settings: &Value,
    key: &str,
) -> Result<T, String> {
    let Some(value) = settings.get(&Name::new(key).map_err(|e| e.to_string())?) else {
        return Ok(T::default());
    };
    serde_json::from_value(plain(value)).map_err(|e| format!("{key}: {e}"))
}

fn names(value: Option<&Value>) -> Vec<Name> {
    value
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_name().cloned())
        .collect()
}

fn whole(value: &Value) -> Result<u16, String> {
    value
        .as_int()
        .and_then(|n| u16::try_from(n).ok())
        .ok_or_else(|| format!("{value:?} isn't a count"))
}

/// Reads the setup module's configuration from a setup in the pack.
///
/// `settings` holds `counts` (a list of `{players, <category>: n, ...}` rows), `max-copies` (role
/// to number, default 1) and `teams-that-know-each-other`. It may also hold `constraints`,
/// `shape`, `seat-rules`, `knows`, `bluffs`, `believes` and `marks`, written as
/// [`SetupConfig`] reads them. Each role's category and the count changes it offers come from its
/// role file.
///
/// # Errors
///
/// Says what's wrong if the pack has no such setup or a setting isn't what's expected.
pub fn setup_config(pack: &CompiledPack, setup: &str) -> Result<SetupConfig, String> {
    let setup = pack
        .setups
        .iter()
        .find(|(id, _)| id.as_str() == setup)
        .map(|(_, s)| s)
        .ok_or("the pack has no such setup")?;
    let settings = &setup.settings;
    let known = [
        name!("counts"),
        name!("max-copies"),
        name!("teams-that-know-each-other"),
        name!("constraints"),
        name!("shape"),
        name!("seat-rules"),
        name!("knows"),
        name!("bluffs"),
        name!("believes"),
        name!("marks"),
    ];
    let unknown = settings
        .as_map()
        .and_then(|map| map.keys().find(|key| !known.contains(key)));
    if let Some(key) = unknown {
        return Err(format!("there's no setting {key}"));
    }
    let max_copies = settings
        .get(&name!("max-copies"))
        .and_then(Value::as_map)
        .cloned()
        .unwrap_or_default();
    let mut roles = Vec::new();
    for id in &setup.roles {
        let role = pack
            .roles
            .get(id)
            .ok_or_else(|| format!("role {} isn't in the pack", id.as_str()))?;
        let adjusts = role
            .adjusts
            .iter()
            .map(|option| {
                let changes = option.iter().map(|(c, n)| (Category(c.0.clone()), *n));
                changes.collect()
            })
            .collect();
        roles.push(RoleDef {
            id: RoleId(id.0.clone()),
            team: Team(role.team.0.clone()),
            category: Category(role.category.0.clone()),
            max_copies: max_copies.get(&id.0).map(whole).transpose()?.unwrap_or(1),
            adjusts,
        });
    }
    let mut counts = BTreeMap::new();
    for row in settings
        .get(&name!("counts"))
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
    {
        let row = row.as_map().ok_or("each row of counts must be a map")?;
        let mut players = None;
        let mut by_category = BTreeMap::new();
        for (key, value) in row {
            if key.as_str() == "players" {
                players = Some(whole(value)?);
            } else {
                by_category.insert(Category(key.clone()), whole(value)?);
            }
        }
        counts.insert(
            players.ok_or("each row of counts needs players")?,
            by_category,
        );
    }
    Ok(SetupConfig {
        roles,
        counts: CountTable(counts),
        teams_that_know_each_other: names(settings.get(&name!("teams-that-know-each-other")))
            .into_iter()
            .map(Team)
            .collect(),
        constraints: read(settings, "constraints")?,
        shape: read(settings, "shape")?,
        seat_rules: read(settings, "seat-rules")?,
        knows: read(settings, "knows")?,
        bluffs: read(settings, "bluffs")?,
        believes: read(settings, "believes")?,
        marks: read(settings, "marks")?,
    })
}
