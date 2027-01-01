//! How dealing looks on screens.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{BatchIndex, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::describe::{self, NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{
    Answer, Args, Choice, Offer, Prompt, PromptKind, Reply, Standing,
};
use hushfire_engine::screen::text::Text;
use hushfire_engine::value::Value;

use super::composition::{self, Picks};
use super::config::{RoleId, SetupConfig};
use super::deal::{self, Leanings, Unwished};
use super::knowledge::{self, Chosen};
use super::module::{
    ALL_SEEN, DEAL_PROBLEMS, ROLE_LIST, ROLE_SEEN, ROLES_REVEALED, SETUP, SETUP_FAILED,
};
use super::problem::Problem;

const SEAT: Name = name!("seat");
const ROLE: Name = name!("role");
const WITH: Name = name!("with");
const OPTION: Name = name!("option");
const MARK: Name = name!("mark");
const ROLES: Name = name!("roles");

/// The option number in an `adjust` command: a number, or `option-<n>` as the board sends it.
pub(super) fn option_index(value: &Value) -> Option<usize> {
    let index = match value {
        Value::Int(i) => *i,
        Value::Name(name) => name.as_str().strip_prefix("option-")?.parse().ok()?,
        _ => return None,
    };
    usize::try_from(index).ok()
}

/// The published role list.
pub(super) fn table(view: &PublicView) -> TableParts {
    let roles = view
        .known
        .iter()
        .rev()
        .find(|k| k.about == Subject::Game && k.fact == ROLE_LIST)
        .and_then(|k| k.value.as_list())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| r.as_name().cloned())
        .collect();
    TableParts {
        roles,
        ..TableParts::default()
    }
}

/// "Got it", once a player has been told their role.
pub(super) fn prompts(view: &SeatView) -> Vec<Offer> {
    let happened =
        |event: &Name| of_module(view.this_phase(), &SETUP).any(|(name, _)| name == event);
    if !happened(&ROLES_REVEALED) || happened(&ROLE_SEEN) || happened(&ALL_SEEN) {
        return Vec::new();
    }
    vec![Offer {
        prompt: Prompt::asked(
            "see-role",
            name!("see-role"),
            PromptKind::Acknowledge,
            Text::new("see-role"),
        ),
        reply: Reply::new(name!("seen"), Args::Fixed(Value::Unit)).for_seat(SEAT, None),
    }]
}

/// Giving out roles, checking the deal and revealing it. Called while the deal is under review.
/// `fixed` has the roles the Narrator gave by hand, which dealing at random keeps.
pub(super) fn review(
    config: &SetupConfig,
    seats: &[SeatId],
    dealt: &BTreeMap<SeatId, RoleId>,
    fixed: &BTreeMap<SeatId, RoleId>,
    picks: &Picks,
    chosen: &Chosen,
) -> NarratorParts {
    let roles: Vec<Choice> = config
        .roles
        .iter()
        .map(|role| Choice {
            id: role.id.0.clone(),
            wording: Text::new(format!("role-{}", role.id.0)),
        })
        .collect();
    let mut offers: Vec<Offer> = seats
        .iter()
        .map(|seat| assign(*seat, dealt.get(seat), roles.clone()))
        .collect();
    let assigned: Vec<SeatId> = seats
        .iter()
        .copied()
        .filter(|s| dealt.contains_key(s))
        .collect();
    let complete = assigned.len() == seats.len();
    offers.extend(adjustments(config, seats, dealt, picks));
    if assigned.len() > 1 {
        offers.push(Offer {
            prompt: Prompt::offered(
                "swap-roles",
                name!("swap-roles"),
                PromptKind::ChooseSeats {
                    choices: assigned,
                    least: 2,
                    most: 2,
                },
                Text::new("swap-roles"),
            ),
            reply: Reply::new(name!("swap"), Args::Pair(SEAT, WITH)),
        });
    }
    let mut warnings = Vec::new();
    // The only way to know whether a deal can be made around the fixed roles is to make one. It's
    // thrown away, so its seed doesn't matter.
    let mut trial = DetRng::for_batch(&Seed::from_u64(0), BatchIndex(0));
    let mut kept = picks.clone();
    kept.retain(|role, _| fixed.values().any(|r| r == role));
    if deal::deal(
        config,
        seats,
        fixed,
        &kept,
        &Leanings::default(),
        &mut trial,
    )
    .is_ok()
    {
        offers.push(button("deal-roles", name!("redeal")));
    } else if !complete {
        warnings.push(Text::new("cannot-deal-around"));
    }
    if complete {
        offers.extend(beliefs(config, dealt, chosen));
        offers.extend(bluffs(config, dealt, chosen));
        offers.extend(marks(config, seats, dealt, chosen));
        offers.push(button("reveal-roles", name!("reveal")));
        // Before every seat has a role, the rules are bound to be broken.
        warnings = deal::problems(config, seats, dealt, picks)
            .iter()
            .map(problem)
            .collect();
    }
    NarratorParts {
        offers,
        warnings,
        ..NarratorParts::default()
    }
}

/// Who has a role they'd rather not, for the Narrator to weigh up.
pub(super) fn unwished(dealt: &BTreeMap<SeatId, RoleId>, unwished: &Unwished) -> Vec<Text> {
    let has = |(seat, roles): (&SeatId, &BTreeSet<RoleId>)| {
        let role = dealt.get(seat).filter(|role| roles.contains(role))?;
        let text = Text::new("unwished-role").with(SEAT, &Value::Seat(*seat));
        Some(text.with(ROLE, &Value::Name(role.0.clone())))
    };
    unwished.iter().filter_map(has).collect()
}

/// For each role in play that offers several count changes, a choice between them. Each option
/// is worded by `adjust-<role>-<n>`, falling back to `adjust-option`, with the counts it gives for
/// this many players beside it, so the board previews the result.
fn adjustments(
    config: &SetupConfig,
    seats: &[SeatId],
    dealt: &BTreeMap<SeatId, RoleId>,
    picks: &Picks,
) -> Vec<Offer> {
    let players = u16::try_from(seats.len()).unwrap_or(u16::MAX);
    let mut in_play: Vec<&RoleId> = dealt.values().collect();
    in_play.sort();
    in_play.dedup();
    let defs: Vec<_> = dealt.values().filter_map(|r| config.role(r)).collect();
    in_play
        .into_iter()
        .filter_map(|id| config.role(id))
        .filter(|def| def.needs_a_pick())
        .map(|def| {
            let choices = (0..def.adjusts.len())
                .map(|i| {
                    let mut trial = picks.clone();
                    trial.insert(def.id.clone(), i);
                    let mut wording = Text::new(format!("adjust-{}-{i}", def.id.0))
                        .or("adjust-option")
                        .with(
                            OPTION,
                            &Value::Int(i64::try_from(i + 1).unwrap_or(i64::MAX)),
                        );
                    if let Ok(counts) = composition::targets(config, players, &defs, &trial) {
                        for (category, count) in counts {
                            wording = wording.with(category.0, &Value::Int(i64::from(count)));
                        }
                    }
                    Choice {
                        id: Name::new(format!("option-{i}")).unwrap_or(name!("option")),
                        wording,
                    }
                })
                .collect();
            let mut prompt = Prompt::asked(
                format!("adjust-{}", def.id.0),
                name!("pick-adjustment"),
                PromptKind::ChooseOptions {
                    choices,
                    least: 1,
                    most: 1,
                },
                Text::new("pick-adjustment").with(ROLE, &Value::Name(def.id.0.clone())),
            );
            prompt.can_change = true;
            if let Some(i) = picks.get(&def.id) {
                prompt.current = Some(Answer::Options(vec![
                    Name::new(format!("option-{i}")).unwrap_or(name!("option")),
                ]));
                prompt.standing = Standing::Offered;
            }
            let beside = BTreeMap::from([(ROLE, Value::Name(def.id.0.clone()))]);
            Offer {
                prompt,
                reply: Reply::new(name!("adjust"), Args::Under(OPTION, beside)),
            }
        })
        .collect()
}

/// A choice of roles, each worded by its name.
fn role_choices<'a>(roles: impl Iterator<Item = &'a RoleId>) -> Vec<Choice> {
    roles
        .map(|role| Choice {
            id: role.0.clone(),
            wording: Text::new(format!("role-{}", role.0)),
        })
        .collect()
}

/// A pick the Narrator can make or leave to the seed: offered, changeable, showing `current`.
fn optional(mut prompt: Prompt, current: Option<Answer>) -> Prompt {
    prompt.standing = Standing::Offered;
    prompt.can_change = true;
    prompt.current = current;
    prompt
}

/// For each seat dealt a believing role, the roles it could believe it holds: of the category
/// the setup names, not in play, and not another seat's belief. Bluffs are left out too, unless
/// they're all that's left: a seat believes a bluff rather than nothing, and the bluff is drawn
/// again.
fn beliefs(config: &SetupConfig, dealt: &BTreeMap<SeatId, RoleId>, chosen: &Chosen) -> Vec<Offer> {
    let bluffed: Vec<&RoleId> = chosen.bluffs.iter().flatten().collect();
    dealt
        .iter()
        .filter(|(_, holder)| config.believes.contains_key(*holder))
        .map(|(seat, holder)| {
            let mine = chosen.beliefs.get(seat);
            let others: Vec<&RoleId> = chosen
                .beliefs
                .iter()
                .filter(|(other, _)| *other != seat)
                .map(|(_, role)| role)
                .collect();
            let free: Vec<&RoleId> = config
                .roles
                .iter()
                .map(|def| &def.id)
                .filter(|role| {
                    knowledge::can_believe(config, holder, role, dealt).is_ok()
                        && (mine == Some(*role) || !others.contains(role))
                })
                .collect();
            let unbluffed: Vec<&RoleId> = free
                .iter()
                .copied()
                .filter(|role| mine == Some(*role) || !bluffed.contains(role))
                .collect();
            let fits = if unbluffed.is_empty() {
                free
            } else {
                unbluffed
            };
            // A pick the deal has since ruled out is dropped at the reveal, so it isn't current.
            let current = mine
                .filter(|role| fits.contains(role))
                .map(|role| Answer::Options(vec![role.0.clone()]));
            let prompt = Prompt::asked(
                format!("believe-{}", seat.0),
                name!("pick-belief"),
                PromptKind::ChooseOptions {
                    choices: role_choices(fits.into_iter()),
                    least: 1,
                    most: 1,
                },
                Text::new("pick-belief").with(SEAT, &Value::Seat(*seat)),
            );
            let beside = BTreeMap::from([(SEAT, Value::Seat(*seat))]);
            Offer {
                prompt: optional(prompt, current),
                reply: Reply::new(name!("believe"), Args::Under(ROLE, beside)),
            }
        })
        .collect()
}

/// The roles that could be bluffs: from the setup's bluff categories, not in play, and not a
/// role a seat believes. As many as the setup shows are picked, or all there are if fewer.
/// Offered only once every seat dealt a believing role has a belief that fits, because bluffs
/// picked first could take every role a seat could believe.
fn bluffs(config: &SetupConfig, dealt: &BTreeMap<SeatId, RoleId>, chosen: &Chosen) -> Vec<Offer> {
    let Some(setting) = &config.bluffs else {
        return Vec::new();
    };
    let believing = dealt
        .iter()
        .filter(|(_, holder)| config.believes.contains_key(*holder));
    for (seat, holder) in believing {
        let fits = chosen
            .beliefs
            .get(seat)
            .is_some_and(|role| knowledge::can_believe(config, holder, role, dealt).is_ok());
        if !fits {
            return Vec::new();
        }
    }
    let fits: Vec<&RoleId> = config
        .roles
        .iter()
        .map(|def| &def.id)
        .filter(|role| {
            knowledge::can_bluff(config, role, dealt).is_ok()
                && !chosen.beliefs.values().any(|b| b == *role)
        })
        .collect();
    let count = u32::from(setting.count).min(u32::try_from(fits.len()).unwrap_or(u32::MAX));
    if count == 0 {
        return Vec::new();
    }
    let prompt = Prompt::asked(
        "pick-bluffs",
        name!("pick-bluffs"),
        PromptKind::ChooseOptions {
            choices: role_choices(fits.iter().copied()),
            least: count,
            most: count,
        },
        Text::new("pick-bluffs").with(name!("count"), &Value::Int(i64::from(count))),
    );
    let current = chosen
        .bluffs
        .as_ref()
        .filter(|roles| {
            usize::try_from(count).is_ok_and(|count| roles.len() == count)
                && roles.iter().all(|role| fits.contains(&role))
        })
        .map(|roles| Answer::Options(roles.iter().map(|r| r.0.clone()).collect()));
    vec![Offer {
        prompt: optional(prompt, current),
        reply: Reply::new(name!("bluffs"), Args::Under(ROLES, BTreeMap::new())),
    }]
}

/// For each mark whose role is in play, the seats it could go on.
fn marks(
    config: &SetupConfig,
    seats: &[SeatId],
    dealt: &BTreeMap<SeatId, RoleId>,
    chosen: &Chosen,
) -> Vec<Offer> {
    config
        .marks
        .iter()
        .filter(|mark| dealt.values().any(|role| *role == mark.role))
        .map(|mark| {
            let fits: Vec<SeatId> = seats
                .iter()
                .copied()
                .filter(|seat| {
                    knowledge::matches(&mark.on, dealt.get(seat).and_then(|r| config.role(r)))
                })
                .collect();
            let current = chosen
                .marks
                .get(&mark.mark)
                .filter(|seat| fits.contains(seat))
                .map(|seat| Answer::Seats(vec![*seat]));
            let prompt = Prompt::asked(
                format!("mark-{}", mark.mark),
                name!("place-mark"),
                PromptKind::ChooseSeats {
                    choices: fits,
                    least: 1,
                    most: 1,
                },
                Text::new(format!("place-mark-{}", mark.mark))
                    .or("place-mark")
                    .with(ROLE, &Value::Name(mark.role.0.clone()))
                    .with(MARK, &Value::Name(mark.mark.clone())),
            );
            let beside = BTreeMap::from([(MARK, Value::Name(mark.mark.clone()))]);
            Offer {
                prompt: optional(prompt, current),
                reply: Reply::new(name!("mark"), Args::Under(SEAT, beside)),
            }
        })
        .collect()
}

fn assign(seat: SeatId, role: Option<&RoleId>, choices: Vec<Choice>) -> Offer {
    let mut prompt = Prompt::asked(
        format!("assign-{}", seat.0),
        name!("assign-role"),
        PromptKind::ChooseOptions {
            choices,
            least: 1,
            most: 1,
        },
        Text::new("assign-role").with(SEAT, &Value::Seat(seat)),
    );
    prompt.can_change = true;
    if let Some(role) = role {
        prompt.current = Some(Answer::Options(vec![role.0.clone()]));
        prompt.standing = Standing::Offered;
    }
    let beside = BTreeMap::from([(SEAT, Value::Seat(seat))]);
    Offer {
        prompt,
        reply: Reply::new(name!("assign"), Args::Under(ROLE, beside)),
    }
}

/// A button that sends `action`. It's on offer once in a game, so its wording is its identifier.
fn button(id: &str, action: Name) -> Offer {
    Offer {
        prompt: Prompt::offered(id, action.clone(), PromptKind::Acknowledge, Text::new(id)),
        reply: Reply::new(action, Args::Fixed(Value::Unit)),
    }
}

/// What's wrong with a deal, worded by `problem-<kind>`. A clash has the pack's own words first, by
/// `clash-<one>-<other>`, in the order its setup names them.
fn problem(problem: &Problem) -> Text {
    let data = problem.to_value();
    let kind = data
        .get(&name!("kind"))
        .and_then(Value::as_name)
        .cloned()
        .unwrap_or(name!("other"));
    let text = describe::story(&kind, &data).prefixed("problem");
    match problem {
        // A pack can say why two roles clash.
        Problem::Clashing(a, b) => Text {
            key: format!("clash-{}-{}", a.0, b.0),
            fallback: Some(text.key),
            ..text
        },
        _ => text,
    }
}

/// The story log's wording for setup's events.
pub(super) fn story(name: &Name, data: &Value) -> Option<Text> {
    if *name == DEAL_PROBLEMS {
        // The Narrator sees these as warnings beside the deal.
        return None;
    }
    if *name == SETUP_FAILED {
        let reason = data.as_name()?;
        return Some(Text::new(format!("{SETUP_FAILED}-{reason}")).or(SETUP_FAILED.as_str()));
    }
    Some(describe::story(name, data))
}
