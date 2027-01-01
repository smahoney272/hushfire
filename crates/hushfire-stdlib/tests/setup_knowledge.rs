//! What the setup tells players beyond their own role: what one category learns about another,
//! roles not in play shown as bluffs, a role a seat wrongly believes it holds, and marks placed
//! at the deal. And who sees each of them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeSet;

use common::{Mode, authority, game_with, narrator, role_name, roles};
use hushfire_engine::engine::{Authority, Rejection};
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::input::Input;
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::projection::{Projection, SeatView};
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind, Standing};
use hushfire_engine::screen::text::Detail;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::setup::{BELIEVES, BLUFFS, CATEGORY, ROLE, ROLE_LIST, SetupConfig, TEAM};

const WARDENS: [&str; 7] = ["lamp", "gull", "keeper", "eel", "heron", "wick", "reed"];

fn config() -> SetupConfig {
    serde_json::from_str(include_str!("fixtures/knowledge.json")).unwrap()
}

/// Seats 0 to 3 are wardens (seat 2 holds the decoy's owner), seat 4 the drifter, who believes
/// it's a warden, seat 5 a thrall and seat 6 the wisp.
const SEVEN: [&str; 7] = [
    "lamp", "gull", "keeper", "eel", "drifter", "brewer", "candle",
];
const SIX: [&str; 6] = ["lamp", "gull", "keeper", "drifter", "brewer", "candle"];
const DRIFTER: u16 = 4;
const THRALL: u16 = 5;
const WISP: u16 = 6;

fn seat(n: u16) -> Value {
    Value::Seat(SeatId(n))
}

/// Deals `table` by hand and holds it for review.
fn dealt<'g>(game: &'g hushfire_engine::engine::Game, table: &[&str]) -> Authority<'g> {
    let mut a = authority(game, 3);
    a.submit(Input::Start).unwrap();
    for (n, role) in (0..).zip(table) {
        a.submit(narrator(
            "assign",
            &[("seat", seat(n)), ("role", role_name(role))],
        ))
        .unwrap();
    }
    a
}

/// Deals `table` by hand and reveals it.
fn revealed<'g>(game: &'g hushfire_engine::engine::Game, table: &[&str]) -> Authority<'g> {
    let mut a = dealt(game, table);
    a.submit(narrator("reveal", &[])).unwrap();
    a
}

fn view(a: &Authority<'_>, n: u16) -> SeatView {
    match a.project(Viewer::Seat(SeatId(n))) {
        Projection::Seat(view) => view,
        other => panic!("expected a seat view, got {other:?}"),
    }
}

/// What seat `n` knows, other than the role list: (about, fact, value).
fn known(a: &Authority<'_>, n: u16) -> Vec<(Subject, Fact, Value)> {
    view(a, n)
        .known
        .into_iter()
        .filter(|k| k.fact != ROLE_LIST)
        .map(|k| (k.about, k.fact, k.value))
        .collect()
}

/// What seat `n` knows about other seats and the game.
fn known_beyond_self(a: &Authority<'_>, n: u16) -> Vec<(Subject, Fact, Value)> {
    known(a, n)
        .into_iter()
        .filter(|(about, ..)| *about != Subject::Seat(SeatId(n)))
        .collect()
}

fn truth(a: &Authority<'_>, about: Subject, fact: &Fact) -> Option<Value> {
    a.state().truth.get(about, fact).cloned()
}

fn names(value: &Value) -> BTreeSet<String> {
    value
        .as_list()
        .unwrap()
        .iter()
        .map(|v| v.as_name().unwrap().to_string())
        .collect()
}

fn refused(result: Result<impl std::fmt::Debug, Rejection>, reason: &str) {
    assert_eq!(
        result.unwrap_err(),
        Rejection::Refused(Refusal(Name::new(reason).unwrap()))
    );
}

// What one category learns about another ------------------------------------------------------

#[test]
fn the_thrall_learns_the_wisp_and_the_wisp_its_thrall() {
    let game = game_with(7, Mode::ByHand, config());
    let a = revealed(&game, &SEVEN);
    let thrall = known_beyond_self(&a, THRALL);
    assert_eq!(
        thrall,
        [(Subject::Seat(SeatId(WISP)), CATEGORY, role_name("wisp"))]
    );
    let wisp: Vec<_> = known_beyond_self(&a, WISP)
        .into_iter()
        .filter(|(about, ..)| *about != Subject::Game)
        .collect();
    assert_eq!(
        wisp,
        [(Subject::Seat(SeatId(THRALL)), CATEGORY, role_name("thrall"))]
    );
    for warden in 0..4 {
        assert_eq!(known_beyond_self(&a, warden), [], "seat {warden}");
    }
}

#[test]
fn a_small_game_skips_what_categories_learn() {
    let game = game_with(6, Mode::ByHand, config());
    let a = revealed(&game, &SIX);
    assert_eq!(known_beyond_self(&a, 4), []);
    let wisp: Vec<_> = known_beyond_self(&a, 5)
        .into_iter()
        .filter(|(about, ..)| *about != Subject::Game)
        .collect();
    assert_eq!(wisp, []);
}

// Bluffs --------------------------------------------------------------------------------------

#[test]
fn the_wisp_is_shown_roles_that_arent_in_play() {
    let game = game_with(7, Mode::ByHand, config());
    let a = revealed(&game, &SEVEN);
    let shown: Vec<_> = known_beyond_self(&a, WISP)
        .into_iter()
        .filter(|(about, ..)| *about == Subject::Game)
        .collect();
    assert_eq!(shown.len(), 1);
    let (_, fact, value) = &shown[0];
    assert_eq!(*fact, BLUFFS);
    let bluffs = names(value);
    let believed = truth(&a, Subject::Seat(SeatId(DRIFTER)), &BELIEVES).unwrap();
    // Three wardens and the hermit are out of play; the drifter believes it's one of the wardens.
    let mut expected: BTreeSet<String> = ["heron", "wick", "reed", "hermit"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    expected.remove(&believed.as_name().unwrap().to_string());
    assert_eq!(bluffs, expected);
    assert_eq!(truth(&a, Subject::Game, &BLUFFS), Some(value.clone()));
    for other in 0..6 {
        assert!(
            known(&a, other).iter().all(|(_, fact, _)| *fact != BLUFFS),
            "seat {other}"
        );
    }
}

#[test]
fn the_narrator_can_pick_the_bluffs_before_the_reveal() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let pick = |roles: &[&str]| {
        let list = roles.iter().map(|r| role_name(r)).collect();
        narrator("bluffs", &[("roles", Value::List(list))])
    };
    refused(a.submit(pick(&["lamp", "heron"])), "role-in-play");
    refused(a.submit(pick(&["heron", "brewer2"])), "unknown-role");
    a.submit(pick(&["heron", "hermit"])).unwrap();
    a.submit(narrator("reveal", &[])).unwrap();
    let bluffs = truth(&a, Subject::Game, &BLUFFS).unwrap();
    assert_eq!(
        names(&bluffs),
        ["heron", "hermit"].map(str::to_owned).into()
    );
}

// A role a seat wrongly believes it holds -----------------------------------------------------

#[test]
fn the_drifter_is_told_it_holds_a_warden_role_that_isnt_in_play() {
    let game = game_with(7, Mode::ByHand, config());
    let a = revealed(&game, &SEVEN);
    let drifter = Subject::Seat(SeatId(DRIFTER));
    assert_eq!(truth(&a, drifter, &ROLE), Some(role_name("drifter")));
    let believed = truth(&a, drifter, &BELIEVES).unwrap();
    let believed_name = believed.as_name().unwrap().to_string();
    assert!(WARDENS.contains(&believed_name.as_str()));
    assert!(!SEVEN.contains(&believed_name.as_str()), "it isn't in play");
    assert_eq!(
        known(&a, DRIFTER),
        [
            (drifter, ROLE, believed.clone()),
            (drifter, TEAM, role_name("lantern")),
        ]
    );
    // Nobody else learns anything about it, and nobody learns the belief itself.
    for other in (0..7).filter(|n| *n != DRIFTER) {
        assert!(
            known(&a, other).iter().all(|(about, ..)| *about != drifter),
            "seat {other}"
        );
    }
    for n in 0..7 {
        assert!(known(&a, n).iter().all(|(_, fact, _)| *fact != BELIEVES));
    }
}

#[test]
fn the_narrator_can_pick_what_a_seat_believes() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let believe =
        |n: u16, role: &str| narrator("believe", &[("seat", seat(n)), ("role", role_name(role))]);
    refused(a.submit(believe(0, "heron")), "no-belief");
    refused(a.submit(believe(DRIFTER, "lamp")), "role-in-play");
    refused(a.submit(believe(DRIFTER, "hermit")), "wrong-category");
    a.submit(believe(DRIFTER, "wick")).unwrap();
    a.submit(narrator("reveal", &[])).unwrap();
    let drifter = Subject::Seat(SeatId(DRIFTER));
    assert_eq!(truth(&a, drifter, &BELIEVES), Some(role_name("wick")));
    assert_eq!(known(&a, DRIFTER)[0], (drifter, ROLE, role_name("wick")));
    let bluffs = truth(&a, Subject::Game, &BLUFFS).unwrap();
    assert!(
        !names(&bluffs).contains("wick"),
        "a believed role isn't a bluff"
    );
}

#[test]
fn a_random_deal_without_review_picks_beliefs_bluffs_and_marks_too() {
    let mut config = config();
    config.constraints =
        serde_json::from_str(r#"[{"required":"drifter"},{"required":"keeper"}]"#).unwrap();
    let game = game_with(7, Mode::Random, config);
    let mut a = authority(&game, 5);
    a.submit(Input::Start).unwrap();
    let dealt = roles(&a);
    let drifter = dealt
        .iter()
        .find(|(_, role)| role.0.as_str() == "drifter")
        .map(|(seat, _)| *seat)
        .unwrap();
    assert!(truth(&a, Subject::Seat(drifter), &BELIEVES).is_some());
    assert!(truth(&a, Subject::Game, &BLUFFS).is_some());
    let marked = (0..7).filter(|n| decoy(&a, *n).is_some()).count();
    assert_eq!(marked, 1);
}

// Marks placed at the deal --------------------------------------------------------------------

/// The owner of the decoy marker on seat `n`, if it has one.
fn decoy(a: &Authority<'_>, n: u16) -> Option<Value> {
    let subject = Subject::Seat(SeatId(n));
    let list = a.state().truth.get(subject, &Fact(name!("markers")))?;
    list.as_list()?.iter().find_map(|marker| {
        (marker.get(&name!("kind")) == Some(&role_name("decoy")))
            .then(|| marker.get(&name!("owner")).cloned().unwrap_or(Value::Unit))
    })
}

#[test]
fn the_keepers_decoy_is_placed_on_a_lantern_seat() {
    let game = game_with(7, Mode::ByHand, config());
    let a = revealed(&game, &SEVEN);
    let marked: Vec<u16> = (0..7).filter(|n| decoy(&a, *n).is_some()).collect();
    assert_eq!(marked.len(), 1);
    assert!(marked[0] <= DRIFTER, "a lantern seat");
    assert_eq!(decoy(&a, marked[0]), Some(seat(2)), "the keeper owns it");
    assert_eq!(
        store::markers(a.state(), Subject::Seat(SeatId(marked[0]))),
        [(Fact(name!("decoy")), Value::Bool(true))].into()
    );
    for n in 0..7 {
        assert!(
            known(&a, n)
                .iter()
                .all(|(_, fact, _)| fact.0.as_str() != "markers"),
            "seat {n}"
        );
    }
}

#[test]
fn the_narrator_can_place_a_mark_before_the_reveal() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let mark =
        |kind: &str, n: u16| narrator("mark", &[("mark", role_name(kind)), ("seat", seat(n))]);
    refused(a.submit(mark("decoy", WISP)), "bad-seat");
    refused(a.submit(mark("beacon", 1)), "unknown-mark");
    a.submit(mark("decoy", 1)).unwrap();
    a.submit(narrator("reveal", &[])).unwrap();
    let marked: Vec<u16> = (0..7).filter(|n| decoy(&a, *n).is_some()).collect();
    assert_eq!(marked, [1]);
}

#[test]
fn nothing_is_placed_for_a_role_not_in_play() {
    let game = game_with(7, Mode::ByHand, config());
    let table = [
        "lamp", "gull", "heron", "eel", "drifter", "brewer", "candle",
    ];
    let a = revealed(&game, &table);
    assert!((0..7).all(|n| decoy(&a, n).is_none()));
}

// The Narrator's review screen ----------------------------------------------------------------

/// The Narrator's prompts labelled `label`.
fn board_prompts(a: &Authority<'_>, label: &str) -> Vec<Prompt> {
    a.view(Viewer::Truth)
        .narrator
        .unwrap()
        .prompts
        .into_iter()
        .filter(|p| p.label.as_str() == label)
        .collect()
}

fn board_prompt(a: &Authority<'_>, label: &str) -> Prompt {
    let mut found = board_prompts(a, label);
    assert_eq!(found.len(), 1, "one {label}: {found:?}");
    found.remove(0)
}

fn option_ids(prompt: &Prompt) -> BTreeSet<String> {
    let PromptKind::ChooseOptions { choices, .. } = &prompt.kind else {
        panic!("expected options, got {:?}", prompt.kind);
    };
    choices.iter().map(|c| c.id.to_string()).collect()
}

fn answer(a: &mut Authority<'_>, prompt: &Prompt, given: Answer) {
    let answer = PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer: given,
    };
    a.answer(Viewer::Truth, &answer).unwrap();
}

fn options(ids: &[&str]) -> Answer {
    Answer::Options(ids.iter().map(|id| Name::new(*id).unwrap()).collect())
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn the_review_offers_what_a_seat_believes_from_the_roles_it_could_be() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let belief = board_prompt(&a, "pick-belief");
    assert_eq!(belief.id.0, format!("believe-{DRIFTER}"));
    assert_eq!(
        belief.wording.details.get(&name!("seat")),
        Some(&Detail::from(&seat(DRIFTER)))
    );
    assert_eq!(option_ids(&belief), set(&["heron", "wick", "reed"]));
    assert!(belief.can_change);
    assert_eq!(belief.standing, Standing::Offered, "it's drawn if left");
    assert_eq!(belief.current, None);

    answer(&mut a, &belief, options(&["reed"]));
    let belief = board_prompt(&a, "pick-belief");
    assert_eq!(belief.current, Some(options(&["reed"])));
    a.submit(narrator("reveal", &[])).unwrap();
    let drifter = Subject::Seat(SeatId(DRIFTER));
    assert_eq!(truth(&a, drifter, &BELIEVES), Some(role_name("reed")));
    assert_eq!(
        board_prompts(&a, "pick-belief"),
        Vec::<Prompt>::new(),
        "only before the reveal"
    );
}

#[test]
fn a_pick_that_no_longer_fits_the_deal_isnt_shown_as_current() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let belief = board_prompt(&a, "pick-belief");
    answer(&mut a, &belief, options(&["reed"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    answer(&mut a, &bluffs, options(&["heron", "wick", "hermit"]));
    let mark = board_prompt(&a, "place-mark");
    answer(&mut a, &mark, Answer::Seats(vec![SeatId(3)]));

    // Dealing the believed role and a bluff puts them in play, so neither pick fits any more,
    // and the marked seat now holds a role the mark can't go on.
    for (n, role) in [(0, "reed"), (1, "heron"), (3, "brewer"), (5, "eel")] {
        a.submit(narrator(
            "assign",
            &[("seat", seat(n)), ("role", role_name(role))],
        ))
        .unwrap();
    }
    let belief = board_prompt(&a, "pick-belief");
    assert!(!option_ids(&belief).contains("reed"));
    assert_eq!(
        belief.current, None,
        "a pick that no longer fits isn't current"
    );
    assert_eq!(
        board_prompts(&a, "pick-bluffs"),
        Vec::<Prompt>::new(),
        "the bluffs wait for the belief to be picked again"
    );
    answer(&mut a, &belief, options(&["lamp"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    assert!(!option_ids(&bluffs).contains("heron"));
    assert_eq!(bluffs.current, None, "nor are bluffs that no longer fit");
    let mark = board_prompt(&a, "place-mark");
    assert_eq!(mark.current, None, "nor is a seat the mark can't go on");
}

#[test]
fn the_review_offers_the_bluffs_and_keeps_them_apart_from_beliefs() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);

    // A role a seat believes isn't offered as a bluff, and a bluff isn't offered as a belief.
    let belief = board_prompt(&a, "pick-belief");
    answer(&mut a, &belief, options(&["wick"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    assert_eq!(option_ids(&bluffs), set(&["heron", "reed", "hermit"]));
    let PromptKind::ChooseOptions { least, most, .. } = bluffs.kind else {
        unreachable!()
    };
    assert_eq!((least, most), (3, 3));
    assert_eq!(bluffs.standing, Standing::Offered);
    answer(&mut a, &bluffs, options(&["heron", "reed", "hermit"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    assert_eq!(bluffs.current, Some(options(&["heron", "reed", "hermit"])));
    assert_eq!(
        option_ids(&board_prompt(&a, "pick-belief")),
        set(&["wick"]),
        "the drifter's own pick stays"
    );
    a.submit(narrator("reveal", &[])).unwrap();
    let chosen = truth(&a, Subject::Game, &BLUFFS).unwrap();
    assert_eq!(names(&chosen), set(&["heron", "reed", "hermit"]));
}

#[test]
fn one_bluff_is_picked_as_a_list_of_one() {
    let mut config = config();
    config.bluffs.as_mut().unwrap().count = 1;
    let game = game_with(7, Mode::ByHand, config);
    let mut a = dealt(&game, &SEVEN);
    let belief = board_prompt(&a, "pick-belief");
    answer(&mut a, &belief, options(&["reed"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    answer(&mut a, &bluffs, options(&["hermit"]));
    a.submit(narrator("reveal", &[])).unwrap();
    let chosen = truth(&a, Subject::Game, &BLUFFS).unwrap();
    assert_eq!(names(&chosen), set(&["hermit"]));
}

#[test]
fn the_review_offers_where_each_mark_goes_when_its_role_is_in_play() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let mark = board_prompt(&a, "place-mark");
    assert_eq!(mark.id.0, "mark-decoy");
    assert_eq!(
        mark.wording.details.get(&name!("role")),
        Some(&Detail::from(&role_name("keeper")))
    );
    let PromptKind::ChooseSeats {
        choices,
        least,
        most,
    } = &mark.kind
    else {
        panic!("expected seats, got {:?}", mark.kind);
    };
    assert_eq!(choices, &(0..=DRIFTER).map(SeatId).collect::<Vec<_>>());
    assert_eq!((*least, *most), (1, 1));
    assert_eq!(mark.standing, Standing::Offered);

    answer(&mut a, &mark, Answer::Seats(vec![SeatId(3)]));
    assert_eq!(
        board_prompt(&a, "place-mark").current,
        Some(Answer::Seats(vec![SeatId(3)]))
    );
    a.submit(narrator("reveal", &[])).unwrap();
    let marked: Vec<u16> = (0..7).filter(|n| decoy(&a, *n).is_some()).collect();
    assert_eq!(marked, [3]);

    // Without the keeper, there's nothing to place.
    let table = [
        "lamp", "gull", "heron", "eel", "drifter", "brewer", "candle",
    ];
    let a = dealt(&game, &table);
    assert_eq!(board_prompts(&a, "place-mark"), Vec::<Prompt>::new());
}

#[test]
fn players_never_see_what_the_narrator_picks_for_them() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    let shown = |a: &Authority<'_>| -> Vec<String> {
        (0..7)
            .map(|n| serde_json::to_string(&a.view(Viewer::Seat(SeatId(n)))).unwrap())
            .collect()
    };
    let before = shown(&a);
    let belief = board_prompt(&a, "pick-belief");
    answer(&mut a, &belief, options(&["reed"]));
    let bluffs = board_prompt(&a, "pick-bluffs");
    answer(&mut a, &bluffs, options(&["heron", "wick", "hermit"]));
    let mark = board_prompt(&a, "place-mark");
    answer(&mut a, &mark, Answer::Seats(vec![SeatId(1)]));
    let after = shown(&a);
    assert_eq!(before, after, "the picks change nothing a player sees");
    for (n, view) in after.iter().enumerate() {
        for word in ["pick-belief", "pick-bluffs", "place-mark", "setup-"] {
            assert!(!view.contains(word), "seat {n} sees {word}");
        }
    }
}

#[test]
fn bluffs_that_take_every_spare_warden_still_leave_the_drifter_a_belief() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    // Heron, wick and reed are the only wardens out of play, and all three are made bluffs.
    let list = ["heron", "wick", "reed"].map(role_name).to_vec();
    a.submit(narrator("bluffs", &[("roles", Value::List(list))]))
        .unwrap();

    // The belief comes first: the drifter can still be given any of them.
    let belief = board_prompt(&a, "pick-belief");
    assert_eq!(option_ids(&belief), set(&["heron", "wick", "reed"]));
    a.submit(narrator("reveal", &[])).unwrap();
    let drifter = Subject::Seat(SeatId(DRIFTER));
    let believed = truth(&a, drifter, &BELIEVES).expect("the drifter believes something");
    let believed = believed.as_name().unwrap().to_string();
    assert!(["heron", "wick", "reed"].contains(&believed.as_str()));
    // The bluff it took is drawn again, so the wisp still has three, none of them believed.
    let bluffs = names(&truth(&a, Subject::Game, &BLUFFS).unwrap());
    assert_eq!(bluffs.len(), 3);
    assert!(
        !bluffs.contains(&believed),
        "{believed} is believed and a bluff"
    );
}

#[test]
fn the_bluffs_are_offered_once_each_seat_that_believes_has_a_belief() {
    let game = game_with(7, Mode::ByHand, config());
    let mut a = dealt(&game, &SEVEN);
    assert_eq!(
        board_prompts(&a, "pick-bluffs"),
        Vec::<Prompt>::new(),
        "picking bluffs first could leave the drifter nothing to believe"
    );
    let belief = board_prompt(&a, "pick-belief");
    answer(&mut a, &belief, options(&["wick"]));
    assert_eq!(
        option_ids(&board_prompt(&a, "pick-bluffs")),
        set(&["heron", "reed", "hermit"])
    );

    // Without a drifter in play, the bluffs are offered at once.
    let a = dealt(
        &game,
        &[
            "lamp", "gull", "keeper", "eel", "hermit", "brewer", "candle",
        ],
    );
    assert_eq!(
        option_ids(&board_prompt(&a, "pick-bluffs")),
        set(&["heron", "wick", "reed", "drifter"])
    );
}
