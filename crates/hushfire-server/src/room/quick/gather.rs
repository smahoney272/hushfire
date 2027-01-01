//! Who's put together, of those waiting for the same game.

use std::collections::BTreeSet;

use uuid::Uuid;

/// How long the last person a game needs has to have waited before it goes without more, in seconds.
const FOR_MORE: i64 = 20;

/// Someone who's waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct Waits {
    pub(super) account: Uuid,
    /// For how long, in seconds.
    pub(super) waited: i64,
}

/// Pairs who mustn't be put together, each both ways round.
pub(super) type Apart = BTreeSet<(Uuid, Uuid)>;

/// Whom someone would play with now, themselves first: whoever has waited longest and is apart from none of those
/// chosen already, up to `most`.
pub(super) fn around(who: Waits, waiting: &[Waits], apart: &Apart, most: usize) -> Vec<Waits> {
    let mut chosen = vec![who];
    for one in waiting {
        if chosen.len() >= most {
            break;
        }
        let fits = |other: &Waits| {
            other.account != one.account && !apart.contains(&(other.account, one.account))
        };
        if chosen.iter().all(fits) {
            chosen.push(*one);
        }
    }
    chosen
}

/// The people to put together now, if there are enough. `waiting` has whoever has waited longest first. A game that
/// could take more waits a little for them.
pub(super) fn gather(
    waiting: &[Waits],
    apart: &Apart,
    least: usize,
    most: usize,
) -> Option<Vec<Uuid>> {
    waiting.iter().find_map(|first| {
        let mut chosen = around(*first, waiting, apart, most);
        chosen.sort_by_key(|one| -one.waited);
        let last_needed = chosen.get(least.checked_sub(1)?)?;
        (chosen.len() >= most || last_needed.waited >= FOR_MORE)
            .then(|| chosen.iter().map(|one| one.account).collect())
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn waits(id: u128, waited: i64) -> Waits {
        let account = Uuid::from_u128(id);
        Waits { account, waited }
    }

    fn blocked(pairs: &[(u128, u128)]) -> Apart {
        let ids = pairs.iter().flat_map(|&(a, b)| [(a, b), (b, a)]);
        ids.map(|(a, b)| (Uuid::from_u128(a), Uuid::from_u128(b)))
            .collect()
    }

    /// Who's put together, for a game of 3 to 4.
    fn who(waiting: &[Waits], apart: &Apart) -> Option<Vec<u128>> {
        let chosen = gather(waiting, apart, 3, 4)?;
        Some(chosen.iter().map(Uuid::as_u128).collect())
    }

    #[test]
    fn a_game_waits_a_little_for_more_once_it_has_enough() {
        let none = Apart::new();
        assert_eq!(who(&[], &none), None);
        let two = [waits(1, 900), waits(2, 800)];
        assert_eq!(who(&two, &none), None);
        let three = |last| [waits(1, 900), waits(2, 800), waits(3, last)];
        assert_eq!(who(&three(FOR_MORE - 1), &none), None);
        assert_eq!(who(&three(FOR_MORE), &none), Some(vec![1, 2, 3]));
    }

    #[test]
    fn a_full_game_goes_at_once_with_those_who_waited_longest() {
        let five = [(5, 5), (6, 4), (7, 3), (8, 2), (9, 1)].map(|(id, waited)| waits(id, waited));
        assert_eq!(who(&five, &Apart::new()), Some(vec![5, 6, 7, 8]));
    }

    #[test]
    fn someone_whos_blocked_doesnt_hold_up_the_others() {
        let four = [1, 2, 3, 4].map(|id| waits(id, 100));
        // The first two are apart, so the second waits for another game.
        assert_eq!(who(&four, &blocked(&[(1, 2)])), Some(vec![1, 3, 4]));
        // The first can play with nobody, and the rest play without them.
        let alone = blocked(&[(1, 2), (1, 3), (1, 4)]);
        assert_eq!(who(&four, &alone), Some(vec![2, 3, 4]));
    }

    proptest! {
        #[test]
        fn nobody_is_put_with_someone_theyre_apart_from(
            waited in prop::collection::vec(0_i64..60, 0..12),
            pairs in prop::collection::vec((0_u128..12, 0_u128..12), 0..12),
        ) {
            let mut waiting: Vec<_> = (0..).zip(waited).map(|(id, waited)| waits(id, waited)).collect();
            waiting.sort_by_key(|one| -one.waited);
            let apart = blocked(&pairs);
            if let Some(chosen) = gather(&waiting, &apart, 3, 5) {
                prop_assert!((3..=5).contains(&chosen.len()));
                prop_assert_eq!(chosen.iter().collect::<BTreeSet<_>>().len(), chosen.len());
                for one in &chosen {
                    for other in &chosen {
                        prop_assert!(one == other || !apart.contains(&(*one, *other)));
                    }
                }
            }
        }
    }
}
