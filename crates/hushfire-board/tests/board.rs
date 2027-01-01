//! The in-person board: a whole game from its prompts, saving and opening, corrections and timers.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeMap;

use hushfire_board::board::{offered_games, player_limits};
use hushfire_board::catalog;
use hushfire_board::{Action, Board, BoardError, RunBy, Saved};
use hushfire_engine::id::{DeadlineId, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::view::{NarratorSeat, Status, View};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_schema::compile::Compiled;

use common::{NOON, Play};

#[test]
fn a_game_takes_as_many_players_as_its_setup_says() {
    for (game, least, most) in [("werewolf", 5, 15), ("low-tide", 5, 10)] {
        let limits = player_limits(catalog::built_in().unwrap().find(game).unwrap()).unwrap();
        assert_eq!((limits.least, limits.most), (least, most), "{game}");
        for seats in [least - 1, most + 1] {
            let refused = Board::start(game, seats, [0; 32], NOON).unwrap_err();
            assert!(matches!(refused, BoardError::Players(n) if n == seats));
        }
    }
}

#[test]
fn a_game_is_chosen_from_the_catalog_and_kept_with_the_save() {
    let unknown = Board::start("nonesuch", 5, [0; 32], NOON).unwrap_err();
    assert!(matches!(unknown, BoardError::UnknownGame(ref id) if id == "nonesuch"));

    let board = Board::start("low-tide", 7, [3; 32], NOON).unwrap();
    assert_eq!(board.game(), "low-tide");
    assert_eq!(board.show().unwrap().game, "low-tide");
    let opened = Board::open(&board.save().unwrap()).unwrap();
    assert_eq!(opened.game(), "low-tide");
    assert_eq!(opened.show().unwrap(), board.show().unwrap());
}

#[test]
fn a_game_saved_before_games_were_chosen_opens_as_werewolf() {
    let play = Play::start();
    let mut saved: serde_json::Value = serde_json::from_str(&play.board.save().unwrap()).unwrap();
    assert_eq!(saved["game"], "werewolf");
    saved.as_object_mut().unwrap().remove("game");
    let opened = Board::open(&saved.to_string()).unwrap();
    assert_eq!(opened.game(), "werewolf");
    assert_eq!(opened.show().unwrap(), play.show());
}

#[test]
fn an_instance_offers_the_games_it_enables_with_their_sizes() {
    let offered = offered_games(catalog::built_in().unwrap(), &["low-tide", "werewolf"]).unwrap();
    let sizes: Vec<_> = offered
        .iter()
        .map(|g| (g.id.as_str(), g.least, g.most))
        .collect();
    assert_eq!(sizes, [("low-tide", 5, 10), ("werewolf", 5, 15)]);
    let none: [&str; 0] = [];
    assert_eq!(
        offered_games(catalog::built_in().unwrap(), &none).unwrap()[0].id,
        "werewolf"
    );
}

#[test]
fn every_role_a_game_could_have_is_known_whoever_was_dealt_what() {
    let board = Board::start("werewolf", 5, [3; 32], NOON).unwrap();
    let found = board.roles().unwrap();
    let names: Vec<&str> = found.iter().map(Name::as_str).collect();
    for role in ["werewolf", "seer", "protector", "hunter", "villager"] {
        assert_eq!(names.iter().filter(|n| **n == role).count(), 1, "{role}");
    }
}

#[test]
fn a_game_opens_again_exactly_as_it_was_after_every_step() {
    let mut play = Play::at_discussion();
    play.now += 10;
    play.tap("advance");
    let saved = play.board.save().unwrap();
    let opened = Board::open(&saved).unwrap();
    assert_eq!(opened.show().unwrap(), play.show());
    assert_eq!(opened.save().unwrap(), saved);

    // It carries on the same way too.
    let mut opened = Play {
        board: opened,
        now: play.now,
    };
    for play in [&mut play, &mut opened] {
        let prompt = play.seat(1).you.prompts[0].clone();
        play.answer(Some(1), &prompt, Answer::Seats(vec![SeatId(0)]));
    }
    assert_eq!(opened.show(), play.show());
}

#[test]
fn a_saved_game_this_app_cant_read_says_why() {
    assert!(matches!(
        Board::open("not a game").unwrap_err(),
        BoardError::Save(_)
    ));
    let newer = r#"{"format": 2, "something": "new"}"#;
    assert!(matches!(
        Board::open(newer).unwrap_err(),
        BoardError::Format(2)
    ));
}

#[test]
fn going_back_undoes_one_step_at_a_time_but_never_the_start() {
    let mut play = Play::start();
    assert!(!play.show().can_undo);
    assert_eq!(
        play.act(Action::Undo),
        Outcome::Refused {
            reason: name!("not-now")
        }
    );
    let start = play.show().update.view;

    for (seat, alive) in [(2, false), (3, false)] {
        let seat = SeatId(seat);
        assert_eq!(
            play.act(Action::SetAlive { seat, alive }),
            Outcome::Accepted
        );
    }
    assert_eq!(play.alive(), [true, true, false, false, true]);
    for _ in 0..2 {
        assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    }
    assert!(!play.show().can_undo);
    assert_eq!(but_for_going_back(&play), start);
}

/// What the Narrator is shown, but for what's left to put right after going back.
fn but_for_going_back(play: &Play) -> View {
    let mut view = play.show().update.view;
    view.narrator.as_mut().unwrap().back = None;
    view
}

#[test]
fn changing_a_role_changes_its_team_and_tells_the_player_only_if_asked() {
    let mut play = Play::at_discussion();
    let told = play.seat(4).told.len();
    let change = |tell| Action::SetRole {
        seat: SeatId(4),
        role: name!("werewolf"),
        tell,
        team: None,
    };
    assert_eq!(play.act(change(false)), Outcome::Accepted);
    let truth = serde_json::to_string(&play.seat(4).facts).unwrap();
    assert!(
        truth.contains("werewolf") && truth.contains("werewolves"),
        "{truth}"
    );
    assert_eq!(play.seat(4).told.len(), told);

    assert_eq!(play.act(change(true)), Outcome::Accepted);
    assert_eq!(play.seat(4).told.len(), told + 2);
    for other in 0..4 {
        let you = serde_json::to_string(&play.seat(other).you).unwrap();
        assert!(!you.contains(r#"{"seat":4}"#), "seat {other}: {you}");
    }
}

#[test]
fn the_narrator_can_tell_one_player_a_role_true_or_not() {
    let mut play = Play::at_discussion();
    let before: Vec<_> = (0..5).map(|seat| play.seat(seat).you).collect();
    let tell = Action::TellRole {
        seat: SeatId(1),
        about: SeatId(4),
        role: name!("werewolf"),
    };
    assert_eq!(play.act(tell), Outcome::Accepted);
    let told = play.seat(1).told.last().unwrap().clone();
    assert_eq!(
        told.told.about,
        hushfire_engine::layers::Subject::Seat(SeatId(4))
    );
    assert!(!told.correct);
    for seat in [0, 2, 3, 4] {
        assert_eq!(play.seat(seat).you, before[seat], "only seat 1 heard it");
    }
}

#[test]
fn a_role_the_pack_doesnt_have_changes_nothing() {
    let mut play = Play::start();
    let before = play.board.save().unwrap();
    let outcome = play.act(Action::SetRole {
        seat: SeatId(0),
        role: name!("dragon"),
        tell: true,
        team: None,
    });
    assert_eq!(
        outcome,
        Outcome::Refused {
            reason: name!("bad-answer")
        }
    );
    assert_eq!(play.board.save().unwrap(), before);
}

#[test]
fn the_timer_keeps_the_time_left_through_pauses_and_restarts() {
    let mut play = Play::at_discussion();
    let timer = |play: &Play| play.show().timer.unwrap();
    assert_eq!(timer(&play).ends_at, Some(NOON + 300));

    play.now += 100;
    play.tap("pause");
    assert_eq!((timer(&play).left, timer(&play).ends_at), (200, None));
    play.now += 1000;
    play.tap("extend");
    assert_eq!((timer(&play).left, timer(&play).ends_at), (260, None));
    play.tap("resume");
    assert_eq!(timer(&play).ends_at, Some(play.now + 260));

    let opened = Board::open(&play.board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap().timer, Some(timer(&play)));

    play.now += 60;
    play.tap("restart");
    assert_eq!(timer(&play).ends_at, Some(play.now + 300));
}

#[test]
fn time_running_out_moves_the_game_on_and_going_back_gives_a_minute() {
    let mut play = Play::at_discussion();
    play.now += 300;
    let time_up = Action::TimeUp {
        deadline: DeadlineId(name!("day-timer")),
    };
    assert_eq!(play.act(time_up.clone()), Outcome::Accepted);
    assert_eq!(play.phase(), "voting");
    assert_eq!(play.show().timer, None);
    assert!(
        matches!(play.act(time_up), Outcome::Refused { .. }),
        "the phase has no such deadline"
    );

    play.now += 20;
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.phase(), "discussion");
    assert_eq!(play.show().timer.unwrap().ends_at, Some(play.now + 60));
}

/// The Narrator starts a countdown for Ana, Ben and Cai.
fn countdown(play: &mut Play) {
    let find = |play: &Play, label: &str| {
        let prompts = play.narrator().prompts;
        prompts
            .into_iter()
            .find(|p| p.label.as_str() == label)
            .unwrap()
    };
    let kind = find(play, "choice-kind");
    play.answer(None, &kind, Answer::Options(vec![name!("countdown")]));
    let who = find(play, "choice-who");
    let seats = (0..3).map(SeatId).collect();
    play.answer(None, &who, Answer::Seats(seats));
}

#[test]
fn a_countdown_is_timed_beside_the_day_and_reveals_the_pointing_when_it_runs_out() {
    let mut play = Play::at_discussion();
    play.now += 100;
    countdown(&mut play);
    let ends: Vec<_> = play
        .board
        .timers()
        .into_iter()
        .map(|t| (t.id.0.to_string(), t.ends_at))
        .collect();
    assert_eq!(
        ends,
        [
            ("choice-countdown".to_owned(), Some(play.now + 20)),
            ("day-timer".to_owned(), Some(NOON + 300)),
        ]
    );
    let countdown_timer = play.show().timer.unwrap();
    assert_eq!(
        countdown_timer.id.0.as_str(),
        "choice-countdown",
        "it ends first"
    );

    // Saved and opened again, the board still times both.
    let opened = Board::open(&play.board.save().unwrap()).unwrap();
    assert_eq!(opened.timers(), play.board.timers());

    play.now += 20;
    let time_up = Action::TimeUp {
        deadline: countdown_timer.id,
    };
    assert_eq!(play.act(time_up.clone()), Outcome::Accepted);
    let keys: Vec<String> = play
        .show()
        .update
        .lines
        .iter()
        .map(|l| l.text.key.clone())
        .collect();
    assert!(keys.iter().any(|k| k.starts_with("pointing-")), "{keys:?}");
    assert_eq!(play.phase(), "discussion", "the day goes on");
    assert_eq!(play.show().timer.unwrap().id.0.as_str(), "day-timer");
    assert!(matches!(play.act(time_up), Outcome::Refused { .. }));
}

#[test]
fn going_back_gives_back_the_time_since() {
    let mut play = Play::at_discussion();
    play.now += 100;
    play.tap("advance");
    play.now += 50;
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.show().timer.unwrap().ends_at, Some(play.now + 200));
}

#[test]
fn a_whole_game_ends_with_a_winner() {
    let mut play = Play::at_discussion();
    play.tap("advance");
    for seat in 0..5 {
        let prompt = play.seat(usize::from(seat)).you.prompts[0].clone();
        play.answer(Some(seat), &prompt, Answer::Seats(vec![SeatId(0)]));
    }
    if play.phase() == "voting" {
        play.tap("close");
    }
    let table = play.show().update.view.table;
    assert_eq!(table.status, Status::Ended);
    assert_eq!(table.winner, Some(name!("village")));
    assert!(
        play.show().can_undo,
        "a slip in the last vote can be put right"
    );
    let saved = play.board.save().unwrap();
    assert!(saved.len() < 400_000, "{} bytes", saved.len());
}

#[test]
fn going_back_over_something_else_leaves_the_timer_alone() {
    let mut play = Play::at_discussion();
    let ends = play.show().timer.unwrap().ends_at;
    play.now += 20;
    let dead = Action::SetAlive {
        seat: SeatId(1),
        alive: false,
    };
    assert_eq!(play.act(dead), Outcome::Accepted);
    play.now += 20;
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.show().timer.unwrap().ends_at, ends);
}

#[test]
fn pausing_stops_every_timer_and_answer_until_the_game_carries_on() {
    let mut play = Play::at_discussion();
    let timer = |play: &Play| play.show().timer.unwrap();
    play.now += 100;
    assert_eq!(play.act(Action::Pause), Outcome::Accepted);
    assert_eq!((timer(&play).left, timer(&play).ends_at), (200, None));
    assert_eq!(play.show().update.view.table.paused, Some(name!("asked")));
    let paused = Outcome::Refused {
        reason: name!("paused"),
    };
    let time_up = Action::TimeUp {
        deadline: DeadlineId(name!("day-timer")),
    };
    assert_eq!(play.act(time_up), paused);
    assert_eq!(play.act(Action::Pause), paused);

    // A correction still works.
    let dead = Action::SetAlive {
        seat: SeatId(1),
        alive: false,
    };
    assert_eq!(play.act(dead), Outcome::Accepted);

    play.now += 1000;
    let opened = Board::open(&play.board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap(), play.show());
    assert_eq!(play.act(Action::Resume), Outcome::Accepted);
    assert_eq!(timer(&play).ends_at, Some(play.now + 200));
    assert_eq!(play.show().update.view.table.paused, None);
    assert!(matches!(play.act(Action::Resume), Outcome::Refused { .. }));
}

#[test]
fn a_timer_paused_by_itself_stays_paused_when_the_game_carries_on() {
    let mut play = Play::at_discussion();
    play.now += 100;
    play.tap("pause");
    assert_eq!(play.act(Action::Pause), Outcome::Accepted);
    play.now += 10;
    assert_eq!(play.act(Action::Resume), Outcome::Accepted);
    let timer = play.show().timer.unwrap();
    assert_eq!((timer.left, timer.ends_at), (200, None));
}

/// Moving the timer would show every player that something hidden had been corrected.
#[test]
fn going_back_past_a_pause_keeps_the_game_and_its_timer_as_they_are() {
    let dead = |seat| Action::SetAlive { seat, alive: false };
    let mut play = Play::at_discussion();
    let ends = play.show().timer.unwrap().ends_at.unwrap();
    play.now += 20;
    assert_eq!(play.act(dead(SeatId(1))), Outcome::Accepted);
    play.now += 20;
    assert_eq!(play.act(Action::Pause), Outcome::Accepted);
    let before = play.show();
    play.now += 20;
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.show().timer, before.timer);
    assert_eq!(play.show().update.view.table.paused, Some(name!("asked")));

    // A correction while it's paused, undone once it's not.
    assert_eq!(play.act(dead(SeatId(2))), Outcome::Accepted);
    assert_eq!(play.act(Action::Resume), Outcome::Accepted);
    assert_eq!(play.show().timer.unwrap().ends_at, Some(ends + 20));
    play.now += 5;
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.show().update.view.table.paused, None);
    assert_eq!(play.show().timer.unwrap().ends_at, Some(ends + 20));
}

#[test]
fn a_game_goes_back_together_from_its_batches() {
    let play = Play::at_discussion();
    let saved = play.board.saved();
    let mut parts = Saved::parse(&saved.without_batches().unwrap()).unwrap();
    assert_eq!(parts.batches().count(), 0);
    for (batch, time) in saved.batches() {
        parts.push(batch.clone(), time).unwrap();
    }
    let opened = Board::resume(parts).unwrap();
    assert_eq!(opened.save().unwrap(), play.board.save().unwrap());
}

#[test]
fn players_answer_only_for_themselves() {
    let mut play = Play::at_discussion();
    play.tap("advance");
    let vote = play.seat(0).you.prompts[0].clone();
    let mut given = PromptAnswer {
        prompt: vote.id,
        for_seat: Some(SeatId(0)),
        answer: Answer::Seats(vec![SeatId(1)]),
    };
    let now = play.now;
    let mut answer = |by, given: &PromptAnswer| play.board.answer(by, given, now).unwrap();
    for other in [Viewer::Seat(SeatId(1)), Viewer::Public] {
        assert_ne!(answer(other, &given), Outcome::Accepted);
    }
    given.for_seat = None;
    assert_eq!(answer(Viewer::Seat(SeatId(0)), &given), Outcome::Accepted);
}

#[test]
fn debug_output_keeps_the_secrets_out() {
    // The game's id isn't a secret, but its roles and its seed are.
    let mut play = Play::at_discussion();
    let action = note(&play, "Dee hesitated");
    assert_eq!(play.act(action), Outcome::Accepted);
    let text = format!("{:?}", play.board.saved());
    assert!(text.contains("game: \"werewolf\""), "{text}");
    assert!(!text.contains("seer") && !text.contains("seed"), "{text}");
    // Nor anyone's written words.
    assert!(!text.contains("hesitated"), "{text}");
}

#[test]
fn going_back_over_a_correction_undoes_all_of_it() {
    let seat = SeatId(1);
    let werewolf = || Name::new("werewolf").unwrap();
    let role = |tell| Action::SetRole {
        seat,
        role: werewolf(),
        tell,
        team: None,
    };
    let corrections = [
        Action::SetAlive { seat, alive: false },
        role(false),
        role(true),
        Action::TellRole {
            seat,
            about: seat,
            role: werewolf(),
        },
    ];
    let mut play = Play::at_discussion();
    let seen = but_for_going_back;
    let before = seen(&play);
    for correction in &corrections {
        assert_eq!(play.act(correction.clone()), Outcome::Accepted);
        assert_ne!(seen(&play), before, "{correction:?}");
        assert_eq!(play.act(Action::Undo), Outcome::Accepted);
        assert_eq!(seen(&play), before, "{correction:?}");
    }

    // One after another, each is its own step.
    let mut steps = vec![before];
    for correction in &corrections {
        play.act(correction.clone());
        steps.push(seen(&play));
    }
    for step in steps.iter().rev().skip(1) {
        play.act(Action::Undo);
        assert_eq!(seen(&play), *step);
    }
}

/// The Narrator's note prompt, and an answer to it.
fn note(play: &Play, words: &str) -> Action {
    let prompts = play.narrator().prompts;
    let prompt = prompts.iter().find(|p| p.label.as_str() == "note").unwrap();
    Action::Answer(PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer: Answer::Text(words.to_owned()),
    })
}

/// The stored text the Narrator's last story line mentions.
fn last_noted(play: &Play) -> String {
    let lines = play.show().update.lines;
    let line = lines.iter().rev().find(|l| l.text.key == "noted").unwrap();
    match line.text.details.get(&name!("words")) {
        Some(Detail::FreeText(id)) => id.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_note_is_kept_outside_the_log_and_shown_to_the_narrator() {
    let mut play = Play::at_discussion();
    let action = note(&play, "Dee hesitated before voting");
    assert_eq!(play.act(action), Outcome::Accepted);

    let id = last_noted(&play);
    let texts = play.show().update.texts;
    assert_eq!(
        texts,
        BTreeMap::from([(id.clone(), "Dee hesitated before voting".to_owned())])
    );
    // The log names the words only by their identifier.
    let saved = play.board.save().unwrap();
    let log = serde_json::to_string(&Saved::parse(&saved).unwrap().batches().collect::<Vec<_>>())
        .unwrap();
    assert!(!log.contains("hesitated"), "{log}");
    // And they're kept with the game, so they're there after it's opened again.
    let opened = Board::open(&saved).unwrap();
    assert_eq!(opened.show().unwrap().update.texts, texts);
}

#[test]
fn a_refused_note_keeps_nothing() {
    let mut play = Play::at_discussion();
    let before = play.board.save().unwrap();
    let action = note(&play, &"x".repeat(501));
    assert_eq!(
        play.act(action),
        Outcome::Refused {
            reason: name!("bad-answer")
        }
    );
    assert_eq!(play.board.save().unwrap(), before);
}

#[test]
fn a_texts_identifier_says_nothing_about_how_much_has_happened() {
    let mut play = Play::at_discussion();
    let mut ids = Vec::new();
    for words in ["one", "two"] {
        let action = note(&play, words);
        assert_eq!(play.act(action), Outcome::Accepted);
        ids.push(last_noted(&play).parse::<u64>().unwrap());
    }
    let batches = u64::try_from(
        Saved::parse(&play.board.save().unwrap())
            .unwrap()
            .batches()
            .count(),
    )
    .unwrap();
    assert_ne!(ids[0] + 1, ids[1], "{ids:?}");
    assert!(ids.iter().all(|id| *id > batches), "{ids:?}");
    // Every identifier stays exact in JavaScript.
    assert!(ids.iter().all(|id| *id < 1 << 53), "{ids:?}");
}

#[test]
fn texts_are_forgotten_thirty_days_after_they_were_written() {
    let mut play = Play::at_discussion();
    let action = note(&play, "Dee hesitated");
    assert_eq!(play.act(action), Outcome::Accepted);
    let id = last_noted(&play);

    assert!(!play.board.forget(NOON + 30 * 24 * 60 * 60));
    assert_eq!(
        play.show().update.texts.len(),
        1,
        "30 days to the second still keeps it"
    );
    assert!(play.board.forget(NOON + 30 * 24 * 60 * 60 + 1));
    assert!(play.show().update.texts.is_empty());
    assert!(!play.board.saved().texts().any(|_| true));
    // The story still says a note was written: the screen says its words are gone.
    assert_eq!(last_noted(&play), id);
}

#[test]
fn saves_from_before_texts_still_open() {
    let play = Play::start();
    let saved = play.board.save().unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&saved).unwrap();
    json.as_object_mut().unwrap().remove("texts");
    let opened = Board::open(&json.to_string()).unwrap();
    assert!(opened.show().unwrap().update.texts.is_empty());
}

/// The seats at the table, in the order they sit.
fn order(play: &Play) -> Vec<u16> {
    let table = play.show().update.view.table;
    table.seats.iter().map(|s| s.seat.0).collect()
}

#[test]
fn the_narrator_seats_someone_new_where_they_sit() {
    let mut play = Play::at_discussion();
    let join = Action::Join {
        after: Some(SeatId(2)),
    };
    assert_eq!(play.act(join), Outcome::Accepted);
    assert_eq!(order(&play), [0, 1, 2, 5, 3, 4]);
    // The newcomer has no role until the Narrator gives them one.
    let newcomer = play.seat(3);
    assert_eq!(newcomer.seat, SeatId(5));
    let role = |seat: &NarratorSeat| {
        seat.facts
            .iter()
            .find(|f| f.fact.0.as_str() == "role")
            .cloned()
    };
    assert_eq!(role(&newcomer), None);
    let give = Action::SetRole {
        seat: SeatId(5),
        role: Name::new("villager").unwrap(),
        tell: true,
        team: None,
    };
    assert_eq!(play.act(give), Outcome::Accepted);
    assert!(role(&play.seat(3)).is_some());

    // The game saves and opens with them in place.
    let opened = Board::resume(Saved::parse(&play.board.save().unwrap()).unwrap()).unwrap();
    let seats = opened.show().unwrap().update.view.table.seats;
    assert_eq!(
        seats.iter().map(|s| s.seat.0).collect::<Vec<_>>(),
        [0, 1, 2, 5, 3, 4]
    );
}

#[test]
fn a_seat_leaves_moves_and_each_change_goes_back_on_its_own() {
    let mut play = Play::at_discussion();
    let leave = Action::Leave { seat: SeatId(1) };
    assert_eq!(play.act(leave.clone()), Outcome::Accepted);
    assert_eq!(order(&play), [0, 2, 3, 4]);
    // A seat that's gone can't leave again, or be moved.
    assert_ne!(play.act(leave), Outcome::Accepted);
    let moving = |seat, after: Option<u16>| Action::Move {
        seat: SeatId(seat),
        after: after.map(SeatId),
    };
    assert_ne!(play.act(moving(1, Some(3))), Outcome::Accepted);
    assert_eq!(play.act(moving(0, Some(3))), Outcome::Accepted);
    assert_eq!(order(&play), [2, 3, 0, 4]);
    assert_eq!(play.act(moving(4, None)), Outcome::Accepted);
    assert_eq!(order(&play), [4, 2, 3, 0]);

    for before in [vec![2, 3, 0, 4], vec![0, 2, 3, 4], vec![0, 1, 2, 3, 4]] {
        assert_eq!(play.act(Action::Undo), Outcome::Accepted);
        assert_eq!(order(&play), before);
    }
}

/// A game at its first discussion whose setup has one drop-in role, `drifter`, on the village's
/// team by default, as a pack listing one would compile.
fn with_a_drop_in() -> Play {
    let play = Play::at_discussion();
    let mut saved: serde_json::Value = serde_json::from_str(&play.board.save().unwrap()).unwrap();
    let mut pack: serde_json::Value =
        serde_json::from_str(saved["pack"].as_str().unwrap()).unwrap();
    let village = pack["roles"]["villager"].clone();
    pack["roles"]["drifter"] = village;
    let setup = saved["setup"].as_str().unwrap().to_owned();
    pack["setups"][&setup]["drop-ins"] = serde_json::json!(["drifter"]);
    saved["pack"] = serde_json::Value::String(pack.to_string());
    Play {
        board: Board::open(&saved.to_string()).unwrap(),
        now: play.now,
    }
}

#[test]
fn the_narrator_gives_a_newcomer_a_drop_in_role_and_chooses_their_side() {
    let mut play = with_a_drop_in();
    let shown = play.show();
    let drop_ins: Vec<(&str, &str)> = shown
        .drop_ins
        .iter()
        .map(|d| (d.role.as_str(), d.team.as_str()))
        .collect();
    assert_eq!(drop_ins, [("drifter", "village")]);
    assert!(
        shown.teams.iter().any(|t| t.as_str() == "werewolves"),
        "{:?}",
        shown.teams
    );

    assert_eq!(play.act(Action::Join { after: None }), Outcome::Accepted);
    let give = |team: &str| Action::SetRole {
        seat: SeatId(5),
        role: Name::new("drifter").unwrap(),
        tell: true,
        team: Some(Name::new(team).unwrap()),
    };
    assert_ne!(play.act(give("nobody")), Outcome::Accepted);
    assert_eq!(play.act(give("werewolves")), Outcome::Accepted);
    let newcomer = play.seat(0);
    let fact = |name: &str| {
        newcomer
            .facts
            .iter()
            .find(|f| f.fact.0.as_str() == name)
            .map(|f| f.value.clone())
    };
    assert_eq!(fact("role"), Some(Detail::Name(name!("drifter"))));
    assert_eq!(fact("team"), Some(Detail::Name(name!("werewolves"))));
    // They're told both, and it all goes back as one step.
    assert_eq!(newcomer.told.len(), 2);
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert!(
        play.seat(0)
            .facts
            .iter()
            .all(|f| f.fact.0.as_str() != "role")
    );
}

/// The facts `viewer` knows about `seat`, by name.
fn known_about(play: &Play, viewer: Viewer, seat: u16) -> Vec<(String, Value)> {
    let authority = play.board.authority().unwrap();
    let known = match authority.project(viewer) {
        Projection::Seat(view) => view.known,
        Projection::Public(view) => view.known,
        Projection::Truth(_) => panic!("not a player's view"),
    };
    known
        .into_iter()
        .filter(|k| k.about == Subject::Seat(SeatId(seat)))
        .map(|k| (k.fact.0.as_str().to_owned(), k.value))
        .collect()
}

#[test]
fn a_drop_in_role_is_told_to_the_whole_table_and_its_side_stays_secret() {
    let mut play = with_a_drop_in();
    assert_eq!(play.act(Action::Join { after: None }), Outcome::Accepted);
    let give = |role: &str| Action::SetRole {
        seat: SeatId(5),
        role: Name::new(role).unwrap(),
        tell: true,
        team: Some(Name::new("werewolves").unwrap()),
    };
    assert_eq!(play.act(give("drifter")), Outcome::Accepted);

    // Every player, and anyone watching, learns the newcomer's role, and none of them its side.
    let public = [("drop-in-role".to_owned(), Value::Name(name!("drifter")))];
    for viewer in [
        Viewer::Seat(SeatId(0)),
        Viewer::Seat(SeatId(3)),
        Viewer::Public,
    ] {
        assert_eq!(known_about(&play, viewer, 5), public, "{viewer:?}");
    }
    // The newcomer learns both, as before.
    let own = known_about(&play, Viewer::Seat(SeatId(5)), 5);
    assert!(own.contains(&public[0]), "{own:?}");
    assert!(
        own.contains(&("team".to_owned(), Value::Name(name!("werewolves")))),
        "{own:?}"
    );

    // Going back takes the announcement back with the role, in one step.
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(known_about(&play, Viewer::Public, 5), []);
    assert_eq!(play.seat(0).told.len(), 0);
}

#[test]
fn a_role_that_isnt_a_drop_in_is_told_to_nobody_else() {
    let mut play = with_a_drop_in();
    assert_eq!(play.act(Action::Join { after: None }), Outcome::Accepted);
    let give = Action::SetRole {
        seat: SeatId(5),
        role: Name::new("villager").unwrap(),
        tell: true,
        team: None,
    };
    assert_eq!(play.act(give), Outcome::Accepted);
    for viewer in [Viewer::Seat(SeatId(0)), Viewer::Public] {
        assert_eq!(known_about(&play, viewer, 5), [], "{viewer:?}");
    }
}

/// A _Mistfall_ game at its second day, where the Mist-weaver (seat 3) smothered the Mudlark
/// (seat 2) in the night: dead, with the table and the Mudlark seeing her alive.
fn mistfall_with_a_hidden_death() -> Play {
    let roles = [
        "vigil-keeper",
        "wardwife",
        "mudlark",
        "mist-weaver",
        "corpse-candle",
    ];
    let mut play = Play {
        board: Board::start("mistfall", 5, [7; 32], NOON).unwrap(),
        now: NOON,
    };
    for (seat, role) in roles.iter().enumerate() {
        let id = format!("assign-{seat}");
        let prompt = play
            .narrator()
            .prompts
            .into_iter()
            .find(|p| p.id.0 == id)
            .unwrap();
        play.answer(
            None,
            &prompt,
            Answer::Options(vec![Name::new(*role).unwrap()]),
        );
    }
    play.tap("reveal");
    play.everyone_answers();
    // The first night, a day with nobody drowned, then the second night.
    let mut days = 0;
    loop {
        match play.phase().as_str() {
            "day" if days == 1 => break,
            "day" => {
                days += 1;
                play.tap("end-voting");
            }
            "night" => {
                if days == 1 {
                    // The wardwife wards Ana, the mist-weaver smothers Cai, and the wisp's lure
                    // on Ana fails.
                    for (seat, target) in [(1, 0), (3, 2), (4, 0)] {
                        for prompt in play.seat(usize::from(seat)).you.prompts {
                            if prompt.label.as_str() == "night-choice" && prompt.current.is_none() {
                                play.answer(
                                    Some(seat),
                                    &prompt,
                                    Answer::Seats(vec![SeatId(target)]),
                                );
                            }
                        }
                    }
                }
                // The Vigil-keeper's count, which the corpse-candle's registration leaves to the
                // Narrator.
                let prompts = play.narrator().prompts;
                match prompts.into_iter().find(|p| p.label.as_str() == "decide") {
                    Some(decide) => {
                        play.answer(None, &decide, Answer::Options(vec![name!("option-1")]));
                    }
                    None => play.moves_on(),
                }
            }
            _ => play.moves_on(),
        }
    }
    play
}

#[test]
fn the_narrator_reveals_a_hidden_death_from_the_corrections() {
    let mut play = mistfall_with_a_hidden_death();
    let hidden = |play: &Play, seat: usize| {
        play.seat(seat)
            .facts
            .iter()
            .any(|f| f.fact.0 == name!("hidden-death") && f.value != Detail::Nothing)
    };
    // The Narrator sees Cai's death is hidden, and the table sees her alive.
    assert!(hidden(&play, 2));
    assert_eq!(play.alive(), [true; 5]);
    // A death the table was told of, or none, can't be revealed.
    let reveal = |seat| Action::RevealDeath { seat: SeatId(seat) };
    assert_eq!(
        play.act(reveal(0)),
        Outcome::Refused {
            reason: name!("not-now")
        }
    );
    assert_eq!(play.act(reveal(2)), Outcome::Accepted);
    assert_eq!(play.alive(), [true, true, false, true, true]);
    assert!(!hidden(&play, 2));
    assert_ne!(play.act(reveal(2)), Outcome::Accepted);
    // It's one step to go back over.
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(play.alive(), [true; 5]);
    assert!(hidden(&play, 2));
}

#[test]
fn a_game_from_a_fetched_pack_carries_its_words_with_its_save() {
    let ours = catalog::built_in().unwrap().find("werewolf").unwrap();
    // The same game as another pack's, which doesn't come with the app.
    let json = ours.compiled().json.replace(
        "\"id\":\"werewolf\",\"licence\"",
        "\"id\":\"lantern\",\"licence\"",
    );
    let compiled = Compiled::from_json(&json).unwrap();
    let mut packs = catalog::built_in().unwrap().clone();
    packs
        .add_stored(&compiled.fingerprint.to_string(), &json)
        .unwrap();
    let game = packs.find("lantern-village-green").unwrap();
    let played = RunBy::Narrator.into();
    let board = Board::start_from(game, 5, [3; 32], NOON, played).unwrap();
    // Opened somewhere that has never heard of the pack.
    let opened = Board::open(&board.save().unwrap()).unwrap();
    let (fingerprint, words) = opened.words().unwrap().unwrap();
    assert_eq!(fingerprint, compiled.fingerprint.to_string());
    assert!(words.text["en"].contains("role-seer = "));
    assert_eq!(opened.show().unwrap(), board.show().unwrap());

    let ours = Board::start("werewolf", 5, [3; 32], NOON).unwrap();
    assert_eq!(ours.words().unwrap(), None);
}

#[test]
fn a_game_that_moves_goes_on_under_a_new_authority() {
    let mut play = Play::at_discussion();
    let before = play.show();
    let old: serde_json::Value = serde_json::from_str(&play.board.save().unwrap()).unwrap();
    assert!(
        old.get("authority").is_none(),
        "one that never moved reads as it always has"
    );

    let mut moved = Board::open(&play.board.save().unwrap()).unwrap();
    moved.take_over();
    assert_eq!(
        moved.show().unwrap(),
        before,
        "nothing in the game has changed"
    );
    play.board = moved;
    play.moves_on();
    let kept = play.board.save().unwrap();
    let new: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(new["authority"], 1);
    assert!(Board::open(&kept).is_ok());

    // Whoever still has the old number can't carry on the log it has now.
    let mut stale = new;
    stale["authority"] = 0.into();
    let mut stale = Play {
        board: Board::open(&stale.to_string()).unwrap(),
        now: play.now,
    };
    let kept = stale.board.save().unwrap();
    let prompts = stale.narrator().prompts;
    let on = prompts
        .iter()
        .find(|p| p.label.as_str() == "advance")
        .unwrap();
    let answer = Action::Answer(PromptAnswer {
        prompt: on.id.clone(),
        for_seat: None,
        answer: Answer::Acknowledge,
    });
    let refused = stale.board.act(answer.clone(), play.now).unwrap();
    assert!(matches!(refused, Outcome::Refused { .. }));
    assert_eq!(stale.board.save().unwrap(), kept, "it added nothing");
    assert_eq!(play.act(answer), Outcome::Accepted);
}
