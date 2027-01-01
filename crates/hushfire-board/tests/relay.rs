//! What the board relays to players' phones: each seat's own screen and nothing more, a copy on
//! the server that catches phones up, and answers given on a phone.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_board::{Action, Board, Relay};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::screen::check;
use hushfire_engine::screen::feed::Feed;
use hushfire_engine::screen::message::{Outcome, PromptAnswer, ViewUpdate};
use hushfire_engine::screen::phone::PhoneUse;
use hushfire_engine::screen::prompt::{Answer, Prompt, Standing};
use hushfire_engine::visibility::Viewer;

const NOON: u32 = 1_800_000_000;
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

/// A board, its relay, and the copies a server keeps of each viewer's feed.
struct Relayed {
    board: Board,
    relay: Relay,
    copies: BTreeMap<Viewer, Feed>,
    uses: Vec<PhoneUse>,
}

impl Relayed {
    fn start() -> Self {
        Self::used_for(&PhoneUse::ALL)
    }

    /// A game whose phones are only for `uses`.
    fn used_for(uses: &[PhoneUse]) -> Self {
        let mut relayed = Self {
            board: Board::start("werewolf", 5, [7; 32], NOON).unwrap(),
            relay: Relay::new([3; 32], uses.iter().copied().collect()),
            uses: uses.to_vec(),
            copies: BTreeMap::new(),
        };
        relayed.send();
        relayed
    }

    /// Sends what's changed, as the board does after each step, and checks every update is what
    /// that viewer may see. Returns who was sent something.
    fn send(&mut self) -> Vec<Viewer> {
        let sent = self.relay.update(&self.board).unwrap();
        let authority = self.board.authority().unwrap();
        for (viewer, update) in &sent {
            assert_ne!(*viewer, Viewer::Truth, "the truth is never relayed");
            match self.copies.get_mut(viewer) {
                Some(copy) => copy.follow(update).unwrap(),
                None => {
                    self.copies.insert(*viewer, Feed::copy(update).unwrap());
                }
            }
            let copy = &self.copies[viewer];
            let whole = copy.catch_up(None);
            if self.uses == PhoneUse::ALL {
                assert_eq!(whole.view, authority.view(*viewer), "{viewer:?}");
                assert_eq!(whole.lines, authority.story(*viewer), "{viewer:?}");
            }
            assert!(update.view.narrator.is_none(), "{viewer:?} sees no truth");
        }
        sent.into_iter().map(|(viewer, _)| viewer).collect()
    }

    fn act(&mut self, action: Action) {
        assert_eq!(self.board.act(action, NOON).unwrap(), Outcome::Accepted);
    }

    /// Deals the roles, as the Narrator does.
    fn deal(&mut self) {
        for (seat, role) in ROLES.iter().enumerate() {
            let narrator = self.board.show().unwrap().update.view.narrator.unwrap();
            let id = format!("assign-{seat}");
            let prompt = narrator.prompts.into_iter().find(|p| p.id.0 == id).unwrap();
            self.act(Action::Answer(PromptAnswer {
                prompt: prompt.id,
                for_seat: None,
                answer: Answer::Options(vec![Name::new(*role).unwrap()]),
            }));
        }
        let narrator = self.board.show().unwrap().update.view.narrator.unwrap();
        let reveal = narrator
            .prompts
            .into_iter()
            .find(|p| p.label.as_str() == "reveal")
            .unwrap();
        self.act(Action::Answer(PromptAnswer {
            prompt: reveal.id,
            for_seat: None,
            answer: Answer::Acknowledge,
        }));
    }

    /// The whole of what a phone for `viewer` would be given now.
    fn phone(&self, viewer: Viewer) -> ViewUpdate {
        self.copies[&viewer].catch_up(None)
    }
}

fn every_seat() -> Vec<Viewer> {
    (0..5).map(|n| Viewer::Seat(SeatId(n))).collect()
}

#[test]
fn every_seat_and_the_public_view_get_their_whole_story_first() {
    let relayed = Relayed::start();
    let mut expected = vec![Viewer::Public];
    expected.extend(every_seat());
    expected.sort();
    let have: Vec<Viewer> = relayed.copies.keys().copied().collect();
    assert_eq!(have, expected, "and never the truth");
}

#[test]
fn a_seat_is_sent_only_its_own_role_and_only_when_it_changes() {
    let mut relayed = Relayed::start();
    relayed.deal();
    let changed = relayed.send();
    // Every seat learns its own role, and nobody is sent the others'.
    for viewer in every_seat() {
        assert!(changed.contains(&viewer), "{viewer:?} was told their role");
        let Viewer::Seat(seat) = viewer else {
            unreachable!()
        };
        let phone = relayed.phone(viewer);
        let you = phone.view.you.unwrap();
        let own = ROLES[usize::from(seat.0)];
        assert_eq!(you.seat, seat);
        // Whatever a seat is told is about itself: nobody learns another's role from the deal.
        let about: Vec<_> = you.told.iter().map(|t| t.about).collect();
        assert!(
            about.iter().all(|a| *a == Subject::Seat(seat)),
            "{viewer:?} is told about {about:?}"
        );
        let said = serde_json::to_string(&you.told).unwrap();
        assert!(said.contains(own), "{viewer:?} is told {own}: {said}");
    }

    // Nothing more happened, so nobody is sent anything.
    assert_eq!(relayed.send(), vec![]);

    // The Narrator tells one seat something: only that seat hears.
    relayed.act(Action::TellRole {
        seat: SeatId(1),
        about: SeatId(0),
        role: Name::new("werewolf").unwrap(),
    });
    assert_eq!(relayed.send(), vec![Viewer::Seat(SeatId(1))]);
}

#[test]
fn an_answer_given_on_a_phone_counts_for_its_seat_alone() {
    let mut relayed = Relayed::start();
    relayed.deal();
    relayed.send();
    let viewer = Viewer::Seat(SeatId(2));
    let prompt = relayed
        .phone(viewer)
        .view
        .you
        .unwrap()
        .prompts
        .into_iter()
        .find(|p| p.label.as_str() == "see-role")
        .unwrap();
    let answer = PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer: Answer::Acknowledge,
    };
    let given = relayed.board.answer(viewer, &answer, NOON).unwrap();
    assert_eq!(given, Outcome::Accepted);
    let sent = relayed.send();
    assert!(sent.contains(&viewer), "{sent:?}");
    // A role that's been seen is no longer asked about, or shows the answer.
    let seen = |relayed: &Relayed, seat: u16| {
        let you = relayed.phone(Viewer::Seat(SeatId(seat))).view.you.unwrap();
        !you.prompts
            .iter()
            .any(|p| p.id == prompt.id && p.current.is_none())
    };
    assert!(seen(&relayed, 2), "seat 2 has seen its role");
    assert!(!seen(&relayed, 3), "seat 3 hasn't: the answer was seat 2's");
}

#[test]
fn a_seat_that_joins_is_relayed_from_its_whole_story() {
    let mut relayed = Relayed::start();
    relayed.deal();
    relayed.send();
    relayed.act(Action::Join {
        after: Some(SeatId(4)),
    });
    let sent = relayed.send();
    let newcomer = Viewer::Seat(SeatId(5));
    assert!(sent.contains(&newcomer), "{sent:?}");
    assert_eq!(relayed.phone(newcomer).lines_before, 0);
}

#[test]
fn a_phone_that_reconnects_to_the_board_catches_up_from_where_it_was() {
    let mut relayed = Relayed::start();
    let viewer = Viewer::Seat(SeatId(0));
    let had = relayed.phone(viewer).place;
    relayed.deal();
    relayed.send();
    let from_board = relayed
        .relay
        .catch_up(&relayed.board, viewer, Some(had))
        .unwrap()
        .unwrap();
    assert_eq!(from_board, relayed.copies[&viewer].catch_up(Some(had)));
    assert!(
        relayed
            .relay
            .catch_up(&relayed.board, Viewer::Truth, None)
            .unwrap()
            .is_none(),
        "the truth is never relayed"
    );
}

/// The Narrator's buttons that take the game to the end of a night.
const ONWARDS: [&str; 4] = ["begin-waking", "close-slot", "end-night", "advance"];

/// What anyone who glances at a phone could make out of a prompt: how it looks, and not what it says.
fn looks(prompt: &Prompt) -> String {
    let kind = serde_json::to_string(&prompt.kind).unwrap();
    format!(
        "{} {kind} {:?} {}",
        prompt.id.0,
        prompt.standing,
        prompt.pass.is_some()
    )
}

/// At a real table a phone that lit up or asked for a tap when the others didn't would give its player
/// away ([table.md section 7](../../../docs/design/table.md#7-in-person)).
#[test]
fn every_phone_is_sent_the_same_sequence_through_the_night() {
    let mut relayed = Relayed::start();
    relayed.deal();
    relayed.send();
    let mut asked = 0;
    for _ in 0..60 {
        // Everyone the game waits for answers, by day on their role and by night on whatever they're asked.
        for viewer in every_seat() {
            let Viewer::Seat(seat) = viewer else {
                unreachable!()
            };
            let you = relayed.phone(viewer).view.you.unwrap();
            let waiting = |p: &&Prompt| p.standing == Standing::Asked && p.current.is_none();
            if let Some(prompt) = you.prompts.iter().find(waiting) {
                let answer = PromptAnswer {
                    prompt: prompt.id.clone(),
                    for_seat: None,
                    answer: check::answers(prompt).swap_remove(0),
                };
                let outcome = relayed.board.answer(Viewer::Seat(seat), &answer, NOON);
                assert_eq!(outcome.unwrap(), Outcome::Accepted, "{seat:?}");
                relayed.send();
            }
        }
        let night = relayed.phone(Viewer::Public).view.table.night;
        if asked > 0 && night.is_none() {
            break;
        }
        let narrator = relayed.board.show().unwrap().update.view.narrator.unwrap();
        let button = |label: &&str| narrator.prompts.iter().find(|p| p.label.as_str() == *label);
        let Some(button) = ONWARDS.iter().find_map(button) else {
            let table = relayed.phone(Viewer::Public).view.table;
            let labels: Vec<_> = narrator.prompts.iter().map(|p| p.label.as_str()).collect();
            panic!("nothing moves {:?} on: {labels:?}", table.phase);
        };
        relayed.act(Action::Answer(PromptAnswer {
            prompt: button.id.clone(),
            for_seat: None,
            answer: Answer::Acknowledge,
        }));
        let told = relayed.send();
        let night = relayed.phone(Viewer::Public).view.table.night;
        if night.is_none_or(|night| night.planning) {
            continue;
        }
        for viewer in every_seat() {
            assert!(told.contains(&viewer), "{viewer:?} was sent nothing");
        }
        let screens: Vec<Vec<String>> = every_seat()
            .into_iter()
            .map(|viewer| {
                let you = relayed.phone(viewer).view.you.unwrap();
                you.prompts.iter().map(looks).collect()
            })
            .collect();
        assert!(screens.iter().all(|s| *s == screens[0]), "{screens:#?}");
        asked += screens[0].len();
    }
    assert!(asked >= 2, "the night asked every phone {asked} times");
}

/// Each use is off for every phone alike, and nothing it covers is anywhere in what's sent.
#[test]
fn a_phone_shows_only_what_phones_are_used_for() {
    for off in PhoneUse::ALL {
        let uses: Vec<_> = PhoneUse::ALL.into_iter().filter(|u| *u != off).collect();
        let mut relayed = Relayed::used_for(&uses);
        relayed.deal();
        relayed.send();
        for (seat, role) in ROLES.iter().enumerate() {
            let phone = relayed.phone(every_seat()[seat]);
            let you = phone.view.you.clone().unwrap();
            assert_eq!(you.by_hand, vec![off]);
            let sees = you.prompts.iter().any(|p| p.label.as_str() == "see-role");
            assert_eq!(sees, off != PhoneUse::Roles, "{off:?}");
            let said = serde_json::to_string(&you).unwrap();
            assert_eq!(
                said.contains(role),
                off != PhoneUse::Roles,
                "{off:?}: {said}"
            );
            // Nor does the story say it: the public one is the same for everyone.
            let private = phone.lines != relayed.phone(Viewer::Public).lines;
            let cut = matches!(off, PhoneUse::Roles | PhoneUse::Information);
            assert_eq!(private, !cut, "{off:?}");
        }
        assert_eq!(relayed.phone(Viewer::Public).view.you, None);
    }
}

/// Plays on until the public night is as `wanted`, with the Narrator answering for everyone.
fn play_until(relayed: &mut Relayed, wanted: impl Fn(&Relayed) -> bool) {
    for _ in 0..80 {
        relayed.send();
        if wanted(relayed) {
            return;
        }
        let narrator = relayed.board.show().unwrap().update.view.narrator.unwrap();
        let asked = narrator.seats.iter().find_map(|seat| {
            let waits = |p: &&Prompt| p.standing == Standing::Asked && p.current.is_none();
            Some((seat.seat, seat.you.prompts.iter().find(waits)?.clone()))
        });
        let (for_seat, prompt) = if let Some((seat, prompt)) = asked {
            (Some(seat), prompt)
        } else {
            let button =
                |label: &&str| narrator.prompts.iter().find(|p| p.label.as_str() == *label);
            (None, ONWARDS.iter().find_map(button).unwrap().clone())
        };
        let answer = check::answers(&prompt).swap_remove(0);
        relayed.act(Action::Answer(PromptAnswer {
            prompt: prompt.id,
            for_seat,
            answer,
        }));
    }
    panic!("it never came");
}

#[test]
fn without_abilities_no_phone_is_asked_anything_all_night() {
    let mut relayed =
        Relayed::used_for(&[PhoneUse::Roles, PhoneUse::Information, PhoneUse::Voting]);
    relayed.deal();
    let nights = std::cell::Cell::new(0);
    play_until(&mut relayed, |relayed| {
        if relayed.phone(Viewer::Public).view.table.night.is_none() {
            return nights.get() > 0;
        }
        nights.set(nights.get() + 1);
        for viewer in every_seat() {
            assert_eq!(relayed.phone(viewer).view.you.unwrap().prompts, vec![]);
        }
        false
    });
    assert!(nights.get() > 2);
}

#[test]
fn what_a_seer_learns_is_told_by_hand_without_information() {
    let seer = SeatId(1);
    let learnt = |uses: &[PhoneUse]| {
        let mut relayed = Relayed::used_for(uses);
        relayed.deal();
        let known = std::cell::Cell::new(0);
        play_until(&mut relayed, |relayed| {
            let narrator = relayed.board.show().unwrap().update.view.narrator.unwrap();
            known.set(narrator.seats[1].told.len());
            let told = &narrator.seats[1].told;
            told.iter().any(|t| t.told.about != Subject::Seat(seer))
        });
        let shown = relayed.relay.told(&relayed.board, seer).unwrap();
        let phone = relayed.phone(Viewer::Seat(seer));
        let you = phone.view.you.unwrap();
        assert_eq!(you.told.len(), shown.len(), "the board knows what it shows");
        let others = you.told.iter().filter(|t| t.about != Subject::Seat(seer));
        (others.count(), known.get() - shown.len())
    };
    assert_eq!(learnt(&PhoneUse::ALL), (1, 0));
    let without = [PhoneUse::Roles, PhoneUse::Abilities, PhoneUse::Voting];
    assert_eq!(learnt(&without), (0, 1));
}
