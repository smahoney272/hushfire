//! A death the Narrator keeps to tell themself (ADR 0185), through a whole night and the day after.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::Play;
use hushfire_board::Action;
use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::view::DeathNews;

const WOLF: u16 = 0;
const VILLAGER: u16 = 4;

/// Plays the night out, with the wolf going for the villager.
fn the_night_passes(play: &mut Play) {
    while play.phase() == "night" {
        let asked = play.seat(usize::from(WOLF)).you.prompts;
        for prompt in asked {
            if prompt.label.as_str() == "night-choice" && prompt.current.is_none() {
                play.answer(Some(WOLF), &prompt, Answer::Seats(vec![SeatId(VILLAGER)]));
            }
        }
        play.moves_on();
    }
}

#[test]
fn a_death_the_narrator_keeps_is_told_when_they_say_so() {
    let mut play = Play::at_discussion();
    while play.phase() != "night" {
        play.moves_on();
    }
    let by_hand = Action::SetNight {
        plans: None,
        deaths: Some(DeathNews::ByHand),
    };
    assert_eq!(play.act(by_hand), Outcome::Accepted);
    the_night_passes(&mut play);
    assert_eq!(play.alive(), [true; 5], "nobody's been told");
    let reveal = |seat| Action::RevealDeath { seat: SeatId(seat) };
    let not_now = Outcome::Refused {
        reason: name!("not-now"),
    };
    assert_eq!(play.act(reveal(WOLF)), not_now);
    assert_eq!(play.act(reveal(VILLAGER)), Outcome::Accepted);
    assert_eq!(play.alive(), [true, true, true, true, false]);
    assert_ne!(play.act(reveal(VILLAGER)), Outcome::Accepted);
}
