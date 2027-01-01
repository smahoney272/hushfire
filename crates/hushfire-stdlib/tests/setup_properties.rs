//! Properties of setup and dealing, checked on generated games
//! ([game-model section 7b](../../../docs/design/game-model.md#7b-setups-and-dealing)): every deal
//! meets the rules, the same seed gives the same deal, and a player's view reveals nothing about
//! the deal beyond their own role.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{Mode, authority, game, narrator, roles, team};
use hushfire_engine::engine::rerun;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::Input;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::setup::composition::Picks;
use hushfire_stdlib::setup::deal;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn every_automated_deal_meets_the_counts_constraints_and_seat_rules(
        seats in 5_u16..=12,
        seed in any::<u64>(),
    ) {
        let game = game(seats, Mode::Random);
        let mut a = authority(&game, seed);
        a.submit(Input::Start).unwrap();
        let dealt = roles(&a);
        prop_assert_eq!(dealt.len(), usize::from(seats));
        let problems = deal::problems(&common::config(), &a.state().seats, &dealt, &Picks::new());
        prop_assert!(problems.is_empty(), "{:?}", problems);
    }

    #[test]
    fn the_same_seed_and_settings_give_the_same_deal_and_the_log_reruns(
        seats in 5_u16..=12,
        seed in any::<u64>(),
        redeals in 0_usize..3,
    ) {
        let game = game(seats, Mode::RandomReviewed);
        let play = || {
            let mut a = authority(&game, seed);
            a.submit(Input::Start).unwrap();
            for _ in 0..redeals {
                a.submit(narrator("redeal", &[])).unwrap();
            }
            a.submit(narrator("reveal", &[])).unwrap();
            a
        };
        let (first, second) = (play(), play());
        prop_assert_eq!(roles(&first), roles(&second));
        prop_assert_eq!(first.log(), second.log());
        let report = rerun(&game, first.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, first.log().batches().len());
    }

    /// Two different deals in which a village seat got the same role look exactly the same to
    /// that seat: its view depends on nothing but its own role, so draws, re-draws, problems and
    /// everyone else's roles stay hidden. Both games take the same number of review steps,
    /// because a projection numbers what a seat learned by batch.
    #[test]
    fn a_village_seat_sees_only_its_own_role(
        seats in 5_u16..=12,
        seeds in (any::<u64>(), any::<u64>()),
        redeals in 0_usize..3,
    ) {
        let game = game(seats, Mode::RandomReviewed);
        let play = |seed: u64, redeals: usize| {
            let mut a = authority(&game, seed);
            a.submit(Input::Start).unwrap();
            for _ in 0..redeals {
                a.submit(narrator("redeal", &[])).unwrap();
            }
            a.submit(narrator("reveal", &[])).unwrap();
            a
        };
        let one = play(seeds.0, redeals);
        let two = play(seeds.1, redeals);
        let (roles_one, roles_two) = (roles(&one), roles(&two));
        for seat in (0..seats).map(SeatId) {
            let village = team(&one, seat) == Some(name!("village"));
            if village && roles_one.get(&seat) == roles_two.get(&seat) {
                prop_assert_eq!(one.project(Viewer::Seat(seat)), two.project(Viewer::Seat(seat)));
            }
        }
    }

    /// Before the reveal, every seat's view is the same whatever the deal.
    #[test]
    fn under_review_no_seat_can_tell_one_deal_from_another(
        seats in 5_u16..=12,
        seeds in (any::<u64>(), any::<u64>()),
    ) {
        let game = game(seats, Mode::RandomReviewed);
        let start = |seed: u64| {
            let mut a = authority(&game, seed);
            a.submit(Input::Start).unwrap();
            a
        };
        let (one, two) = (start(seeds.0), start(seeds.1));
        for viewer in (0..seats).map(|s| Viewer::Seat(SeatId(s))).chain([Viewer::Public]) {
            prop_assert_eq!(one.project(viewer), two.project(viewer));
        }
    }
}
