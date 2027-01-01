//! Dealing: putting the roles in play onto seats, re-drawing until every seat rule holds.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;

use hushfire_engine::id::SeatId;
use hushfire_engine::rng::DetRng;
use thiserror::Error;

use super::composition::{self, DrawError, Picks};
use super::config::{RoleDef, RoleId, SetupConfig};
use super::problem::Problem;

/// The roles each seat would rather not have, for the seats with any
/// ([ADR 0082](../../../../docs/adr/0082-preferences-in-the-deal.md)).
pub type Unwished = BTreeMap<SeatId, BTreeSet<RoleId>>;

/// What makes a role less likely for a seat in a random deal. It never changes which roles are in play.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leanings {
    /// The roles each would rather not have. The Narrator is told who has one.
    pub unwished: Unwished,
    /// The roles on the team each was last on, for a table that spreads teams around
    /// ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)). Nobody is told.
    pub repeats: Unwished,
}

impl Leanings {
    fn is_empty(&self) -> bool {
        self.unwished.is_empty() && self.repeats.is_empty()
    }

    /// How far a deal goes against them. A role someone would rather not have counts twice as much as
    /// a repeat.
    fn against(&self, deal: &BTreeMap<SeatId, RoleId>) -> usize {
        let with = |held: &Unwished| {
            let held = held.iter();
            held.filter(|(seat, roles)| deal.get(seat).is_some_and(|r| roles.contains(r)))
                .count()
        };
        2 * with(&self.unwished) + with(&self.repeats)
    }
}

/// How many ways of seating the same roles are weighed when someone would rather not have some of them.
const WEIGHED: u32 = 16;

/// How many deals are tried before giving up on the seat rules.
pub const MAX_REDRAWS: u32 = 200;

/// A finished deal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dealt {
    /// Each seat's role.
    pub roles: BTreeMap<SeatId, RoleId>,
    /// The count change picked for each role in play that offers several.
    pub picks: Picks,
    /// How many deals were thrown away first because a seat rule didn't hold. Shown only in the
    /// reveal, never to players during the game.
    pub redraws: u32,
}

/// Why a deal couldn't be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DealError {
    /// No composition could be drawn.
    #[error(transparent)]
    Draw(#[from] DrawError),
    /// The seat count doesn't fit in a count table row.
    #[error("too many seats")]
    TooManySeats,
    /// A fixed seat isn't at the table.
    #[error("{0} isn't at the table")]
    UnknownSeat(SeatId),
    /// No deal met every seat rule.
    #[error("no deal meets the seat rules")]
    SeatRulesUnmet,
}

/// Deals roles to `seats`, given in table order. Seats in `fixed` keep the role the Narrator gave
/// them, and roles keep the count change picked in `given`; the rest are drawn from the seed's
/// stream. `leanings` make some roles less likely for a seat. Which roles are in play has nothing to
/// do with them.
///
/// # Errors
///
/// Returns a [`DealError`] if no composition fits or no deal meets the seat rules.
pub fn deal(
    config: &SetupConfig,
    seats: &[SeatId],
    fixed: &BTreeMap<SeatId, RoleId>,
    given: &Picks,
    leanings: &Leanings,
    rng: &mut DetRng,
) -> Result<Dealt, DealError> {
    let players = u16::try_from(seats.len()).map_err(|_| DealError::TooManySeats)?;
    if let Some(seat) = fixed.keys().find(|s| !seats.contains(s)) {
        return Err(DealError::UnknownSeat(*seat));
    }
    let keep: Vec<RoleId> = fixed.values().cloned().collect();
    let free: Vec<SeatId> = seats
        .iter()
        .filter(|s| !fixed.contains_key(s))
        .copied()
        .collect();
    for redraws in 0..MAX_REDRAWS {
        let composition::Drawn {
            roles: mut drawn,
            picks,
        } = composition::draw(config, players, &keep, given, rng)?;
        // The kept roles come first in a draw; what's left goes to the free seats.
        let mut rest = drawn.split_off(keep.len());
        rng.shuffle(&mut rest);
        let seated = |rest: &[RoleId]| {
            let mut roles = fixed.clone();
            roles.extend(free.iter().copied().zip(rest.iter().cloned()));
            let fits = seat_problems(config, seats, &roles).is_empty();
            fits.then_some(roles)
        };
        if let Some(roles) = seated(&rest) {
            let mut deals = vec![roles];
            if !leanings.is_empty() {
                for _ in 1..WEIGHED {
                    rng.shuffle(&mut rest);
                    deals.extend(seated(&rest));
                }
            }
            return Ok(Dealt {
                roles: weigh(deals, leanings, rng),
                picks,
                redraws,
            });
        }
    }
    Err(DealError::SeatRulesUnmet)
}

/// Picks one of `deals`, each four times less likely for every seat with a role it'd rather not have, and
/// half as likely for every seat on the same team as last time.
fn weigh(
    mut deals: Vec<BTreeMap<SeatId, RoleId>>,
    leanings: &Leanings,
    rng: &mut DetRng,
) -> BTreeMap<SeatId, RoleId> {
    let counts: Vec<usize> = deals.iter().map(|deal| leanings.against(deal)).collect();
    let least = counts.iter().min().copied().unwrap_or(0);
    // Enough steps to tell any likely deals apart, and few enough for the weights to add up in 64 bits.
    let weight = |count: usize| 1_u64 << (24 - (count - least).min(24));
    let weights: Vec<u64> = counts.into_iter().map(weight).collect();
    let mut picked = 0;
    if deals.len() > 1
        && let Some(total) = NonZeroU64::new(weights.iter().sum())
    {
        let mut left = rng.below(total);
        for weight in weights {
            if left < weight {
                break;
            }
            left -= weight;
            picked += 1;
        }
    }
    deals.swap_remove(picked)
}

/// The seat rules that don't hold for `roles`, with seats given in table order.
#[must_use]
pub fn seat_problems(
    config: &SetupConfig,
    seats: &[SeatId],
    roles: &BTreeMap<SeatId, RoleId>,
) -> Vec<Problem> {
    let table: Vec<Option<&RoleDef>> = seats
        .iter()
        .map(|s| roles.get(s).and_then(|id| config.role(id)))
        .collect();
    config
        .seat_rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| !rule.holds(config.shape, &table))
        .map(|(i, _)| Problem::SeatRuleBroken(i))
        .collect()
}

/// Everything wrong with a deal: empty seats, the composition, its picks and the seat rules.
#[must_use]
pub fn problems(
    config: &SetupConfig,
    seats: &[SeatId],
    roles: &BTreeMap<SeatId, RoleId>,
    picks: &Picks,
) -> Vec<Problem> {
    let mut found: Vec<Problem> = seats
        .iter()
        .filter(|s| !roles.contains_key(s))
        .map(|s| Problem::Unassigned(*s))
        .collect();
    let in_play: Vec<RoleId> = seats.iter().filter_map(|s| roles.get(s)).cloned().collect();
    let players = u16::try_from(seats.len()).unwrap_or(u16::MAX);
    found.extend(composition::problems(config, players, &in_play, picks));
    found.extend(seat_problems(config, seats, roles));
    found
}

#[cfg(test)]
mod tests {
    use hushfire_engine::id::BatchIndex;
    use hushfire_engine::rng::Seed;

    use super::*;
    use crate::setup::config::Constraint;
    use crate::setup::testing::{config, id};

    fn seats(n: u16) -> Vec<SeatId> {
        (0..n).map(SeatId).collect()
    }

    fn rng(seed: u64) -> DetRng {
        DetRng::for_batch(&Seed::from_u64(seed), BatchIndex(0))
    }

    #[test]
    fn a_random_deal_fills_every_seat_and_breaks_no_rule() {
        let config = config();
        for seed in 0..50 {
            let dealt = deal(
                &config,
                &seats(9),
                &BTreeMap::new(),
                &Picks::new(),
                &Leanings::default(),
                &mut rng(seed),
            )
            .unwrap();
            assert_eq!(dealt.roles.len(), 9);
            assert_eq!(
                problems(&config, &seats(9), &dealt.roles, &dealt.picks),
                vec![]
            );
        }
    }

    #[test]
    fn fixed_seats_keep_their_roles() {
        let config = config();
        let fixed = BTreeMap::from([(SeatId(3), id("hermit")), (SeatId(0), id("howler"))]);
        for seed in 0..20 {
            let dealt = deal(
                &config,
                &seats(8),
                &fixed,
                &Picks::new(),
                &Leanings::default(),
                &mut rng(seed),
            )
            .unwrap();
            assert_eq!(dealt.roles.get(&SeatId(3)), Some(&id("hermit")));
            assert_eq!(dealt.roles.get(&SeatId(0)), Some(&id("howler")));
            assert!(!dealt.roles.values().any(|r| r == &id("healer")));
            assert_eq!(
                problems(&config, &seats(8), &dealt.roles, &dealt.picks),
                vec![]
            );
        }
    }

    #[test]
    fn seat_rules_cause_redraws_and_can_be_impossible() {
        let config = config();
        // Over many seeds, some first deals must have put two of the pack side by side.
        let redrawn = (0..50).any(|seed| {
            deal(
                &config,
                &seats(9),
                &BTreeMap::new(),
                &Picks::new(),
                &Leanings::default(),
                &mut rng(seed),
            )
            .unwrap()
            .redraws
                > 0
        });
        assert!(redrawn);
        // Two of the pack fixed side by side can never meet "never next to".
        let fixed = BTreeMap::from([(SeatId(0), id("howler")), (SeatId(1), id("howler"))]);
        assert_eq!(
            deal(
                &config,
                &seats(6),
                &fixed,
                &Picks::new(),
                &Leanings::default(),
                &mut rng(0)
            ),
            Err(DealError::SeatRulesUnmet)
        );
        assert_eq!(
            deal(
                &config,
                &seats(6),
                &BTreeMap::from([(SeatId(9), id("farmer"))]),
                &Picks::new(),
                &Leanings::default(),
                &mut rng(0)
            ),
            Err(DealError::UnknownSeat(SeatId(9)))
        );
    }

    #[test]
    fn problems_list_empty_seats_and_broken_seat_rules() {
        let config = config();
        let roles = BTreeMap::from([(SeatId(0), id("howler")), (SeatId(1), id("howler"))]);
        let found = problems(&config, &seats(5), &roles, &Picks::new());
        assert!(found.contains(&Problem::Unassigned(SeatId(4))));
        assert!(found.contains(&Problem::SeatRuleBroken(0)));
    }

    /// How often seat 0 gets the howler in 400 deals.
    fn howls(config: &SetupConfig, leanings: &Leanings) -> usize {
        let table = seats(9);
        let deals = (0..400).map(|seed| {
            let none = BTreeMap::new();
            let dealt = deal(
                config,
                &table,
                &none,
                &Picks::new(),
                leanings,
                &mut rng(seed),
            );
            let dealt = dealt.unwrap();
            assert_eq!(problems(config, &table, &dealt.roles, &dealt.picks), []);
            dealt.roles
        });
        deals
            .filter(|r| r.get(&SeatId(0)) == Some(&id("howler")))
            .count()
    }

    fn wishing(unwished: Unwished) -> Leanings {
        Leanings {
            unwished,
            ..Leanings::default()
        }
    }

    #[test]
    fn a_repeat_is_about_half_as_likely_and_gives_way_to_what_someone_would_rather() {
        let mut config = config();
        config.constraints.push(Constraint::Required(id("howler")));
        let anyone = howls(&config, &Leanings::default());
        let again = |seat| BTreeMap::from([(SeatId(seat), BTreeSet::from([id("howler")]))]);
        let repeats = Leanings {
            repeats: again(0),
            ..Leanings::default()
        };
        let less = howls(&config, &repeats);
        assert!(less * 4 < anyone * 3, "{less} of {anyone}");
        assert!(less * 3 > anyone, "{less} of {anyone}");
        // Seat 0 would rather not, and everyone else had it last time: seat 0 still has it less often.
        let mut others = BTreeMap::new();
        for seat in 1..9 {
            others.extend(again(seat));
        }
        let both = Leanings {
            unwished: again(0),
            repeats: others,
        };
        let still = howls(&config, &both);
        assert!(still * 4 < anyone * 3, "{still} of {anyone}");
    }

    #[test]
    fn a_role_someone_would_rather_not_have_is_less_likely_and_still_possible() {
        let mut config = config();
        config.constraints.push(Constraint::Required(id("howler")));
        let anyone = howls(&config, &Leanings::default());
        let rather_not = BTreeMap::from([(SeatId(0), BTreeSet::from([id("howler")]))]);
        let less = howls(&config, &wishing(rather_not));
        assert!(less * 2 < anyone, "{less} of {anyone}");
        // Four times less likely, not ruled out: a table that knew it was would know something.
        assert!(less * 6 > anyone, "{less} of {anyone}");
        // When everyone would rather not, it's as fair as it was.
        let nobody = seats(9).into_iter();
        let nobody = nobody.map(|s| (s, BTreeSet::from([id("howler")])));
        let fair = howls(&config, &wishing(nobody.collect()));
        assert!(fair.abs_diff(anyone) < 25, "{fair} and {anyone}");
    }

    #[test]
    fn what_players_would_rather_never_changes_which_roles_are_in_play() {
        let config = config();
        let howler = || BTreeMap::from([(SeatId(2), BTreeSet::from([id("howler")]))]);
        let rather_not = Leanings {
            unwished: howler(),
            repeats: howler(),
        };
        for seed in 0..50 {
            let in_play = |leanings| {
                let none = BTreeMap::new();
                let dealt = deal(
                    &config,
                    &seats(9),
                    &none,
                    &Picks::new(),
                    leanings,
                    &mut rng(seed),
                );
                let mut roles: Vec<RoleId> = dealt.unwrap().roles.into_values().collect();
                roles.sort();
                roles
            };
            assert_eq!(in_play(&rather_not), in_play(&Leanings::default()));
        }
    }
}
