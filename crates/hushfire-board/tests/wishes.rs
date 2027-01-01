//! What players would rather be dealt ([ADR 0082](../../../docs/adr/0082-preferences-in-the-deal.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_board::{Action, Board, Played, Wish};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_engine::visibility::Viewer;
use hushfire_schema::pack::TeamId;

const NOON: u32 = 1_800_000_000;
const CAI: SeatId = SeatId(2);

fn wish(simple: bool, avoids: &[&str]) -> Wish {
    let avoids = avoids.iter().map(|team| TeamId(Name::new(*team).unwrap()));
    Wish {
        simple,
        avoids: avoids.collect(),
    }
}

fn start(wishes: &[(SeatId, Wish)], seed: u8) -> Result<Board, String> {
    let played = Played {
        wishes: wishes.iter().cloned().collect(),
        ..Played::default()
    };
    Board::start_played("werewolf", 7, [seed; 32], NOON, played).map_err(|e| e.to_string())
}

/// Deals the roles at random.
fn deal(board: &mut Board) {
    let (prompt, answer) = (PromptId("deal-roles".into()), Answer::Acknowledge);
    let done = board.act(
        Action::Answer(PromptAnswer {
            prompt,
            answer,
            for_seat: None,
        }),
        NOON,
    );
    assert_eq!(done.unwrap(), Outcome::Accepted);
}

fn role(board: &Board, seat: SeatId) -> String {
    let authority = board.authority().unwrap();
    let role = authority
        .state()
        .truth
        .get(Subject::Seat(seat), &hushfire_stdlib::setup::ROLE);
    role.unwrap().as_name().unwrap().to_string()
}

/// The Narrator is told whose wish the deal goes against, and nobody else learns anyone has one.
#[test]
fn only_the_narrator_is_told_what_someone_would_rather() {
    let anything = wish(true, &["village", "werewolves"]);
    let mut wished = start(&[(CAI, anything)], 3).unwrap();
    deal(&mut wished);
    let view = |board: &Board, viewer| board.authority().unwrap().view(viewer);
    let warnings = view(&wished, Viewer::Truth).narrator.unwrap().warnings;
    let about: Vec<&str> = warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(about, ["unwished-role"]);
    let seats = (0..7).map(|s| Viewer::Seat(SeatId(s)));
    for viewer in seats.chain([Viewer::Public]) {
        let seen = serde_json::to_string(&view(&wished, viewer)).unwrap();
        assert!(!seen.contains("unwished"), "{viewer:?}: {seen}");
        assert!(!seen.contains("rather"), "{viewer:?}: {seen}");
    }
}

#[test]
fn a_wish_makes_a_role_less_likely_and_never_impossible() {
    let complex = |wishes: &[(SeatId, Wish)]| {
        let dealt = (0..120).map(|seed| {
            let mut board = start(wishes, seed).unwrap();
            deal(&mut board);
            role(&board, CAI)
        });
        dealt
            .filter(|r| ["seer", "protector"].contains(&r.as_str()))
            .count()
    };
    let (anyone, simple) = (complex(&[]), complex(&[(CAI, wish(true, &[]))]));
    assert!(simple * 2 < anyone, "{simple} of {anyone}");
    assert!(simple > 0, "never");
}

#[test]
fn a_game_keeps_its_wishes_and_one_without_any_is_saved_as_before() {
    let mut board = start(&[(CAI, wish(true, &["werewolves"]))], 3).unwrap();
    deal(&mut board);
    let mut opened = Board::open(&board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap(), board.show().unwrap());
    // Dealing again after opening it goes the same way too.
    deal(&mut board);
    deal(&mut opened);
    assert_eq!(opened.show().unwrap(), board.show().unwrap());
    let saved = start(&[], 3).unwrap().save().unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved.get("wishes"), None);
}

#[test]
fn a_wish_about_nobody_or_no_team_is_refused() {
    for wrong in [(SeatId(7), wish(true, &[])), (CAI, wish(false, &["mafia"]))] {
        let refused = start(&[wrong], 3).unwrap_err();
        assert!(refused.contains("those wishes"), "{refused}");
    }
}
