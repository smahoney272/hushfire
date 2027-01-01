//! Counting votes. Pure arithmetic, kept apart from events so the rules are easy to check.

use std::collections::BTreeMap;

use hushfire_engine::id::SeatId;

use super::settings::Needed;

/// Whether `votes` passes, against `against` (only used by plurality), with `living` players.
/// Nothing passes with no votes.
pub(crate) fn passes(needed: Needed, votes: u64, against: u64, living: u64) -> bool {
    if votes == 0 {
        return false;
    }
    match needed {
        Needed::Plurality => votes > against,
        Needed::MoreThanHalf => votes.saturating_mul(2) > living,
        Needed::AtLeastHalf => votes.saturating_mul(2) >= living,
        Needed::AtLeast(n) => votes >= u64::from(n),
    }
}

/// What a vote between players picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Picked {
    /// Nobody: no choice had enough votes, or skipping won.
    Nobody,
    /// One player.
    One(SeatId),
    /// These choices tied for the most. `None` is a vote for nobody.
    Tied(Vec<Option<SeatId>>),
}

/// The result of a vote between players, from each choice's weighted total. `None` is a vote for
/// nobody.
pub(crate) fn pick(totals: &BTreeMap<Option<SeatId>, u64>, needed: Needed, living: u64) -> Picked {
    let top = totals.values().copied().max().unwrap_or(0);
    if !passes(needed, top, 0, living) {
        return Picked::Nobody;
    }
    let leaders: Vec<Option<SeatId>> = totals
        .iter()
        .filter(|(_, n)| **n == top)
        .map(|(c, _)| *c)
        .collect();
    match leaders.as_slice() {
        [Some(seat)] => Picked::One(*seat),
        [None] | [] => Picked::Nobody,
        _ => Picked::Tied(leaders),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_half_needs_a_strict_majority_of_the_living() {
        assert!(!passes(Needed::MoreThanHalf, 3, 0, 6));
        assert!(passes(Needed::MoreThanHalf, 4, 0, 6));
        assert!(passes(Needed::MoreThanHalf, 3, 0, 5));
    }

    #[test]
    fn at_least_half_passes_on_exactly_half() {
        assert!(passes(Needed::AtLeastHalf, 3, 0, 6));
        assert!(passes(Needed::AtLeastHalf, 3, 0, 5));
        assert!(!passes(Needed::AtLeastHalf, 2, 0, 5));
    }

    #[test]
    fn plurality_needs_more_for_than_against() {
        assert!(passes(Needed::Plurality, 2, 1, 9));
        assert!(!passes(Needed::Plurality, 2, 2, 9));
    }

    #[test]
    fn a_fixed_number_ignores_how_many_are_alive() {
        assert!(passes(Needed::AtLeast(2), 2, 5, 9));
        assert!(!passes(Needed::AtLeast(3), 2, 0, 3));
    }

    #[test]
    fn nothing_passes_without_votes() {
        for needed in [
            Needed::Plurality,
            Needed::MoreThanHalf,
            Needed::AtLeastHalf,
            Needed::AtLeast(1),
        ] {
            assert!(!passes(needed, 0, 0, 0));
        }
    }

    #[test]
    fn picking_finds_the_one_with_most_votes_ties_and_skips() {
        let a = Some(SeatId(0));
        let b = Some(SeatId(1));
        let totals = BTreeMap::from([(a, 3), (b, 1), (None, 1)]);
        assert_eq!(pick(&totals, Needed::Plurality, 5), Picked::One(SeatId(0)));
        let tied = BTreeMap::from([(a, 2), (b, 2)]);
        assert_eq!(pick(&tied, Needed::Plurality, 5), Picked::Tied(vec![a, b]));
        let skipped = BTreeMap::from([(a, 1), (None, 3)]);
        assert_eq!(pick(&skipped, Needed::Plurality, 5), Picked::Nobody);
        assert_eq!(pick(&totals, Needed::MoreThanHalf, 7), Picked::Nobody);
        assert_eq!(pick(&BTreeMap::new(), Needed::Plurality, 5), Picked::Nobody);
    }
}
