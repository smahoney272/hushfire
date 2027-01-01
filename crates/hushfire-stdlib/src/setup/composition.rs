//! Composition: which roles are in play, drawn from the pool within the count tables and
//! constraints.

use std::collections::BTreeMap;

use hushfire_engine::rng::DetRng;
use thiserror::Error;

use super::config::{Category, Constraint, RoleDef, RoleId, SetupConfig};
use super::problem::Problem;

/// How many times a draw is tried before the setup is declared impossible to fill.
pub const MAX_DRAWS: u32 = 200;

/// Why no composition could be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DrawError {
    /// The count table has no row for this many players.
    #[error("the count table has no row for {0} players")]
    NoCountRow(u16),
    /// A role given to keep isn't in the role list.
    #[error("role {0} isn't in the role list")]
    UnknownRole(RoleId),
    /// No draw met every count and constraint.
    #[error("no composition meets the counts and constraints")]
    NothingFits,
}

/// Which of its count changes each role with several applies, by its position in the role's
/// list. Every copy of the role applies it. A role with one change doesn't need an entry, and
/// one with none never has one.
pub type Picks = BTreeMap<RoleId, usize>;

/// Roles in play and the changes picked for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// The roles in play. Required and kept roles come first.
    pub roles: Vec<RoleId>,
    /// The change picked for each role in play that offers several.
    pub picks: Picks,
}

/// The change `role` makes to the counts with these picks: its only one, the one picked, or
/// none if it offers several and none has been picked.
fn change<'a>(role: &'a RoleDef, picks: &Picks) -> Option<&'a super::config::Adjustment> {
    match role.adjusts.as_slice() {
        [only] => Some(only),
        options => picks.get(&role.id).and_then(|i| options.get(*i)),
    }
}

/// The counts each category should have once the roles in `roles` have adjusted them.
pub(crate) fn targets(
    config: &SetupConfig,
    players: u16,
    roles: &[&RoleDef],
    picks: &Picks,
) -> Result<BTreeMap<Category, i32>, DrawError> {
    let row = config
        .counts
        .row(players)
        .ok_or(DrawError::NoCountRow(players))?;
    let mut target: BTreeMap<Category, i32> = row
        .iter()
        .map(|(c, n)| (c.clone(), i32::from(*n)))
        .collect();
    for role in roles {
        for (category, delta) in change(role, picks).into_iter().flatten() {
            *target.entry(category.clone()).or_default() += i32::from(*delta);
        }
    }
    Ok(target)
}

/// Draws the roles in play for `players` players. Required roles and `keep` (roles the Narrator
/// has fixed) come first; the rest are drawn at random from the pool. A role that offers
/// several count changes keeps its pick from `given` if it has one, and otherwise gets one
/// from the seed.
///
/// # Errors
///
/// Returns a [`DrawError`] if the table has no row for `players`, `keep` names an unknown role,
/// or nothing fits after [`MAX_DRAWS`] tries.
pub fn draw(
    config: &SetupConfig,
    players: u16,
    keep: &[RoleId],
    given: &Picks,
    rng: &mut DetRng,
) -> Result<Drawn, DrawError> {
    targets(config, players, &[], given)?;
    let mut first: Vec<&RoleDef> = Vec::new();
    for id in keep {
        first.push(
            config
                .role(id)
                .ok_or_else(|| DrawError::UnknownRole(id.clone()))?,
        );
    }
    for constraint in &config.constraints {
        if let Constraint::Required(id) = constraint
            && !keep.contains(id)
            && let Some(role) = config.role(id)
        {
            first.push(role);
        }
    }
    // Roles that clash are drawn together only when nothing else fits.
    let clashes = |c: &Constraint| matches!(c, Constraint::Clashes(..));
    let tries: &[Clashes] = if config.constraints.iter().any(clashes) {
        &[Clashes::Avoid, Clashes::Allow]
    } else {
        &[Clashes::Allow]
    };
    for clashes in tries {
        for _ in 0..MAX_DRAWS {
            if let Some(drawn) = attempt(config, players, &first, given, *clashes, rng) {
                return Ok(drawn);
            }
        }
    }
    Err(DrawError::NothingFits)
}

/// Whether a draw can have two roles that clash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clashes {
    Avoid,
    Allow,
}

/// One try at a draw.
fn attempt(
    config: &SetupConfig,
    players: u16,
    first: &[&RoleDef],
    given: &Picks,
    clashes: Clashes,
    rng: &mut DetRng,
) -> Option<Drawn> {
    let mut candidates: Vec<&RoleDef> = config
        .roles
        .iter()
        .flat_map(|r| std::iter::repeat_n(r, usize::from(r.max_copies)))
        .collect();
    rng.shuffle(&mut candidates);

    let mut picked: Vec<&RoleDef> = Vec::new();
    let mut picks = given.clone();
    for role in first {
        if !try_add(config, players, &mut picked, &mut picks, role, rng) {
            return None;
        }
    }
    // A role that raises a category's count can make room for candidates passed over earlier,
    // so keep sweeping until a sweep adds nothing.
    let mut taken = vec![false; candidates.len()];
    loop {
        let mut added = false;
        for (role, taken) in candidates.iter().zip(taken.iter_mut()) {
            if !*taken && try_add(config, players, &mut picked, &mut picks, role, rng) {
                *taken = true;
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    let roles: Vec<RoleId> = picked.iter().map(|r| r.id.clone()).collect();
    picks.retain(|id, _| roles.contains(id));
    let allowed = |p: &Problem| clashes == Clashes::Allow && matches!(p, Problem::Clashing(..));
    problems(config, players, &roles, &picks)
        .iter()
        .all(allowed)
        .then_some(Drawn { roles, picks })
}

/// Adds `role` if it fits the counts, copies and exclusions so far. A role that offers several
/// count changes and has no pick yet tries them in a random order and keeps the first that fits.
fn try_add<'a>(
    config: &SetupConfig,
    players: u16,
    picked: &mut Vec<&'a RoleDef>,
    picks: &mut Picks,
    role: &'a RoleDef,
    rng: &mut DetRng,
) -> bool {
    let copies = picked.iter().filter(|r| r.id == role.id).count();
    if copies >= usize::from(role.max_copies) {
        return false;
    }
    let excluded = config.constraints.iter().any(|c| match c {
        Constraint::Excludes(a, b) => {
            (&role.id == a && picked.iter().any(|r| &r.id == b))
                || (&role.id == b && picked.iter().any(|r| &r.id == a))
        }
        // Not here: two that clash may still be drawn, when nothing else fits.
        Constraint::Required(_) | Constraint::Needs { .. } | Constraint::Clashes(..) => false,
    });
    if excluded {
        return false;
    }
    picked.push(role);
    let fits = |picked: &[&RoleDef], picks: &Picks| {
        targets(config, players, picked, picks).is_ok_and(|target| {
            let counts = category_counts(picked);
            target
                .iter()
                .all(|(category, want)| counts.get(category).copied().unwrap_or(0) <= *want)
                && counts.keys().all(|c| target.contains_key(c))
        })
    };
    if role.needs_a_pick() && !picks.contains_key(&role.id) {
        let mut options: Vec<usize> = (0..role.adjusts.len()).collect();
        rng.shuffle(&mut options);
        for option in options {
            picks.insert(role.id.clone(), option);
            if fits(picked, picks) {
                return true;
            }
        }
        picks.remove(&role.id);
    } else if fits(picked, picks) {
        return true;
    }
    picked.pop();
    false
}

fn category_counts(roles: &[&RoleDef]) -> BTreeMap<Category, i32> {
    let mut counts = BTreeMap::new();
    for role in roles {
        *counts.entry(role.category.clone()).or_default() += 1;
    }
    counts
}

/// Everything wrong with `roles` as the roles in play for `players` players, with these picks:
/// counts, constraints, copies and missing picks. Used to check a draw, and to warn a Narrator
/// who chose by hand.
#[must_use]
pub fn problems(
    config: &SetupConfig,
    players: u16,
    roles: &[RoleId],
    picks: &Picks,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut defs = Vec::new();
    for id in roles {
        match config.role(id) {
            Some(def) => defs.push(def),
            None => problems.push(Problem::UnknownRole(id.clone())),
        }
    }
    let count = |id: &RoleId| roles.iter().filter(|r| *r == id).count();
    for def in &config.roles {
        if count(&def.id) > usize::from(def.max_copies) {
            problems.push(Problem::TooManyCopies(def.id.clone()));
        }
    }
    let mut asked: Vec<&RoleId> = Vec::new();
    for def in &defs {
        let valid = picks.get(&def.id).is_some_and(|i| *i < def.adjusts.len());
        if def.needs_a_pick() && !valid && !asked.contains(&&def.id) {
            asked.push(&def.id);
            problems.push(Problem::AdjustmentUnpicked(def.id.clone()));
        }
    }
    match targets(config, players, &defs, picks) {
        Ok(target) => {
            let counts = category_counts(&defs);
            let mut categories: Vec<&Category> = target.keys().chain(counts.keys()).collect();
            categories.sort();
            categories.dedup();
            for category in categories {
                let want = target.get(category).copied().unwrap_or(0);
                let got = counts.get(category).copied().unwrap_or(0);
                if want != got {
                    problems.push(Problem::CountMismatch {
                        category: category.clone(),
                        want,
                        got,
                    });
                }
            }
        }
        Err(_) => problems.push(Problem::NoCountRow),
    }
    for constraint in &config.constraints {
        match constraint {
            Constraint::Required(id) if count(id) == 0 => {
                problems.push(Problem::RequiredMissing(id.clone()));
            }
            Constraint::Excludes(a, b) if count(a) > 0 && count(b) > 0 => {
                problems.push(Problem::ExcludedTogether(a.clone(), b.clone()));
            }
            Constraint::Clashes(a, b) if count(a) > 0 && count(b) > 0 => {
                problems.push(Problem::Clashing(a.clone(), b.clone()));
            }
            Constraint::Needs { role, needs } if count(role) > 0 && count(needs) == 0 => {
                problems.push(Problem::NeedsMissing {
                    role: role.clone(),
                    needs: needs.clone(),
                });
            }
            Constraint::Required(_)
            | Constraint::Excludes(..)
            | Constraint::Clashes(..)
            | Constraint::Needs { .. } => {}
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use hushfire_engine::id::BatchIndex;
    use hushfire_engine::rng::Seed;

    use super::*;
    use crate::setup::testing::{config, id};

    fn rng(seed: u64) -> DetRng {
        DetRng::for_batch(&Seed::from_u64(seed), BatchIndex(0))
    }

    #[test]
    fn a_draw_meets_the_counts_and_constraints() {
        let config = config();
        for seed in 0..50 {
            let roles = draw(&config, 7, &[], &Picks::new(), &mut rng(seed))
                .unwrap()
                .roles;
            assert_eq!(roles.len(), 7);
            assert_eq!(
                problems(&config, 7, &roles, &Picks::new()),
                vec![],
                "seed {seed}: {roles:?}"
            );
            assert!(roles.contains(&id("lookout")), "required role missing");
        }
    }

    #[test]
    fn a_role_that_adjusts_the_counts_changes_what_is_drawn() {
        let config = config();
        let roles = draw(&config, 7, &[id("ringleader")], &Picks::new(), &mut rng(1))
            .unwrap()
            .roles;
        let howlers = roles
            .iter()
            .filter(|r| config.role(r).unwrap().category.0.as_str() == "pack")
            .count();
        // 7 players: 2 of the pack, plus one more because the ringleader is in play.
        assert_eq!(howlers, 3, "{roles:?}");
        assert_eq!(problems(&config, 7, &roles, &Picks::new()), vec![]);
    }

    #[test]
    fn exclusions_and_needs_are_never_broken() {
        let config = config();
        for seed in 0..100 {
            let roles = draw(&config, 9, &[], &Picks::new(), &mut rng(seed))
                .unwrap()
                .roles;
            assert!(!(roles.contains(&id("healer")) && roles.contains(&id("hermit"))));
            if roles.contains(&id("apprentice")) {
                assert!(roles.contains(&id("lookout")));
            }
        }
    }

    #[test]
    fn roles_that_clash_are_drawn_together_only_when_nothing_else_fits() {
        let (one, other) = (id("lookout"), id("hermit"));
        let both = |roles: &[RoleId]| roles.contains(&one) && roles.contains(&other);
        let drawn = |config: &SetupConfig, seed, keep: &[RoleId]| {
            let drawn = draw(config, 9, keep, &Picks::new(), &mut rng(seed));
            drawn.unwrap().roles
        };
        let calm = config();
        assert!((0..50).any(|seed| both(&drawn(&calm, seed, &[]))));

        let mut config = config();
        let clash = Constraint::Clashes(one.clone(), other.clone());
        config.constraints.push(clash);
        for seed in 0..50 {
            assert!(!both(&drawn(&config, seed, &[])), "seed {seed}");
        }
        // The Narrator chose both, so the rest is dealt round them, with a warning.
        let roles = drawn(&config, 1, std::slice::from_ref(&other));
        assert!(both(&roles));
        assert_eq!(
            problems(&config, 9, &roles, &Picks::new()),
            [Problem::Clashing(one, other)]
        );
    }

    #[test]
    fn the_same_stream_gives_the_same_draw() {
        let config = config();
        assert_eq!(
            draw(&config, 8, &[], &Picks::new(), &mut rng(5)),
            draw(&config, 8, &[], &Picks::new(), &mut rng(5))
        );
    }

    #[test]
    fn a_missing_row_and_an_impossible_setup_are_errors() {
        let config = config();
        assert_eq!(
            draw(&config, 30, &[], &Picks::new(), &mut rng(0)),
            Err(DrawError::NoCountRow(30))
        );
        assert_eq!(
            draw(&config, 7, &[id("ghost")], &Picks::new(), &mut rng(0)),
            Err(DrawError::UnknownRole(id("ghost")))
        );
        // Both excluded roles kept: nothing can fit.
        assert_eq!(
            draw(
                &config,
                7,
                &[id("healer"), id("hermit")],
                &Picks::new(),
                &mut rng(0)
            ),
            Err(DrawError::NothingFits)
        );
    }

    #[test]
    fn problems_name_everything_wrong_with_a_hand_picked_list() {
        let config = config();
        let roles = vec![id("healer"), id("hermit"), id("apprentice"), id("ghost")];
        let found = problems(&config, 5, &roles, &Picks::new());
        assert!(found.contains(&Problem::UnknownRole(id("ghost"))));
        assert!(found.contains(&Problem::RequiredMissing(id("lookout"))));
        assert!(found.contains(&Problem::ExcludedTogether(id("healer"), id("hermit"))));
        assert!(found.contains(&Problem::NeedsMissing {
            role: id("apprentice"),
            needs: id("lookout"),
        }));
        assert!(
            found
                .iter()
                .any(|p| matches!(p, Problem::CountMismatch { .. }))
        );
    }
}
