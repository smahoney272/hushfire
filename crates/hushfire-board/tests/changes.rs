//! Games of a setup with someone's own changes (`docs/adr/0102-setups-of-your-own.md`).
#![allow(clippy::unwrap_used, reason = "tests may panic")]

use std::collections::BTreeSet;

use hushfire_board::board::changed_limits;
use hushfire_board::catalog::{Entry, built_in};
use hushfire_board::{Action, Board, BoardError, Played, SetupChanges};
use hushfire_engine::id::SeatId;
use hushfire_engine::layers::Subject;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_games::changes::{ChangeProblem, change};
use hushfire_games::pack::setup_config;
use serde_json::{Value, json};

fn entry(game: &str) -> &'static Entry {
    built_in().unwrap().find(game).unwrap()
}

fn changes(said: Value) -> SetupChanges {
    serde_json::from_value(said).unwrap()
}

fn start(game: &str, seats: u16, seed: u8, said: &Value) -> Board {
    let played = Played {
        changes: changes(said.clone()),
        ..Played::default()
    };
    let mut board = Board::start_from(entry(game), seats, [seed; 32], 0, played).unwrap();
    let deal = PromptAnswer {
        prompt: PromptId("deal-roles".into()),
        answer: Answer::Acknowledge,
        for_seat: None,
    };
    let done = board.act(Action::Answer(deal), 0).unwrap();
    assert_eq!(done, Outcome::Accepted);
    board
}

/// Every seat's role, once they're dealt at random.
fn dealt(board: &Board, seats: u16) -> Vec<String> {
    let authority = board.authority().unwrap();
    let truth = &authority.state().truth;
    let seats = (0..seats).map(SeatId);
    let roles = seats.map(|seat| truth.get(Subject::Seat(seat), &hushfire_stdlib::setup::ROLE));
    roles
        .map(|role| role.unwrap().as_name().unwrap().to_string())
        .collect()
}

fn problems(game: &str, said: Value) -> BTreeSet<ChangeProblem> {
    let game = entry(game);
    let config = setup_config(game.pack(), game.setup()).unwrap();
    change(config, &changes(said)).unwrap_err()
}

#[test]
fn a_role_left_out_is_never_dealt() {
    let without = json!({ "without": ["seer", "hunter"] });
    for seed in 0..20 {
        let roles = dealt(&start("werewolf", 9, seed, &without), 9);
        for left_out in ["seer", "hunter"] {
            assert!(!roles.iter().any(|role| role == left_out), "{roles:?}");
        }
    }
}

#[test]
fn a_game_deals_the_counts_and_copies_it_was_given() {
    let counts = json!({
        "players": { "min": 6, "max": 8 },
        "counts": { "8": { "village": 5, "werewolves": 3 } },
        "copies": { "seer": 3, "protector": 3 },
        "without": ["villager"],
    });
    for seed in 0..10 {
        let roles = dealt(&start("werewolf", 8, seed, &counts), 8);
        let count = |id: &str| roles.iter().filter(|role| *role == id).count();
        assert_eq!(count("werewolf"), 3, "{roles:?}");
        assert_eq!(count("villager"), 0, "{roles:?}");
        assert!(count("seer") <= 3 && count("protector") <= 3, "{roles:?}");
    }
}

#[test]
fn a_setup_can_be_for_fewer_tables() {
    let small = changes(json!({
        "players": { "min": 5, "max": 6 },
        "without": ["villager"],
        "copies": { "seer": 2, "protector": 2 },
    }));
    let limits = changed_limits(entry("werewolf"), &small).unwrap();
    assert_eq!((limits.least, limits.most), (5, 6));
    let played = Played {
        changes: small,
        ..Played::default()
    };
    let refused = Board::start_from(entry("werewolf"), 7, [0; 32], 0, played);
    assert!(matches!(refused, Err(BoardError::Players(7))));
    let wide = problems("werewolf", json!({ "players": { "min": 5, "max": 40 } }));
    let (least, most) = (5, 40);
    assert_eq!(wide, [ChangeProblem::Players { least, most }].into());
}

#[test]
fn a_changed_game_opens_again_as_it_was_saved() {
    let board = start("low-tide", 8, 7, &json!({ "without": ["sleepwalker"] }));
    let again = Board::open(&board.save().unwrap()).unwrap();
    assert_eq!(dealt(&again, 8), dealt(&board, 8));
    let plain = start("low-tide", 8, 7, &json!({}));
    assert!(!plain.save().unwrap().contains("\"changes\""));
}

#[test]
fn what_a_setup_says_of_a_role_left_out_goes_with_it() {
    // The sleepwalker believes, the lanternkeeper is marked for, and the wisp is shown bluffs.
    for without in [
        json!({ "without": ["sleepwalker"] }),
        json!({ "without": ["lanternkeeper"] }),
        json!({ "without": ["hanger-on", "sleepwalker", "fen-hermit", "harpooner"],
                "counts": { "10": { "warden": 7, "wanderer": 0, "thrall": 2, "wisp": 1 },
                            "9": { "warden": 7, "wanderer": 0, "thrall": 1, "wisp": 1 },
                            "8": { "warden": 6, "wanderer": 0, "thrall": 1, "wisp": 1 },
                            "7": { "warden": 5, "wanderer": 0, "thrall": 1, "wisp": 1 },
                            "6": { "warden": 4, "wanderer": 0, "thrall": 1, "wisp": 1 } },
                "copies": { "netmender": 2 } }),
    ] {
        for seats in 5..=10 {
            start("low-tide", seats, 1, &without);
        }
    }
}

#[test]
fn changes_that_cant_be_played_say_why() {
    let why = |said| problems("werewolf", said);
    let id = |id: &str| serde_json::from_value(json!(id)).unwrap();
    assert!(
        why(json!({ "without": ["mobster"] })).contains(&ChangeProblem::UnknownRole(id("mobster")))
    );
    assert!(why(json!({ "copies": { "seer": 0 } })).contains(&ChangeProblem::NoCopies(id("seer"))));
    let four = json!({ "counts": { "4": { "village": 3, "werewolves": 1 } } });
    assert_eq!(why(four), [ChangeProblem::UnknownCount(4)].into());
    let total = json!({ "counts": { "5": { "village": 5, "werewolves": 1 } } });
    let players = 5;
    assert_eq!(
        why(total),
        [ChangeProblem::Total { players, total: 6 }].into()
    );
    // A game with no werewolves is over before it starts.
    let category = serde_json::from_value(json!("werewolves")).unwrap();
    let nobody = json!({ "counts": { "5": { "village": 5, "werewolves": 0 } } });
    assert_eq!(
        why(nobody),
        [ChangeProblem::Nobody { players, category }].into()
    );
    // Without villagers there are three roles for the village, one of each.
    let few = why(json!({ "without": ["villager"] }));
    assert!(few.contains(&ChangeProblem::TooFew(5)), "{few:?}");
}
