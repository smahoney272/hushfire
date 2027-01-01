//! What screens receive, on the toy game: prompts and answers, updates and their numbering, and
//! the Narrator's direct edits.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Rejection, replay, rerun};
use hushfire_engine::id::{AuthorityEpoch, BatchIndex, Fact, FreeTextRef, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::build::AnswerError;
use hushfire_engine::screen::check;
use hushfire_engine::screen::feed::{Feed, Feeds, FollowError};
use hushfire_engine::screen::message::{Place, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::view::{Line, Status};
use hushfire_engine::toy;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;

const SEATS: u16 = 4;
const ALIVE: Fact = hushfire_engine::screen::ALIVE;

fn started(game: &hushfire_engine::engine::Game) -> Authority<'_> {
    let mut authority = Authority::new(game, Seed::from_u64(2026), AuthorityEpoch(0), None);
    authority
        .answer(Viewer::Truth, &to("start", Answer::Acknowledge))
        .unwrap();
    authority
}

fn to(prompt: &str, answer: Answer) -> PromptAnswer {
    PromptAnswer {
        prompt: PromptId(prompt.to_owned()),
        for_seat: None,
        answer,
    }
}

fn seats(list: &[u16]) -> Answer {
    Answer::Seats(list.iter().copied().map(SeatId).collect())
}

fn holder(authority: &Authority<'_>) -> u16 {
    let holds = |n: &u16| {
        let truth = &authority.state().truth;
        truth.get(Subject::Seat(SeatId(*n)), &toy::HOLDS_TOKEN) == Some(&Value::Bool(true))
    };
    (0..SEATS).find(holds).unwrap()
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

fn keys(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|l| l.text.key.as_str()).collect()
}

#[test]
fn a_game_is_played_from_start_to_end_by_answering_prompts() {
    let game = toy::game(SEATS).unwrap();
    let before = Authority::new(&game, Seed::from_u64(2026), AuthorityEpoch(0), None);
    assert_eq!(before.view(Viewer::Public).table.status, Status::NotStarted);
    assert_eq!(check::problems(&before), Vec::<String>::new());

    let mut authority = started(&game);
    assert_eq!(check::problems(&authority), Vec::<String>::new());
    let target = holder(&authority);
    let by = (target + 1) % SEATS;
    authority
        .answer(Viewer::Seat(SeatId(by)), &to("accuse", seats(&[target])))
        .unwrap();
    let table = authority.view(Viewer::Public).table;
    assert_eq!((table.status, table.phase), (Status::Ended, None));
    assert_eq!(check::problems(&authority), Vec::<String>::new());
    assert_eq!(authority.view(Viewer::Public).reveal, None);
    authority
        .answer(Viewer::Truth, &to("reveal-game", Answer::Acknowledge))
        .unwrap();
    assert_ne!(authority.view(Viewer::Public).reveal, None);
    assert_eq!(check::problems(&authority), Vec::<String>::new());
    assert_eq!(check::open_answers(&authority), vec![]);
}

#[test]
fn answers_that_dont_count_say_why_and_change_nothing() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let logged = authority.log().clone();
    let ana = Viewer::Seat(SeatId(0));
    let reason = |error: AnswerError| error.reason().to_string();
    let mut refuse = |by, answer: PromptAnswer| reason(authority.answer(by, &answer).unwrap_err());

    assert_eq!(refuse(ana, to("night-1-1", seats(&[1]))), "prompt-closed");
    assert_eq!(refuse(ana, to("accuse", seats(&[0]))), "bad-answer");
    assert_eq!(refuse(ana, to("accuse", seats(&[1, 2]))), "bad-answer");
    assert_eq!(refuse(ana, to("accuse", seats(&[]))), "bad-answer");
    assert_eq!(refuse(ana, to("accuse", Answer::Pass)), "bad-answer");
    assert_eq!(refuse(ana, to("accuse", Answer::YesNo(true))), "bad-answer");
    // The Narrator's prompts aren't a player's, and the public has none.
    assert_eq!(
        refuse(ana, to("advance-2", Answer::Acknowledge)),
        "prompt-closed"
    );
    assert_eq!(
        refuse(Viewer::Public, to("accuse", seats(&[1]))),
        "not-allowed"
    );
    let for_another = PromptAnswer {
        for_seat: Some(SeatId(1)),
        ..to("accuse", seats(&[2]))
    };
    assert_eq!(refuse(ana, for_another), "not-allowed");
    assert_eq!(authority.log(), &logged);
}

#[test]
fn the_log_says_the_narrator_answered_for_a_seat() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let answer = PromptAnswer {
        for_seat: Some(SeatId(0)),
        ..to("accuse", seats(&[1]))
    };
    let batch = authority.answer(Viewer::Truth, &answer).unwrap();
    let Input::Command(command) = &batch.input else {
        panic!("an accusation is a command");
    };
    assert_eq!(command.actor, Actor::Facilitator);
}

#[test]
fn viewers_are_sent_only_what_changed_for_them() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let mut feeds = Feeds::new();
    for viewer in check::viewers(&authority) {
        feeds.join(&authority, viewer, None, 1);
    }
    assert_eq!(feeds.update(&authority, || 2), vec![]);

    // The Narrator changes something nobody is told about: only the Narrator hears.
    let truth = Edit::Truth {
        subject: Subject::Seat(SeatId(2)),
        fact: ALIVE,
        value: Value::Bool(false),
    };
    authority.submit(edit(truth)).unwrap();
    let sent = feeds.update(&authority, || 2);
    let who: Vec<Viewer> = sent.iter().map(|(v, _)| *v).collect();
    assert_eq!(who, vec![Viewer::Truth]);

    // One seat is told something.
    let tell = Edit::Tell {
        seat: SeatId(1),
        about: Subject::Seat(SeatId(2)),
        fact: ALIVE,
        value: Value::Bool(false),
    };
    authority.submit(edit(tell)).unwrap();
    let sent = feeds.update(&authority, || 2);
    let places: Vec<(Viewer, u32)> = sent.iter().map(|(v, u)| (*v, u.place.step)).collect();
    // Seat 1's own count goes up by one, with no gap for the edit it didn't see.
    assert_eq!(
        places
            .iter()
            .find(|(v, _)| *v == Viewer::Seat(SeatId(1)))
            .map(|(_, step)| *step),
        Some(1)
    );
    assert_eq!(places.len(), 2);
}

#[test]
fn a_rewind_starts_a_new_edition_only_for_viewers_whose_lines_changed() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let mut feeds = Feeds::new();
    for viewer in check::viewers(&authority) {
        feeds.join(&authority, viewer, None, 1);
    }
    let tell = Edit::Tell {
        seat: SeatId(1),
        about: Subject::Game,
        fact: toy::HOLDS_TOKEN,
        value: Value::Bool(true),
    };
    let back_to = authority.submit(edit(tell)).unwrap().index;
    feeds.update(&authority, || 2);
    authority
        .submit(Input::Rewind {
            by: Actor::Facilitator,
            to: back_to,
        })
        .unwrap();
    let sent = feeds.update(&authority, || 3);
    let who: Vec<Viewer> = sent.iter().map(|(v, _)| *v).collect();
    assert_eq!(who.len(), 2, "only the Narrator and seat 1: {who:?}");
    assert!(who.contains(&Viewer::Truth) && who.contains(&Viewer::Seat(SeatId(1))));
    for (_, update) in &sent {
        assert_eq!(update.lines_before, 0, "the whole story is sent again");
        assert_eq!(
            update.place,
            Place {
                edition: 3,
                step: 0
            }
        );
    }
}

#[test]
fn reconnecting_gives_the_missed_lines_and_the_whole_view() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let viewer = Viewer::Seat(SeatId(0));
    let mut feeds = Feeds::new();
    let first = feeds.join(&authority, viewer, None, 1);
    let mut kept = first.lines.clone();
    for n in 1..SEATS {
        let announce = Edit::Announce {
            about: Subject::Seat(SeatId(n)),
            fact: ALIVE,
            value: Value::Bool(false),
        };
        authority.submit(edit(announce)).unwrap();
        feeds.update(&authority, || 2);
    }
    let missed = feeds.join(&authority, viewer, Some(first.place), 9);
    assert_eq!(missed.lines.len(), usize::from(SEATS) - 1);
    assert_eq!(usize::try_from(missed.lines_before).unwrap(), kept.len());
    kept.extend(missed.lines.clone());
    assert_eq!(kept, authority.story(viewer));
    assert_eq!(missed.view, authority.view(viewer));

    // Another edition's lines can't be built on.
    let stale = Place {
        edition: 77,
        step: 1,
    };
    let all = feeds.join(&authority, viewer, Some(stale), 9);
    assert_eq!((all.lines_before, all.lines), (0, kept));
}

#[test]
fn a_copy_that_follows_a_feed_catches_screens_up_as_the_feed_would() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let viewer = Viewer::Seat(SeatId(1));
    let mut feeds = Feeds::new();
    feeds.join(&authority, viewer, None, 1);
    let announce = |seat| {
        edit(Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: ALIVE,
            value: Value::Bool(false),
        })
    };
    // The copy starts part way through, from the whole story.
    authority.submit(announce(2)).unwrap();
    feeds.update(&authority, || 2);
    let mut copy = Feed::copy(&feeds.join(&authority, viewer, None, 9)).unwrap();
    let joined = copy.catch_up(None);

    let told = Edit::Tell {
        seat: SeatId(1),
        about: Subject::Game,
        fact: toy::HOLDS_TOKEN,
        value: Value::Bool(true),
    };
    let back_to = authority.submit(edit(told)).unwrap().index;
    for (_, update) in feeds.update(&authority, || 2) {
        copy.follow(&update).unwrap();
    }
    authority.submit(announce(3)).unwrap();
    for (_, update) in feeds.update(&authority, || 2) {
        copy.follow(&update).unwrap();
    }
    for have in [None, Some(joined.place)] {
        assert_eq!(copy.catch_up(have), feeds.join(&authority, viewer, have, 9));
    }
    // A screen from before the copy began gets the whole story, which is all the copy can give.
    let older = Place {
        edition: joined.place.edition,
        step: 0,
    };
    let all = copy.catch_up(Some(older));
    assert_eq!((all.lines_before, all.lines), (0, authority.story(viewer)));

    // A correction starts a new edition, which replaces the copy.
    authority
        .submit(Input::Rewind {
            by: Actor::Facilitator,
            to: back_to,
        })
        .unwrap();
    for (_, update) in feeds.update(&authority, || 3) {
        copy.follow(&update).unwrap();
    }
    assert_eq!(copy.catch_up(None), feeds.join(&authority, viewer, None, 9));
}

#[test]
fn a_copy_refuses_an_update_that_skips_a_step() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let viewer = Viewer::Seat(SeatId(0));
    let mut feeds = Feeds::new();
    let first = feeds.join(&authority, viewer, None, 1);
    let mut copy = Feed::copy(&first).unwrap();
    let mut updates = Vec::new();
    for seat in 1..3 {
        let announce = Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: ALIVE,
            value: Value::Bool(false),
        };
        authority.submit(edit(announce)).unwrap();
        updates.extend(feeds.update(&authority, || 2).into_iter().map(|(_, u)| u));
    }
    let [one, two] = updates.as_slice() else {
        panic!("one update each: {updates:?}");
    };
    assert_eq!(
        copy.follow(two),
        Err(FollowError::Gap { had: 0, got: 2 }),
        "the step between was missed"
    );
    assert_eq!(
        copy.catch_up(None),
        first,
        "a refused update changes nothing"
    );
    copy.follow(one).unwrap();
    copy.follow(two).unwrap();
    // Only the whole story can start a copy.
    assert!(matches!(Feed::copy(two), Err(FollowError::Lines { .. })));
}

#[test]
fn only_the_narrator_edits_and_the_log_keeps_why() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let truth = |seat| Edit::Truth {
        subject: Subject::Seat(SeatId(seat)),
        fact: ALIVE,
        value: Value::Bool(false),
    };
    for by in [Actor::Seat(SeatId(0)), Actor::Host] {
        let input = Input::Edit {
            by,
            edit: truth(0),
            reason: None,
        };
        assert_eq!(authority.submit(input), Err(Rejection::NotAllowed));
    }
    let nobody = Err(Rejection::Refused(Refusal(name!("bad-seat"))));
    assert_eq!(authority.submit(edit(truth(99))), nobody);

    let input = Input::Edit {
        by: Actor::Facilitator,
        edit: truth(2),
        reason: Some(FreeTextRef(5)),
    };
    let batch = authority.submit(input.clone()).unwrap();
    assert_eq!(batch.input, input);

    // Edits replay and re-run like anything else.
    assert_eq!(&replay(authority.log()).unwrap(), authority.state());
    rerun(&game, authority.log(), &Seed::from_u64(2026)).unwrap();
}

#[test]
fn an_edit_shows_where_it_should() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let ana = Viewer::Seat(SeatId(0));
    let quiet = authority.view(ana);
    let start = authority.story(Viewer::Truth).len();

    // Changing the truth, or how a seat appears, tells nobody.
    let cai = SeatId(1);
    authority
        .submit(edit(Edit::Truth {
            subject: Subject::Seat(cai),
            fact: ALIVE,
            value: Value::Bool(false),
        }))
        .unwrap();
    authority
        .submit(edit(Edit::Appearance {
            seat: cai,
            fact: toy::HOLDS_TOKEN,
            appears_as: Some(Value::Bool(true)),
        }))
        .unwrap();
    assert_eq!(authority.view(ana), quiet);

    // Telling one seat shows on that seat's screen only, with the truth beside it for the Narrator.
    authority
        .submit(edit(Edit::Tell {
            seat: cai,
            about: Subject::Seat(cai),
            fact: ALIVE,
            value: Value::Bool(true),
        }))
        .unwrap();
    assert_eq!(authority.view(ana), quiet);
    let you = authority.view(Viewer::Seat(cai)).you.unwrap();
    assert_eq!(you.told.last().unwrap().value, Detail::YesNo(true));
    let narrator = authority.view(Viewer::Truth).narrator.unwrap();
    let told = narrator.seats[1].told.last().unwrap();
    assert_eq!((&told.truth, told.correct), (&Detail::YesNo(false), false));
    assert_eq!(told.chosen_by, name!("facilitator"));
    assert_eq!(narrator.seats[1].appears.len(), 1);

    // Announcing reaches everyone.
    assert!(authority.view(ana).table.seats[1].alive);
    authority
        .submit(edit(Edit::Announce {
            about: Subject::Seat(cai),
            fact: ALIVE,
            value: Value::Bool(false),
        }))
        .unwrap();
    assert!(!authority.view(ana).table.seats[1].alive);

    let story = authority.story(Viewer::Truth);
    assert_eq!(
        keys(&story[start..]),
        vec![
            "edited-alive",
            "edited-appearance-holds-token",
            "told-own-alive",
            "announced-alive"
        ]
    );
    assert_eq!(story[start + 2].to, vec![cai]);
    assert_eq!(check::problems(&authority), Vec::<String>::new());
}

#[test]
fn the_narrator_is_told_about_rewinds() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    authority
        .submit(Input::Rewind {
            by: Actor::Facilitator,
            to: BatchIndex(0),
        })
        .unwrap();
    assert!(keys(&authority.story(Viewer::Truth)).contains(&"rewound"));
    assert!(!keys(&authority.story(Viewer::Public)).contains(&"rewound"));
}

fn table_order(authority: &Authority<'_>, viewer: Viewer) -> Vec<u16> {
    let view = authority.view(viewer);
    view.table.seats.iter().map(|s| s.seat.0).collect()
}

#[test]
fn the_narrator_seats_a_newcomer_and_everyone_sees_where_they_sit() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let story = authority.story(Viewer::Public).len();
    authority
        .submit(edit(Edit::Join {
            after: Some(SeatId(1)),
        }))
        .unwrap();

    // They take the next number, and sit where they were put, for everyone.
    for viewer in [Viewer::Public, Viewer::Seat(SeatId(0)), Viewer::Truth] {
        assert_eq!(table_order(&authority, viewer), [0, 1, 4, 2, 3]);
    }
    let joined = &authority.story(Viewer::Public)[story..];
    assert_eq!(keys(joined), ["seat-joined"]);
    assert_eq!(
        joined[0].text.details.get(&name!("after")),
        Some(&Detail::Seat(SeatId(1)))
    );
    // The newcomer has a view of their own, and sees the table too.
    assert_eq!(
        table_order(&authority, Viewer::Seat(SeatId(4))),
        [0, 1, 4, 2, 3]
    );

    // Seats join, leave and move only by the Narrator's hand.
    for by in [Actor::Seat(SeatId(0)), Actor::Host] {
        let input = Input::Edit {
            by,
            edit: Edit::Join { after: None },
            reason: None,
        };
        assert_eq!(authority.submit(input), Err(Rejection::NotAllowed));
    }
    assert_eq!(&replay(authority.log()).unwrap(), authority.state());
    rerun(&game, authority.log(), &Seed::from_u64(2026)).unwrap();
}

#[test]
fn a_seat_that_leaves_is_gone_from_the_table_and_its_number_isnt_used_again() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    authority
        .submit(edit(Edit::Leave { seat: SeatId(3) }))
        .unwrap();
    assert_eq!(table_order(&authority, Viewer::Public), [0, 1, 2]);
    let last = authority.story(Viewer::Public);
    assert_eq!(keys(&last[last.len() - 1..]), ["seat-left"]);

    // Nothing more can be done to it, and a newcomer gets a new number.
    let nobody = Err(Rejection::Refused(Refusal(name!("bad-seat"))));
    let tell = Edit::Tell {
        seat: SeatId(3),
        about: Subject::Game,
        fact: ALIVE,
        value: Value::Bool(true),
    };
    assert_eq!(authority.submit(edit(tell)), nobody);
    assert_eq!(
        authority.submit(edit(Edit::Leave { seat: SeatId(3) })),
        nobody
    );
    authority.submit(edit(Edit::Join { after: None })).unwrap();
    assert_eq!(table_order(&authority, Viewer::Public), [4, 0, 1, 2]);

    // The seat that left keeps its own view of what it learned.
    let gone = authority.view(Viewer::Seat(SeatId(3)));
    assert!(gone.you.is_some());
    assert!(
        check::viewers(&authority).contains(&Viewer::Seat(SeatId(3))),
        "the screen checks cover it"
    );
    assert_eq!(check::problems(&authority), Vec::<String>::new());
    assert_eq!(&replay(authority.log()).unwrap(), authority.state());
}

#[test]
fn a_seat_moves_to_sit_after_another_but_never_after_itself() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let moving = |seat, after: Option<u16>| {
        edit(Edit::Move {
            seat: SeatId(seat),
            after: after.map(SeatId),
        })
    };
    authority.submit(moving(0, Some(2))).unwrap();
    assert_eq!(
        table_order(&authority, Viewer::Seat(SeatId(3))),
        [1, 2, 0, 3]
    );
    let nobody = Err(Rejection::Refused(Refusal(name!("bad-seat"))));
    assert_eq!(authority.submit(moving(1, Some(1))), nobody);
    assert_eq!(authority.submit(moving(1, Some(9))), nobody);
    authority.submit(moving(3, None)).unwrap();
    assert_eq!(table_order(&authority, Viewer::Public), [3, 1, 2, 0]);
    assert_eq!(&replay(authority.log()).unwrap(), authority.state());
}
