//! Folk Werewolf as its screens show it: whole games played only by answering prompts, with the
//! rules in `docs/design/screen-format.md#testing` checked at every step. _Low Tide_ is checked
//! for wording too.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;
mod packs;

use std::collections::{BTreeMap, BTreeSet};

use common::{ANA, CAI, DEE, ELI, FAY, Play, table};
use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::SeatId;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::check;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{PromptAnswer, ViewUpdate};
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::view::{Line, Status};
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::TOOLS;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::ENGLISH;
use packs::{english, entry, game};
use proptest::prelude::*;

/// Who answers and what, for the answer numbered `pick` among all that are open.
fn choose(authority: &Authority<'_>, pick: usize) -> Option<(Viewer, PromptAnswer)> {
    let mut open = check::open_answers(authority);
    // Swapping and re-dealing would keep most games in setup.
    open.retain(|(_, a)| {
        let id = a.prompt.0.as_str();
        id != "swap-roles" && !id.starts_with("assign-") && !id.starts_with("pause-")
    });
    let at = pick.checked_rem(open.len())?;
    Some(open.swap_remove(at))
}

/// A screen that keeps what it's sent, and checks that it adds up.
#[derive(Debug, Clone)]
struct Screen {
    last: ViewUpdate,
    lines: Vec<Line>,
}

impl Screen {
    fn new(first: ViewUpdate) -> Self {
        assert_eq!(first.lines_before, 0);
        Self {
            lines: first.lines.clone(),
            last: first,
        }
    }

    fn receive(&mut self, update: ViewUpdate) {
        let kept = usize::try_from(update.lines_before).unwrap();
        assert!(kept <= self.lines.len());
        self.lines.truncate(kept);
        self.lines.extend(update.lines.clone());
        self.last = update;
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Every rule that holds at one moment: the same table for everyone, the Narrator's exact
    /// copies, and every offered answer accepted.
    #[test]
    fn the_screens_hold_at_every_step(
        seed in any::<u64>(),
        seats in 5_u16..9,
        picks in prop::collection::vec(any::<usize>(), 1..50),
    ) {
        let game = game("werewolf", seats);
        let mut authority = table(&game, seed);
        prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
        for pick in picks {
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
        }
    }

    /// Every key and every name on any screen has English wording, with the details it needs.
    #[test]
    fn everything_is_worded(
        seed in any::<u64>(),
        picks in prop::collection::vec(any::<usize>(), 20..80),
    ) {
        let words = check::messages(&[&english("werewolf"), ENGLISH]);
        let game = game("werewolf", 6);
        let mut authority = table(&game, seed);
        for pick in picks {
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// The same with the wise woman, whose night asks the Narrator for a note, and every screen
    /// holds along the way.
    #[test]
    fn everything_with_the_wise_woman_is_worded(
        seed in any::<u64>(),
        seats in 5_u16..9,
        picks in prop::collection::vec(any::<usize>(), 20..80),
    ) {
        let words = check::messages(&[&english("werewolf"), ENGLISH]);
        let game = game("werewolf-wise-woman", seats);
        let mut authority = table(&game, seed);
        for pick in picks {
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// The same for Folk Mafia in both its setups, with a Narrator and without, and every screen
    /// holds along the way.
    #[test]
    fn everything_in_folk_mafia_is_worded(
        seed in any::<u64>(),
        seats in 7_u16..11,
        big in any::<bool>(),
        by_rules in any::<bool>(),
        picks in prop::collection::vec(any::<usize>(), 20..50),
    ) {
        let id = if big { "mafia-big-city" } else { "mafia-small-town" };
        let by = if by_rules { RunBy::Rules } else { RunBy::Narrator };
        let words = check::messages(&[&english(id), ENGLISH]);
        let game = entry(id).build_played(seats, &by.into()).unwrap();
        let mut authority = table(&game, seed);
        for pick in picks {
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// The same for _Low Tide_, whose roles learn facts of their own and whose Narrator picks
    /// beliefs, bluffs and marks.
    #[test]
    fn everything_in_low_tide_is_worded(
        seed in any::<u64>(),
        seats in 7_u16..11,
        picks in prop::collection::vec(any::<usize>(), 40..120),
    ) {
        let words = check::messages(&[&english("low-tide"), ENGLISH]);
        let game = game("low-tide", seats);
        let mut authority = table(&game, seed);
        for pick in picks {
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// The same for _Long Night_, whose roles learn directions and opinions, and whose players
    /// act in front of everyone by day.
    #[test]
    fn everything_in_long_night_is_worded(
        seed in any::<u64>(),
        picks in prop::collection::vec(any::<usize>(), 40..120),
    ) {
        let words = check::messages(&[&english("low-tide"), ENGLISH]);
        let game = game("long-night", 5);
        let mut authority = table(&game, seed);
        for pick in picks {
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// The same for _Mistfall_, where the dead keep watch, some deaths go unseen, and the dead
    /// act by day.
    #[test]
    fn everything_in_mistfall_is_worded(
        seed in any::<u64>(),
        picks in prop::collection::vec(any::<usize>(), 40..120),
    ) {
        let words = check::messages(&[&english("low-tide"), ENGLISH]);
        let game = game("mistfall", 5);
        let mut authority = table(&game, seed);
        for pick in picks {
            for viewer in check::viewers(&authority) {
                let texts = check::texts(&authority.view(viewer), &authority.story(viewer));
                for text in texts {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let Some((by, answer)) = choose(&authority, pick) else { break };
            authority.answer(by, &answer).unwrap();
        }
    }

    /// A screen that follows along, one that drops out and comes back, and one that starts over
    /// all end up with the same view and story. Nobody is sent an update with nothing new.
    #[test]
    fn reconnecting_at_any_step_is_the_same_as_staying(
        seed in any::<u64>(),
        picks in prop::collection::vec((any::<usize>(), any::<bool>(), 0_u8..12), 1..50),
    ) {
        let game = game("werewolf", 5);
        let mut authority = table(&game, seed);
        let mut feeds = Feeds::new();
        let viewers = check::viewers(&authority);
        let mut stayed: BTreeMap<Viewer, Screen> = viewers
            .iter()
            .map(|v| (*v, Screen::new(feeds.join(&authority, *v, None, 1))))
            .collect();
        let mut dropped = stayed.clone();
        for (edition, (pick, back, other)) in (2..).zip(picks) {
            if other == 0 {
                // Now and then the Narrator goes back.
                let at = pick % (authority.log().batches().len() + 1);
                if let Some(batch) = authority.log().batches().get(at) {
                    let _ = authority.submit(Input::Rewind { by: Actor::Facilitator, to: batch.index });
                }
            } else if let Some((by, answer)) = choose(&authority, pick) {
                authority.answer(by, &answer).unwrap();
            }
            let sent = feeds.update(&authority, || edition);
            for (viewer, update) in sent {
                let screen = stayed.get_mut(&viewer).unwrap();
                let (view, lines) = (screen.last.view.clone(), screen.lines.clone());
                screen.receive(update);
                prop_assert!(view != screen.last.view || lines != screen.lines);
            }
            for viewer in &viewers {
                let screen = &stayed[viewer];
                prop_assert_eq!(&screen.last.view, &authority.view(*viewer));
                prop_assert_eq!(&screen.lines, &authority.story(*viewer));
                if back {
                    let returning = dropped.get_mut(viewer).unwrap();
                    let have = Some(returning.last.place);
                    returning.receive(feeds.join(&authority, *viewer, have, 0));
                    prop_assert_eq!(&returning.last.view, &screen.last.view);
                    prop_assert_eq!(&returning.lines, &screen.lines);
                }
            }
        }
    }

    /// Two nights with the same roles where people make different secret choices. While the nights
    /// look the same to someone, their view, prompts and story are the same too.
    #[test]
    fn a_players_screen_depends_only_on_what_they_may_see(
        one in prop::collection::vec(prop::collection::vec(0_usize..6, 5), 3),
        two in prop::collection::vec(prop::collection::vec(0_usize..6, 5), 3),
    ) {
        let game = game("werewolf", 5);
        let (mut a, mut b) = (night(&game), night(&game));
        for slot in 0..3 {
            for seat in 0..5 {
                for (play, choices) in [(&mut a, &one), (&mut b, &two)] {
                    let who = Viewer::Seat(SeatId(seat));
                    let prompt = play.prompt(who, "night-choice");
                    let answers = check::answers(&prompt);
                    let choice = choices[slot][usize::from(seat)];
                    play.answer(who, &prompt, answers[choice].clone());
                }
                same_to_anyone_who_cant_tell(&a.0, &b.0)?;
            }
            a.narrator("close-slot");
            b.narrator("close-slot");
            same_to_anyone_who_cant_tell(&a.0, &b.0)?;
            // Choices are secret, and so is a death until morning.
            if slot < 2 {
                prop_assert_eq!(a.0.view(Viewer::Public), b.0.view(Viewer::Public));
            }
        }
    }
}

fn same_to_anyone_who_cant_tell(a: &Authority<'_>, b: &Authority<'_>) -> Result<(), TestCaseError> {
    for viewer in check::viewers(a) {
        if viewer != Viewer::Truth && alike(&a.project(viewer), &b.project(viewer)) {
            prop_assert_eq!(a.view(viewer), b.view(viewer));
            prop_assert_eq!(a.story(viewer), b.story(viewer));
        }
    }
    Ok(())
}

/// Whether two projections show the same things in the same order.
fn alike(a: &Projection, b: &Projection) -> bool {
    match (a, b) {
        (Projection::Seat(a), Projection::Seat(b)) => {
            (a.seat, &a.phase, &a.seats, &a.events) == (b.seat, &b.phase, &b.seats, &b.events)
        }
        (Projection::Public(a), Projection::Public(b)) => {
            (&a.phase, &a.seats, &a.events) == (&b.phase, &b.seats, &b.events)
        }
        _ => false,
    }
}

/// The usual deal, on the first night.
fn night(game: &Game) -> Play<'_> {
    let mut play = Play(table(game, 1));
    play.narrator("start");
    play.deal();
    play.reveal();
    play
}

// One whole game ------------------------------------------------------------------------------

#[test]
fn a_whole_game_is_played_by_answering_prompts() {
    let game = game("werewolf", 5);
    let mut play = Play(table(&game, 1));
    play.narrator("start");
    play.deal();
    play.reveal();

    // Everyone has the same kind of prompt with the same choices, whoever is acting.
    let shape = |p: &Prompt| (p.id.clone(), p.label.clone(), p.kind.clone(), p.can_change);
    let shapes: BTreeSet<String> = (0..5)
        .map(|s| {
            let prompts = play.prompts(Viewer::Seat(SeatId(s)));
            assert_eq!(prompts.len(), 1);
            format!("{:?}", shape(&prompts[0]))
        })
        .collect();
    assert_eq!(shapes.len(), 1);

    play.picks(DEE, "night-choice", CAI);
    // A decoy's choice goes nowhere, and only its own screen changes.
    play.picks(FAY, "night-choice", CAI);
    play.narrator("close-slot");
    play.picks(ANA, "night-choice", ELI);
    play.narrator("close-slot");

    // Eli has been killed, which nobody but the Narrator knows until morning.
    assert!(play.table().seats[usize::from(ELI)].alive);
    let seer = play.prompt(Viewer::Seat(SeatId(CAI)), "night-choice");
    assert!(seer.accepts(&Answer::Seats(vec![SeatId(ELI)])));
    play.picks(CAI, "night-choice", ANA);
    play.narrator("close-slot");

    // Morning: Eli was the hunter, and takes Fay with them.
    assert!(!play.table().seats[usize::from(ELI)].alive);
    play.picks(ELI, "last-shot", FAY);
    assert_eq!(play.table().day, Some(1));
    play.narrator("advance");

    // Crafted answers stop at the prompt: someone publicly dead, or more than one player.
    for answer in [vec![SeatId(ELI)], vec![SeatId(CAI), SeatId(DEE)]] {
        let who = Viewer::Seat(SeatId(ANA));
        let answer = PromptAnswer {
            prompt: play.prompt(who, "vote").id,
            for_seat: None,
            answer: Answer::Seats(answer),
        };
        let refused = play.0.answer(who, &answer).unwrap_err();
        assert_eq!(refused.reason().as_str(), "bad-answer");
    }
    play.picks(ANA, "vote", CAI);
    play.picks(CAI, "vote", ANA);
    play.picks(DEE, "vote", ANA);
    let end = play.table();
    assert_eq!(end.status, Status::Ended);
    assert_eq!(end.winner.unwrap().as_str(), "village");
    assert_eq!(play.0.state().phase, PhaseStatus::Ended);

    let words = check::messages(&[&english("werewolf"), ENGLISH]);
    for (who, viewer) in [
        ("narrator", Viewer::Truth),
        ("cai", Viewer::Seat(SeatId(CAI))),
        ("public", Viewer::Public),
    ] {
        let story = play.0.story(viewer);
        for line in &story {
            assert_eq!(check::unworded(&line.text, &words), BTreeSet::new());
        }
        insta::assert_json_snapshot!(format!("story_{who}"), story);
    }
}

#[test]
fn the_narrator_can_answer_for_every_seat() {
    let game = game("werewolf", 5);
    let mut play = Play(table(&game, 1));
    play.narrator("start");
    play.deal();
    play.narrator("reveal");
    for seat in 0..5 {
        let seat = SeatId(seat);
        let prompt = play.prompt(Viewer::Seat(seat), "see-role");
        let answer = PromptAnswer {
            prompt: prompt.id,
            for_seat: Some(seat),
            answer: Answer::Acknowledge,
        };
        play.0.answer(Viewer::Truth, &answer).unwrap();
    }
    assert_eq!(play.table().phase.unwrap().to_string(), "night");
}

#[test]
fn a_deal_that_breaks_the_rules_is_pointed_out() {
    let game = game("werewolf", 5);
    let mut play = Play(table(&game, 1));
    play.narrator("start");
    for seat in 0..5 {
        let id = format!("assign-{seat}");
        let prompts = play.prompts(Viewer::Truth);
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let role = hushfire_engine::id::Name::new("werewolf").unwrap();
        play.answer(Viewer::Truth, &prompt, Answer::Options(vec![role]));
    }
    let narrator = play.0.view(Viewer::Truth).narrator.unwrap();
    assert_ne!(narrator.warnings, vec![]);
    let words = check::messages(&[&english("werewolf"), ENGLISH]);
    for warning in &narrator.warnings {
        assert_eq!(check::unworded(warning, &words), BTreeSet::new());
    }
}

/// Roles given by hand that can't go together can't be dealt around, so it isn't offered.
#[test]
fn dealing_at_random_is_offered_only_when_it_can_work() {
    let game = game("werewolf", 5);
    let mut play = Play(table(&game, 1));
    play.narrator("start");
    let mut give = |seat: u16, role: &'static str| {
        let prompts = play.prompts(Viewer::Truth);
        let id = format!("assign-{seat}");
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let role = hushfire_engine::id::Name::new(role).unwrap();
        play.answer(Viewer::Truth, &prompt, Answer::Options(vec![role]));
        let narrator = play.0.view(Viewer::Truth).narrator.unwrap();
        let offered = narrator.prompts.iter().any(|p| p.id.0 == "deal-roles");
        (offered, narrator.warnings)
    };
    assert_eq!(give(0, "seer"), (true, vec![]));
    let (offered, warnings) = give(1, "seer");
    assert!(!offered);
    let words = check::messages(&[&english("werewolf"), ENGLISH]);
    assert_eq!(warnings.len(), 1);
    assert_eq!(check::unworded(&warnings[0], &words), BTreeSet::new());
    // Putting it right brings it back.
    assert_eq!(give(1, "werewolf"), (true, vec![]));
}

#[test]
fn the_narrators_tools_are_in_every_phase_of_every_game() {
    let games = [
        game("werewolf", 5),
        game("low-tide", 5),
        game("long-night", 5),
        game("mistfall", 5),
    ];
    for game in games {
        for phase in &game.plan().phases {
            for tool in TOOLS {
                let used = phase.modules.iter().filter(|used| used.module == tool);
                assert_eq!(used.count(), 1, "{tool} in {}", phase.id);
            }
        }
    }
    let game = game("werewolf", 5);
    let mut play = Play(table(&game, 1));
    play.narrator("start");
    let note = play.prompt(Viewer::Truth, "note");
    assert!(matches!(note.kind, PromptKind::Write { .. }));
    // Players are never asked to write.
    for seat in 0..5 {
        let prompts = play.prompts(Viewer::Seat(SeatId(seat)));
        assert!(prompts.iter().all(|p| p.label.as_str() != "note"));
    }
}
