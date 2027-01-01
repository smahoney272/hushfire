//! Playing Folk Werewolf by answering prompts. The sample screens use it too.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "test helpers may panic, and each user needs only some of them"
)]

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Name, SeatId};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::screen::view::Table;
use hushfire_engine::visibility::Viewer;

pub(crate) fn table(game: &Game, seed: u64) -> Authority<'_> {
    Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None)
}

pub(crate) const ANA: u16 = 0;
pub(crate) const CAI: u16 = 1;
pub(crate) const DEE: u16 = 2;
pub(crate) const ELI: u16 = 3;
pub(crate) const FAY: u16 = 4;

/// A table that answers prompts by their label, as a person would.
pub(crate) struct Play<'g>(pub(crate) Authority<'g>);

impl Play<'_> {
    pub(crate) fn prompts(&self, who: Viewer) -> Vec<Prompt> {
        let view = self.0.view(who);
        match who {
            Viewer::Truth => view.narrator.unwrap().prompts,
            _ => view.you.unwrap().prompts,
        }
    }

    pub(crate) fn prompt(&self, who: Viewer, label: &str) -> Prompt {
        self.prompts(who)
            .into_iter()
            .find(|p| p.label.as_str() == label)
            .unwrap_or_else(|| panic!("{who:?} has no prompt `{label}`"))
    }

    pub(crate) fn answer(&mut self, who: Viewer, prompt: &Prompt, answer: Answer) {
        let answer = PromptAnswer {
            prompt: prompt.id.clone(),
            for_seat: None,
            answer,
        };
        self.0.answer(who, &answer).unwrap();
    }

    pub(crate) fn narrator(&mut self, label: &str) {
        let prompt = self.prompt(Viewer::Truth, label);
        self.answer(Viewer::Truth, &prompt, Answer::Acknowledge);
    }

    pub(crate) fn picks(&mut self, seat: u16, label: &str, target: u16) {
        let who = Viewer::Seat(SeatId(seat));
        let prompt = self.prompt(who, label);
        self.answer(who, &prompt, Answer::Seats(vec![SeatId(target)]));
    }

    /// Deals Ana the werewolf, Cai the seer, Dee the protector, Eli the hunter and Fay a villager.
    pub(crate) fn deal(&mut self) {
        let roles = ["werewolf", "seer", "protector", "hunter", "villager"];
        for (seat, role) in roles.iter().enumerate() {
            let prompts = self.prompts(Viewer::Truth);
            let id = format!("assign-{seat}");
            let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
            let role = Name::new(*role).unwrap();
            self.answer(Viewer::Truth, &prompt, Answer::Options(vec![role]));
        }
    }

    pub(crate) fn reveal(&mut self) {
        self.narrator("reveal");
        for seat in [ANA, CAI, DEE, ELI, FAY] {
            self.confirms(seat);
        }
    }

    pub(crate) fn confirms(&mut self, seat: u16) {
        let who = Viewer::Seat(SeatId(seat));
        let prompt = self.prompt(who, "see-role");
        self.answer(who, &prompt, Answer::Acknowledge);
    }

    pub(crate) fn table(&self) -> Table {
        self.0.view(Viewer::Public).table
    }
}
