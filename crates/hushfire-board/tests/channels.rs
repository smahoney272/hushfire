//! Who can read and write in each text channel, through a whole game (ADR 0063).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeSet;

use common::{NOON, Play};
use hushfire_board::{Action, Board};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::channels::{Channel, SIDE_ROOMS};
use hushfire_stdlib::states::SILENCED;

const WOLF: u16 = 0;
const EVERYONE: [u16; 5] = [0, 1, 2, 3, 4];

fn channel(play: &Play, id: &str) -> Channel {
    let all = play.board.channels().unwrap();
    let found = all.into_iter().find(|c| c.id.as_str() == id);
    found.unwrap_or_else(|| panic!("no channel `{id}`"))
}

fn seats(numbers: &[u16]) -> BTreeSet<SeatId> {
    numbers.iter().copied().map(SeatId).collect()
}

/// Checks who can read and who can write in a channel now.
#[track_caller]
fn assert_channel(play: &Play, id: &str, reads: &[u16], writes: &[u16]) {
    let channel = channel(play, id);
    assert_eq!(channel.members, seats(reads), "who reads {id}");
    assert_eq!(channel.writers, seats(writes), "who writes in {id}");
}

/// Ends the day with nobody out, which starts the night.
fn night_falls(play: &mut Play) {
    while play.phase() != "night" {
        play.moves_on();
    }
}

fn set_role(play: &mut Play, seat: u16, role: Name, tell: bool) {
    let act = Action::SetRole {
        seat: SeatId(seat),
        role,
        tell,
        team: None,
    };
    assert_eq!(play.act(act), Outcome::Accepted);
}

#[test]
fn the_square_is_everyones_to_read_and_the_livings_to_write_by_day() {
    let mut play = Play::at_discussion();
    assert!(channel(&play, "square").open);
    assert_channel(&play, "square", &EVERYONE, &EVERYONE);
    let dies = Action::SetAlive {
        seat: SeatId(2),
        alive: false,
    };
    assert_eq!(play.act(dies), Outcome::Accepted);
    assert_channel(&play, "square", &EVERYONE, &[0, 1, 3, 4]);
    night_falls(&mut play);
    assert_channel(&play, "square", &EVERYONE, &[]);
}

fn set_state(play: &mut Play, seat: u16, state: Name, on: bool) -> Outcome {
    let seat = SeatId(seat);
    play.act(Action::SetState { seat, state, on })
}

#[test]
fn someone_silenced_still_reads_and_can_write_only_to_the_narrator() {
    let mut play = Play::at_discussion();
    let done = set_state(&mut play, 2, SILENCED, true);
    assert_eq!(done, Outcome::Accepted);
    assert_channel(&play, "square", &EVERYONE, &[0, 1, 3, 4]);
    assert_channel(&play, "narrator", &EVERYONE, &EVERYONE);
    // Nobody else would know.
    let known = channel(&play, "square").known_writers;
    assert_eq!(known, seats(&EVERYONE));
    // Going back over it undoes all of it, the truth as well as what the table was told.
    let silenced = |play: &Play| {
        let facts = play.seat(2).facts;
        facts.iter().any(|f| f.fact.0.as_str() == "state-silenced")
    };
    assert!(silenced(&play));
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert!(!silenced(&play));
    assert_channel(&play, "square", &EVERYONE, &EVERYONE);
    set_state(&mut play, 2, SILENCED, true);
    set_state(&mut play, 2, SILENCED, false);
    assert_channel(&play, "square", &EVERYONE, &EVERYONE);
}

#[test]
fn a_state_the_game_doesnt_have_is_refused() {
    let mut play = Play::at_discussion();
    let refused = Outcome::Refused {
        reason: name!("bad-answer"),
    };
    assert_eq!(set_state(&mut play, 2, name!("jinxed"), true), refused);
}

#[test]
fn a_team_has_its_channel_only_once_its_players_know_their_team() {
    let mut play = Play::start();
    for (seat, role) in common::ROLES.iter().enumerate() {
        let id = format!("assign-{seat}");
        let prompts = play.narrator().prompts;
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let role = Name::new(*role).unwrap();
        play.answer(None, &prompt, Answer::Options(vec![role]));
        // The Narrator has dealt a werewolf, and nobody's been told.
        assert_channel(&play, "werewolves", &[], &[]);
    }
    play.tap("reveal");
    play.everyone_answers();
    // The first night starts at once.
    assert_channel(&play, "werewolves", &[WOLF], &[WOLF]);
}

#[test]
fn only_the_werewolves_are_in_their_channel_and_they_write_at_night() {
    let mut play = Play::at_discussion();
    assert!(!channel(&play, "werewolves").open);
    assert_channel(&play, "werewolves", &[WOLF], &[]);
    night_falls(&mut play);
    assert_channel(&play, "werewolves", &[WOLF], &[WOLF]);
}

#[test]
fn a_dead_werewolf_only_listens() {
    let mut play = Play::at_discussion();
    set_role(&mut play, 3, name!("werewolf"), true);
    let dies = Action::SetAlive {
        seat: SeatId(3),
        alive: false,
    };
    assert_eq!(play.act(dies), Outcome::Accepted);
    night_falls(&mut play);
    assert_channel(&play, "werewolves", &[WOLF, 3], &[WOLF]);
    assert_channel(&play, "dead", &[3], &[3]);
}

#[test]
fn someone_alive_again_leaves_the_dead_even_at_night() {
    let mut play = Play::at_discussion();
    let set = |alive| Action::SetAlive {
        seat: SeatId(2),
        alive,
    };
    for _ in 0..2 {
        assert_eq!(play.act(set(false)), Outcome::Accepted);
        assert_channel(&play, "dead", &[2], &[2]);
        assert_eq!(play.act(set(true)), Outcome::Accepted);
        assert_channel(&play, "dead", &[], &[]);
        night_falls(&mut play);
    }
}

#[test]
fn being_a_werewolf_without_knowing_it_or_believing_it_wrongly_opens_nothing() {
    let mut play = Play::at_discussion();
    // A villager is really a werewolf, and hasn't been told.
    set_role(&mut play, 4, name!("werewolf"), false);
    // The seer was told they're one, and isn't any more.
    set_role(&mut play, 1, name!("werewolf"), true);
    set_role(&mut play, 1, name!("seer"), false);
    night_falls(&mut play);
    assert_channel(&play, "werewolves", &[WOLF], &[WOLF]);
}

#[test]
fn a_death_in_the_night_changes_nobodys_channels_until_its_told() {
    let mut play = Play::at_discussion();
    night_falls(&mut play);
    let mut killed = false;
    while play.phase() == "night" {
        let prompts = play.seat(usize::from(WOLF)).you.prompts;
        if let Some(prompt) = prompts.iter().find(|p| p.wording.key != "night-decoy")
            && !killed
        {
            play.answer(Some(WOLF), prompt, Answer::Seats(vec![SeatId(4)]));
            killed = true;
        }
        // The Narrator sees that the villager is dead as soon as they are, and nobody else does.
        assert_channel(&play, "dead", &[], &[]);
        play.moves_on();
    }
    assert!(killed, "the werewolf was asked");
    assert_channel(&play, "dead", &[4], &[4]);
    assert_channel(&play, "square", &EVERYONE, &[0, 1, 2, 3]);
}

#[test]
fn everyone_has_their_own_line_with_the_narrator_in_every_phase() {
    let mut play = Play::at_discussion();
    for _ in 0..12 {
        let line = channel(&play, "narrator");
        assert!(line.private && !line.open);
        assert_channel(&play, "narrator", &EVERYONE, &EVERYONE);
        play.moves_on();
    }
}

#[test]
fn someone_who_leaves_the_game_is_in_no_channel() {
    let mut play = Play::at_discussion();
    let leaves = Action::Leave { seat: SeatId(1) };
    assert_eq!(play.act(leaves), Outcome::Accepted);
    for channel in play.board.channels().unwrap() {
        assert!(!channel.members.contains(&SeatId(1)), "{}", channel.id);
    }
}

#[test]
fn a_pack_without_channels_has_the_usual_ones_with_side_rooms_and_whispers_turned_off() {
    let board = hushfire_board::Board::start("low-tide", 5, [7; 32], NOON).unwrap();
    let channels = board.channels().unwrap();
    let ids: Vec<&str> = channels.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        ["dead", "narrator", "side-rooms", "square", "whispers"]
    );
    let on: Vec<bool> = channels.iter().map(|c| c.on).collect();
    assert_eq!(on, [true, true, false, true, false]);
    let open: Vec<bool> = channels.iter().map(|c| c.open).collect();
    assert_eq!(open, [false, false, false, true, false]);
}

fn switch(play: &mut Play, id: &str, on: bool) -> Outcome {
    let channel = Name::new(id).unwrap();
    play.act(Action::SwitchChannel { channel, on })
}

#[test]
fn nobody_is_in_a_channel_the_narrator_turned_off_until_its_on_again() {
    let mut play = Play::at_discussion();
    assert_eq!(switch(&mut play, "square", false), Outcome::Accepted);
    assert_channel(&play, "square", &[], &[]);
    let square = channel(&play, "square");
    assert!(!square.on && !square.open);
    // The others are as they were, whatever happens next.
    assert!(channel(&play, "werewolves").on);
    night_falls(&mut play);
    assert_channel(&play, "square", &[], &[]);
    assert_channel(&play, "werewolves", &[WOLF], &[WOLF]);
    assert_eq!(switch(&mut play, "square", true), Outcome::Accepted);
    assert_channel(&play, "square", &EVERYONE, &[]);
    // Taking that back turns it off again.
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert!(!channel(&play, "square").on);
}

#[test]
fn a_players_line_to_the_narrator_is_always_there() {
    let mut play = Play::at_discussion();
    let refused = Outcome::Refused {
        reason: name!("bad-answer"),
    };
    assert_eq!(switch(&mut play, "narrator", false), refused);
    assert_eq!(switch(&mut play, "nonesuch", false), refused);
    assert_channel(&play, "narrator", &EVERYONE, &EVERYONE);
}

#[test]
fn players_arent_told_that_a_channel_was_turned_off() {
    let mut play = Play::at_discussion();
    let seen = |play: &Play| {
        let seats = EVERYONE.map(|seat| Viewer::Seat(SeatId(seat)));
        let screens = [Viewer::Public].into_iter().chain(seats);
        let authority = play.board.authority().unwrap();
        screens
            .map(|viewer| authority.view(viewer))
            .collect::<Vec<_>>()
    };
    let before = seen(&play);
    switch(&mut play, "werewolves", false);
    assert_eq!(seen(&play), before);
}

#[test]
fn who_can_be_in_a_side_room_goes_by_what_everyone_knows() {
    let mut play = Play::at_discussion();
    let rooms = |play: &Play| channel(play, "side-rooms").rooms.unwrap();
    assert!(rooms(&play).is_empty(), "they start turned off");
    switch(&mut play, "side-rooms", true);
    assert!(!channel(&play, "side-rooms").open);
    assert_eq!(rooms(&play), seats(&EVERYONE));
    // Someone who can't write stays, since leaving would show it.
    set_state(&mut play, 2, SILENCED, true);
    assert_eq!(rooms(&play), seats(&EVERYONE));
    assert!(!channel(&play, "side-rooms").writers.contains(&SeatId(2)));
    play.act(Action::SetAlive {
        seat: SeatId(3),
        alive: false,
    });
    assert_eq!(rooms(&play), seats(&[0, 1, 2, 4]));
    night_falls(&mut play);
    assert!(rooms(&play).is_empty());
    assert!(channel(&play, "square").rooms.is_none());
}

#[test]
fn a_setups_choice_of_channels_and_private_talk_counts_in_play() {
    let on = |game: &str| {
        let board = Board::start(game, 5, [7; 32], NOON).unwrap();
        let rooms = board.channels().unwrap();
        let rooms = rooms.into_iter().find(|c| c.id == SIDE_ROOMS).unwrap();
        (rooms.on, board.private_talk().narrator_reads)
    };
    assert_eq!(on("long-night"), (true, true));
    assert_eq!(on("low-tide"), (false, false));
}

#[test]
fn a_living_player_whose_role_hears_the_dead_talks_with_them_at_night() {
    let mut play = Play {
        board: Board::start("gaslight-row-long-fog", 7, [7; 32], NOON).unwrap(),
        now: NOON,
    };
    let dealt = [
        "bell-ringer",
        "inspector",
        "physician",
        "lodger",
        "ringleader",
        "firebug",
        "mountebank",
    ];
    for (seat, role) in dealt.iter().enumerate() {
        let id = format!("assign-{seat}");
        let prompts = play.narrator().prompts;
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let role = Name::new(*role).unwrap();
        play.answer(None, &prompt, Answer::Options(vec![role]));
    }
    play.tap("reveal");
    for seat in 0..7 {
        for prompt in play.seat(usize::from(seat)).you.prompts {
            if prompt.label.as_str() == "see-role" {
                play.answer(Some(seat), &prompt, Answer::Acknowledge);
            }
        }
    }
    let dies = Action::SetAlive {
        seat: SeatId(3),
        alive: false,
    };
    assert_eq!(play.act(dies), Outcome::Accepted);
    assert_eq!(play.phase(), "night");
    assert_channel(&play, "belfry", &[0, 3], &[0, 3]);
    assert_channel(&play, "dead", &[3], &[3]);
    let belfry = channel(&play, "belfry");
    assert_eq!(
        belfry.anonymous,
        seats(&[0, 3]),
        "neither sees who's writing"
    );
    while play.phase() == "night" {
        play.moves_on();
    }
    // Whoever died in the night joins them, and nobody writes there by day.
    assert_eq!(channel(&play, "belfry").writers, seats(&[]));
}
