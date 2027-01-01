//! The end-of-game reveal: who sees it, and when
//! ([ADR 0079](../../../docs/adr/0079-the-end-of-game-reveal.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{NOON, Play, ROLES};
use hushfire_board::{Action, TeamId};
use hushfire_engine::engine::Rejection;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::name;
use hushfire_engine::screen::ALIVE;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::moments::Moment;
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_engine::screen::reveal::{Reveal, What};
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::view::Status;
use hushfire_engine::visibility::Viewer;

/// Everyone who watches the game: the players, the table and the Narrator.
fn viewers() -> impl Iterator<Item = Viewer> {
    let seats = (0..5).map(|seat| Viewer::Seat(SeatId(seat)));
    seats.chain([Viewer::Public, Viewer::Truth])
}

fn reveals(play: &Play) -> Vec<Option<Reveal>> {
    let authority = play.board.authority().unwrap();
    viewers().map(|v| authority.view(v).reveal).collect()
}

fn ended(play: &Play) -> bool {
    play.show().update.view.table.status == Status::Ended
}

/// A game the village has just won, as the Narrator marked the werewolf dead.
fn won() -> Play {
    let mut play = Play::at_discussion();
    let wolf = Action::SetAlive {
        seat: SeatId(0),
        alive: false,
    };
    assert_eq!(play.act(wolf), Outcome::Accepted);
    for _ in 0..20 {
        if ended(&play) {
            return play;
        }
        play.everyone_answers();
        play.moves_on();
    }
    panic!("still in {}", play.phase());
}

#[test]
fn nobody_sees_it_until_the_narrator_shows_it_and_then_everyone_sees_the_same() {
    let mut play = won();
    assert!(reveals(&play).iter().all(Option::is_none));
    play.tap("reveal-game");
    let all = reveals(&play);
    let first = all[0].clone().unwrap();
    assert!(all.iter().all(|r| r.as_ref() == Some(&first)));
    let roles: Vec<&Detail> = first.seats.iter().map(|s| &s.facts[0].value).collect();
    let dealt = ROLES.map(|role| Detail::Name(Name::new(role).unwrap()));
    assert_eq!(roles, dealt.iter().collect::<Vec<_>>());
    let wolf = &first.seats[0].story;
    assert!(
        wolf.iter()
            .any(|h| matches!(&h.what, What::Died { announced: Some(at) } if *at == h.when)),
        "{wolf:?}"
    );
    // It's shown once.
    let prompts = play.narrator().prompts;
    assert!(prompts.iter().all(|p| p.label.as_str() != "reveal-game"));
}

#[test]
fn only_the_narrator_can_show_it_and_only_once_its_over() {
    let play = Play::at_discussion();
    let ask = |play: &Play, by| {
        let mut authority = play.board.authority().unwrap();
        authority.submit(Input::Reveal { by }).err()
    };
    assert_eq!(ask(&play, Actor::Facilitator), Some(Rejection::NoSuchExit));
    let mut play = won();
    for by in [Actor::Host, Actor::Seat(SeatId(0))] {
        assert_eq!(ask(&play, by), Some(Rejection::NotAllowed));
    }
    let given = PromptAnswer {
        prompt: PromptId("reveal-game".to_owned()),
        for_seat: None,
        answer: Answer::Acknowledge,
    };
    let asked = play.board.answer(Viewer::Seat(SeatId(1)), &given, NOON);
    let reason = name!("prompt-closed");
    assert_eq!(asked.unwrap(), Outcome::Refused { reason });
    play.tap("reveal-game");
    assert_eq!(ask(&play, Actor::Facilitator), Some(Rejection::Ended));
}

#[test]
fn who_won_is_said_only_once_its_shown_and_not_after_going_back() {
    let mut play = won();
    assert_eq!(play.board.ending().unwrap(), None);
    play.tap("reveal-game");
    let ending = play.board.ending().unwrap().unwrap();
    let village = TeamId(name!("village"));
    assert_eq!(ending.sides, [village.clone()].into());
    // Everyone but the werewolf.
    let won: Vec<SeatId> = (1..5).map(SeatId).collect();
    let winners = ending.seats.iter().filter(|(_, ended)| ended.won);
    assert_eq!(winners.map(|(seat, _)| *seat).collect::<Vec<_>>(), won);
    let wolf = &ending.seats[&SeatId(0)];
    assert_eq!(wolf.role, Some(name!("werewolf")));
    assert_ne!(wolf.side, Some(village));
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.board.ending().unwrap(), None);
}

#[test]
fn going_back_after_it_goes_back_to_before_the_end() {
    let mut play = won();
    play.tap("reveal-game");
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert!(!ended(&play));
    assert!(reveals(&play).iter().all(Option::is_none));
}

#[test]
fn a_false_answer_from_the_narrator_is_shown_as_one() {
    let mut play = Play::at_discussion();
    let lie = Action::TellRole {
        seat: SeatId(1),
        about: SeatId(0),
        role: name!("villager"),
    };
    assert_eq!(play.act(lie), Outcome::Accepted);
    let mut play = {
        let wolf = Action::SetAlive {
            seat: SeatId(0),
            alive: false,
        };
        assert_eq!(play.act(wolf), Outcome::Accepted);
        while !ended(&play) {
            play.everyone_answers();
            play.moves_on();
        }
        play
    };
    play.tap("reveal-game");
    let seer = reveals(&play)[4].clone().unwrap().seats[1].story.clone();
    let lied = seer.iter().any(|h| {
        matches!(&h.what, What::Told(t) if !t.correct
            && t.told.value == Detail::Name(name!("villager"))
            && t.truth == Detail::Name(name!("werewolf"))
            && t.told.fact != ALIVE)
    });
    assert!(lied, "{seer:?}");
}

#[test]
fn a_game_is_looked_back_on_as_everyone_saw_it_and_without_a_written_word() {
    let mut play = won();
    assert!(play.board.recap().unwrap().is_none());
    play.tap("reveal-game");
    let recap = play.board.recap().unwrap().unwrap();
    let authority = play.board.authority().unwrap();
    assert_eq!(recap.view, authority.view(Viewer::Public));
    assert!(recap.lines.iter().all(|line| line.to.is_empty()));
    assert!(recap.texts.is_empty());

    let kept = play.board.without_words().unwrap();
    let kept = hushfire_board::Board::open(&kept).unwrap();
    assert_eq!(kept.saved().texts().count(), 0);
    assert_eq!(kept.recap().unwrap().unwrap(), recap);
}

#[test]
fn a_games_chapters_are_its_phases_in_order_and_then_its_reveal() {
    let mut play = won();
    assert!(play.board.chapters().unwrap().is_none());
    play.tap("reveal-game");
    let chapters = play.board.chapters().unwrap().unwrap();
    let times: Vec<u32> = play.board.saved().batches().map(|(_, at)| at).collect();
    assert!(chapters.iter().all(|c| times.contains(&c.at)));
    assert!(chapters.is_sorted_by_key(|c| c.at));
    // The reveal is last, and has no phase of its own.
    let (last, phases) = chapters.split_last().unwrap();
    assert!(last.when.is_none());
    let mut seen: Vec<_> = Vec::new();
    for when in phases.iter().map(|c| &c.when) {
        assert!(when.is_some() && !seen.contains(&when));
        seen.push(when);
    }
    // They're the same points in the game that its moments are at.
    let moments = play.board.moments().unwrap().unwrap();
    for moment in &moments {
        assert!(moment.when.is_none() || seen.contains(&&moment.when));
    }
}

#[test]
fn a_game_is_stepped_through_as_it_was_and_says_nothing_the_reveal_doesnt() {
    let mut play = won();
    assert!(play.board.moments().unwrap().is_none());
    play.tap("reveal-game");
    let moments = play.board.moments().unwrap().unwrap();
    let recap = play.board.recap().unwrap().unwrap();

    // Put together, the moments are the whole story and end at the table as it was left.
    let lines: Vec<_> = moments.iter().flat_map(|m| m.lines.clone()).collect();
    assert_eq!(lines, recap.lines);
    let last = moments.iter().rev().find_map(|m| m.table.clone()).unwrap();
    assert_eq!(last, recap.view.table);

    let reveal = recap.view.reveal.unwrap();
    for seat in &reveal.seats {
        let told = moments
            .iter()
            .flat_map(|m| m.told.iter().filter(|t| t.seat == seat.seat));
        let revealed = seat.story.iter().filter_map(|h| match &h.what {
            What::Told(told) => Some(told),
            _ => None,
        });
        assert!(told.map(|t| &t.what).eq(revealed));
    }

    // The wolf dies before the table is told, and the truth waits until every role is given out.
    let first = moments.iter().position(|m| m.truth.is_some()).unwrap();
    assert_ne!(moments[first].when, moments[0].when);
    let truly_dead = |m: &Moment| m.truth.iter().flatten().any(|s| !s.alive);
    let seen_dead = |m: &Moment| m.table.iter().flat_map(|t| &t.seats).any(|s| !s.alive);
    let (died, seen) = (
        moments.iter().position(truly_dead),
        moments.iter().position(seen_dead),
    );
    assert!(died.unwrap() <= seen.unwrap());
}

#[test]
fn how_long_anyone_had_and_what_was_undone_arent_in_the_moments() {
    let mut play = Play::at_discussion();
    let longer = Action::ExtraTime {
        seat: SeatId(1),
        percent: 100,
    };
    assert_eq!(play.act(longer), Outcome::Accepted);
    let dies = |seat| Action::SetAlive {
        seat: SeatId(seat),
        alive: false,
    };
    assert_eq!(play.act(dies(3)), Outcome::Accepted);
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.act(dies(0)), Outcome::Accepted);
    while !ended(&play) {
        play.everyone_answers();
        play.moves_on();
    }
    play.tap("reveal-game");
    let moments = play.board.moments().unwrap().unwrap();
    for moment in &moments {
        let table = moment.table.iter();
        assert!(
            table
                .clone()
                .all(|t| t.deadlines.is_empty() && t.paused.is_none())
        );
        assert!(
            table
                .flat_map(|t| &t.seats)
                .all(|s| s.alive || s.seat != SeatId(3))
        );
    }
    let lines: Vec<_> = moments.into_iter().flat_map(|m| m.lines).collect();
    assert_eq!(lines, play.board.recap().unwrap().unwrap().lines);
}
