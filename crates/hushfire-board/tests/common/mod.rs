//! A whole game of Folk Werewolf on a board, played through its prompts.

#![allow(dead_code, reason = "each test file uses some of these")]

use hushfire_board::{Action, Board, Shown};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::screen::view::{Narrator, NarratorSeat};

pub(crate) const NOON: u32 = 1_800_000_000;
pub(crate) const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

/// A board and the time of day.
pub(crate) struct Play {
    pub(crate) board: Board,
    pub(crate) now: u32,
}

impl Play {
    pub(crate) fn start() -> Self {
        Self {
            board: Board::start("werewolf", 5, [7; 32], NOON).unwrap(),
            now: NOON,
        }
    }

    /// A game at its first discussion, with the seats dealt [`ROLES`] and nobody dead.
    pub(crate) fn at_discussion() -> Self {
        let mut play = Self::start();
        play.play_to_discussion();
        play
    }

    /// Deals [`ROLES`] and plays on to the first discussion, with nobody dead.
    pub(crate) fn play_to_discussion(&mut self) {
        for (seat, role) in ROLES.iter().enumerate() {
            let prompts = self.narrator().prompts;
            let id = format!("assign-{seat}");
            let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
            self.answer(
                None,
                &prompt,
                Answer::Options(vec![Name::new(*role).unwrap()]),
            );
        }
        self.tap("reveal");
        self.everyone_answers();
        while self.phase() != "discussion" {
            self.everyone_answers();
            self.moves_on();
        }
    }

    pub(crate) fn show(&self) -> Shown {
        self.board.show().unwrap()
    }

    pub(crate) fn narrator(&self) -> Narrator {
        self.show().update.view.narrator.unwrap()
    }

    pub(crate) fn seat(&self, seat: usize) -> NarratorSeat {
        self.narrator().seats[seat].clone()
    }

    pub(crate) fn phase(&self) -> String {
        let phase = self.show().update.view.table.phase;
        phase.map_or_else(String::new, |p| p.0.to_string())
    }

    pub(crate) fn alive(&self) -> Vec<bool> {
        let table = self.show().update.view.table;
        table.seats.iter().map(|s| s.alive).collect()
    }

    pub(crate) fn act(&mut self, action: Action) -> Outcome {
        self.board.act(action, self.now).unwrap()
    }

    pub(crate) fn answer(&mut self, for_seat: Option<u16>, prompt: &Prompt, answer: Answer) {
        let answer = PromptAnswer {
            prompt: prompt.id.clone(),
            for_seat: for_seat.map(SeatId),
            answer,
        };
        assert_eq!(self.act(Action::Answer(answer)), Outcome::Accepted);
    }

    /// Taps one of the Narrator's own buttons.
    pub(crate) fn tap(&mut self, label: &str) {
        let prompts = self.narrator().prompts;
        let prompt = prompts
            .iter()
            .find(|p| p.label.as_str() == label)
            .unwrap_or_else(|| panic!("no `{label}` in {prompts:?}"))
            .clone();
        self.answer(None, &prompt, Answer::Acknowledge);
    }

    /// Answers every player's prompts for them: roles are seen, and everyone else passes.
    pub(crate) fn everyone_answers(&mut self) {
        for seat in 0..5 {
            let prompts = self.seat(usize::from(seat)).you.prompts;
            for prompt in prompts {
                if prompt.current.is_none() && prompt.label.as_str() == "see-role" {
                    self.answer(Some(seat), &prompt, Answer::Acknowledge);
                }
            }
        }
    }

    /// Taps whatever moves the night or the phase on.
    pub(crate) fn moves_on(&mut self) {
        let prompts = self.narrator().prompts;
        let on = [
            "begin-waking",
            "close-slot",
            "end-night",
            "advance",
            "end-voting",
            "close-vote",
        ];
        let label = on
            .into_iter()
            .find(|label| prompts.iter().any(|p| p.label.as_str() == *label))
            .unwrap_or_else(|| panic!("nothing moves {} on: {prompts:?}", self.phase()));
        self.tap(label);
    }
}
