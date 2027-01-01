//! The conformance packs of the game families that aren't Narrator-led
//! (`docs/design/game-coverage.md`): whole games of each, played at random at every table size.
//! What their rules do is in `crates/hushfire-scenario/games/`.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;
mod packs;

use common::table;
use hushfire_engine::engine::replay;
use hushfire_engine::input::Input;
use hushfire_engine::screen::check;
use hushfire_engine::state::PhaseStatus;
use hushfire_games::catalog::{Entry, built_in};
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::ENGLISH;
use packs::english;
use proptest::prelude::*;

/// Each family's pack, by folder in `content/conformance`, in groups that are played side by side.
const PACKS: [&[&str]; 3] = [
    &["borrowed-coats", "guild-hall", "salt-road", "silent-supper"],
    &[
        "locked-box",
        "parted-decks",
        "velvet-court",
        "winter-station",
    ],
    &["gaslight-row", "moonlit-ball", "wrong-postcard"],
];

fn games(packs: &[&str]) -> Vec<&'static Entry> {
    let ours = |game: &&Entry| packs.contains(&game.pack().id.as_str());
    built_in().unwrap().games().filter(ours).collect()
}

/// The table sizes a game takes.
fn sizes(game: &Entry) -> std::ops::RangeInclusive<u16> {
    let mut setups = game.pack().setups.iter();
    let (_, setup) = setups.find(|(id, _)| id.as_str() == game.setup()).unwrap();
    setup.players.min..=setup.players.max
}

/// With no Narrator and nobody answering, a game still ends, at every size.
#[test]
fn every_game_ends_on_its_timers_alone() {
    for entry in games(&PACKS.concat()) {
        for seats in sizes(entry) {
            let game = entry.build_played(seats, &RunBy::Rules.into()).unwrap();
            let mut authority = table(&game, 7);
            authority.submit(Input::Start).unwrap();
            for _ in 0..600 {
                let Some(deadline) = authority.state().deadlines.keys().next().cloned() else {
                    break;
                };
                authority.submit(Input::TimerFired { deadline }).unwrap();
            }
            let phase = &authority.state().phase;
            assert_eq!(*phase, PhaseStatus::Ended, "{} for {seats}", entry.id());
        }
    }
}

/// With more open answers than this, not every turn tries them all.
const ANSWERS: usize = 30;

/// Plays one of these packs' games with whatever answers `picks` finds. Every screen must add up and
/// be worded in English, and the game must come back the same from its log.
fn play(packs: &[&str], given: &Played) -> Result<(), TestCaseError> {
    let entry = *given.which.get(&games(packs));
    let sizes: Vec<u16> = sizes(entry).collect();
    let by = if given.by_rules {
        RunBy::Rules
    } else {
        RunBy::Narrator
    };
    let words = check::messages(&[&english(entry.id()), ENGLISH]);
    let game = entry
        .build_played(*given.size.get(&sizes), &by.into())
        .unwrap();
    let mut authority = table(&game, given.seed);
    for (turn, pick) in given.picks.iter().enumerate() {
        let mut open = check::open_answers(&authority);
        // This tries every open answer, and a full table with several day actions has hundreds.
        if turn.is_multiple_of(1 + open.len() / ANSWERS) {
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
        }
        for viewer in check::viewers(&authority) {
            for text in check::texts(&authority.view(viewer), &authority.story(viewer)) {
                let gaps = check::unworded(&text, &words);
                prop_assert!(gaps.is_empty(), "{}: {:?}: {:?}", entry.id(), text, gaps);
            }
        }
        // Swapping, dealing by hand and pausing would keep most games in setup.
        open.retain(|(_, a)| {
            let id = a.prompt.0.as_str();
            id != "swap-roles" && !id.starts_with("assign-") && !id.starts_with("pause-")
        });
        let Some(at) = pick.checked_rem(open.len()) else {
            break;
        };
        let (by, answer) = open.swap_remove(at);
        authority.answer(by, &answer).unwrap();
    }
    prop_assert_eq!(&replay(authority.log()).unwrap(), authority.state());
    Ok(())
}

/// A game to play: which, how many play, who runs it, and what they answer.
#[derive(Debug, Clone)]
struct Played {
    seed: u64,
    which: prop::sample::Index,
    size: prop::sample::Index,
    by_rules: bool,
    picks: Vec<usize>,
}

fn played() -> impl Strategy<Value = Played> {
    let picks = prop::collection::vec(any::<usize>(), 40..90);
    (
        any::<u64>(),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
        any::<bool>(),
        picks,
    )
        .prop_map(|(seed, which, size, by_rules, picks)| Played {
            seed,
            which,
            size,
            by_rules,
            picks,
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn screens_hold_and_are_worded_in_the_first_group(game in played()) {
        play(PACKS[0], &game)?;
    }

    #[test]
    fn screens_hold_and_are_worded_in_the_second_group(game in played()) {
        play(PACKS[1], &game)?;
    }

    #[test]
    fn screens_hold_and_are_worded_in_the_third_group(game in played()) {
        play(PACKS[2], &game)?;
    }
}
