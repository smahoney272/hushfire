//! Decks, hands and choosing which cards to give up. Mostly, who can't see which.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::cards::{CARD, CARDS, CARDS_DONE, CARDS_TIMER, Cards, HAND};
use hushfire_stdlib::missions::leader::{LEADER_CHOSEN, LEADER_MODULE, Leader};
use hushfire_stdlib::missions::tracks::{TRACKS_COUNTED, TRACKS_MODULE, Tracks};
use hushfire_stdlib::setup::TEAM;
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const DEAL: PhaseId = PhaseId(name!("deal"));
const LEAD: PhaseId = PhaseId(name!("lead"));
const PLAY: PhaseId = PhaseId(name!("play"));
const COUNT: PhaseId = PhaseId(name!("count"));

fn deck() -> Json {
    json!({ "fill": "deck", "with": { "rope": 6, "lamp": 6 } })
}

/// Settings as a pack writes them.
fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Unit,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
        Json::String(s) => Value::Name(Name::new(s.as_str()).unwrap()),
        Json::Array(items) => Value::List(items.iter().map(value).collect()),
        Json::Object(entries) => Value::Map(
            entries
                .iter()
                .map(|(k, v)| (Name::new(k.as_str()).unwrap(), value(v)))
                .collect(),
        ),
    }
}

/// Cards are dealt once with `deal`, and then every round has a leader and does `play`.
fn plan(deal: &Json, play: &Json) -> PhasePlan {
    let phase = |id, module, settings: &Json, on, to| Phase {
        id,
        exits: vec![
            Exit {
                when: Trigger::Event {
                    module: ModuleId::clone(&module),
                    name: on,
                },
                to: Transition::To(to),
            },
            Exit {
                when: Trigger::Advance,
                to: Transition::End,
            },
        ],
        modules: vec![ModuleUse {
            module,
            settings: value(settings),
        }],
    };
    let tracks = json!({ "tracks": [{ "track": "ropes", "counts": [
        { "module": "cards", "event": "card-played", "where": { "card": "rope" } },
    ] }] });
    let first = json!({ "first": "first-seat" });
    PhasePlan {
        start: DEAL,
        phases: vec![
            phase(DEAL, CARDS, deal, CARDS_DONE, LEAD),
            phase(LEAD, LEADER_MODULE, &first, LEADER_CHOSEN, PLAY),
            phase(PLAY, CARDS, play, CARDS_DONE, COUNT),
            phase(COUNT, TRACKS_MODULE, &tracks, TRACKS_COUNTED, LEAD),
        ],
    }
}

fn game(deal: &Json, play: &Json) -> Game {
    let play = json!({ "steps": play, "seconds": 30 });
    build(&json!({ "steps": deal }), &play)
}

fn build(deal: &Json, play: &Json) -> Game {
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Cards::default()),
        Box::new(Leader),
        Box::new(Tracks::default()),
    ];
    let flow = plan(deal, play);
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    flow.check_settings(&all).unwrap();
    Game::new(flow, modules, 4).unwrap()
}

/// Everyone has three cards, and then each picks one to put down, every round.
fn everyone_puts(shown: bool) -> Game {
    game(
        &json!([deck(), { "deal": 3 }]),
        &json!([{ "put": 1, "shown": shown }]),
    )
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

fn dies(a: &mut Authority<'_>, seat: u16) {
    a.submit(edit(Edit::Announce {
        about: Subject::Seat(SeatId(seat)),
        fact: Fact(name!("alive")),
        value: Value::Bool(false),
    }))
    .unwrap();
}

fn leaves(a: &mut Authority<'_>, seat: u16) {
    a.submit(edit(Edit::Leave { seat: SeatId(seat) })).unwrap();
}

fn by(actor: Actor, action: Name, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module: CARDS,
        action,
        args,
    })
}

fn pick(a: &mut Authority<'_>, seat: u16, card: &str) {
    let card = value(&json!(card));
    a.submit(by(Actor::Seat(SeatId(seat)), name!("pick"), card))
        .unwrap();
}

fn names(cards: &[Value]) -> Vec<String> {
    let names = cards.iter().map(|c| c.as_name().unwrap().to_string());
    names.collect()
}

fn hand(a: &Authority<'_>, seat: u16) -> Vec<String> {
    names(&store::zone(a.state(), Subject::Seat(SeatId(seat)), &HAND))
}

fn zone(a: &Authority<'_>, zone: &str) -> Vec<String> {
    let zone = Name::new(zone).unwrap();
    names(&store::zone(a.state(), Subject::Game, &zone))
}

fn hands(a: &Authority<'_>) -> Vec<usize> {
    (0..4).map(|n| hand(a, n).len()).collect()
}

/// Every card there is, wherever it is.
fn all_cards(a: &Authority<'_>) -> BTreeMap<String, usize> {
    let mut all = BTreeMap::new();
    let held = a.state().seats.iter().flat_map(|seat| hand(a, seat.0));
    let zones = ["deck", "discard", "wall"].iter().flat_map(|z| zone(a, z));
    for card in held.chain(zones) {
        *all.entry(card).or_default() += 1;
    }
    all
}

fn viewers() -> Vec<Viewer> {
    let seats = (0..4).map(|n| Viewer::Seat(SeatId(n)));
    seats.chain([Viewer::Public]).collect()
}

fn events(a: &Authority<'_>, viewer: Viewer) -> Vec<PlayerEvent> {
    match a.project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => Vec::new(),
    }
}

fn asked(a: &Authority<'_>, n: u16) -> Vec<Prompt> {
    a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts
}

fn waits_for(a: &Authority<'_>) -> Vec<u16> {
    (0..4).filter(|n| !asked(a, *n).is_empty()).collect()
}

fn story(a: &Authority<'_>, key: &str) -> usize {
    let story = a.story(Viewer::Public);
    story.iter().filter(|line| line.text.key == key).count()
}

fn marked(a: &mut Authority<'_>, seat: u16, kind: &Name, times: u16) {
    for owner in 0..times {
        let event = store::place_marker(a.state(), SeatId(seat), kind, SeatId(owner));
        let hushfire_engine::event::Event::TruthSet {
            subject,
            fact,
            value,
        } = event
        else {
            panic!("a marker is a fact");
        };
        a.submit(edit(Edit::Truth {
            subject,
            fact,
            value,
        }))
        .unwrap();
    }
}

// Dealing -------------------------------------------------------------------------------------

#[test]
fn a_deck_is_shuffled_and_dealt_and_every_card_is_somewhere() {
    let game = everyone_puts(false);
    let a = started(&game);
    assert_eq!(hands(&a), [3; 4]);
    assert_eq!(zone(&a, "deck").len(), 0);
    let all = BTreeMap::from([("lamp".to_owned(), 6), ("rope".to_owned(), 6)]);
    assert_eq!(all_cards(&a), all);
    let badges = a.view(Viewer::Public).table.seats;
    let counted = |seat: &hushfire_engine::screen::view::Seat| {
        seat.badges.iter().any(|b| b.key == "cards-in-hand")
    };
    assert!(badges.iter().all(counted), "everyone sees how many");
}

#[test]
fn a_player_is_told_their_own_hand_and_nobody_elses() {
    let game = everyone_puts(false);
    let a = started(&game);
    for viewer in viewers() {
        let told = events(&a, viewer).into_iter().filter_map(|e| match e {
            PlayerEvent::Learned { about, fact, value } if fact.0.as_str() == "card" => {
                Some((about, names(value.as_list().unwrap())))
            }
            _ => None,
        });
        let own = match viewer {
            Viewer::Seat(seat) => vec![(Subject::Seat(seat), hand(&a, seat.0))],
            _ => vec![],
        };
        assert_eq!(told.collect::<Vec<_>>(), own);
    }
}

#[test]
fn a_deck_that_runs_short_is_refilled_or_deals_what_it_has() {
    let deal = json!([deck(), { "deal": 2 }, { "put": 2, "to": "discard" }]);
    let play = |refill: Json| json!([{ "deal": 2, "refill": refill }, { "put": 2 }]);
    let refilled = game(&deal, &play(json!("discard")));
    let a = started(&refilled);
    // Nobody has more cards than they put down, so nobody is asked and it goes round until the
    // engine stops a game that never waits.
    assert!(story(&a, "deck-refilled") > 0);
}

#[test]
fn dealing_up_to_a_number_fills_hands() {
    let play =
        json!([{ "deal": 3, "who": "leader", "up-to": true }, { "put": 1, "who": "leader" }]);
    let game = game(&json!([deck(), { "deal": 1 }]), &play);
    let mut a = started(&game);
    assert_eq!(hands(&a), [3, 1, 1, 1]);
    pick(&mut a, 0, "card-1");
    assert_eq!(hands(&a), [2, 3, 1, 1], "the next leader draws two");
}

// Picking -------------------------------------------------------------------------------------

#[test]
fn cards_put_down_unseen_are_known_only_to_whoever_had_them() {
    let game = everyone_puts(false);
    let mut a = started(&game);
    let mine = hand(&a, 1);
    let others: Vec<Viewer> = viewers()
        .into_iter()
        .filter(|v| *v != Viewer::Seat(SeatId(1)))
        .collect();
    let shown = |a: &Authority<'_>, v| (a.view(v), a.project(v));
    let before: Vec<_> = others.iter().map(|v| shown(&a, *v)).collect();
    pick(&mut a, 1, "card-2");
    for (viewer, before) in others.iter().zip(before) {
        assert_eq!(shown(&a, *viewer), before, "not even that Ben picked");
    }
    // They can change their mind.
    pick(&mut a, 1, "card-1");
    for n in [0, 2, 3] {
        pick(&mut a, n, "card-1");
    }
    assert_eq!(hand(&a, 1), mine[1..]);
    assert_eq!(zone(&a, "discard").len(), 4);
    assert_eq!((story(&a, "cards-put"), story(&a, "card-played")), (4, 0));
    let public = format!("{:?}", events(&a, Viewer::Public));
    assert!(!public.contains("rope") && !public.contains("lamp"));
}

#[test]
fn cards_put_down_for_all_to_see_can_move_a_track() {
    let game = everyone_puts(true);
    let mut a = started(&game);
    let first: Vec<String> = (0..4).map(|n| hand(&a, n).remove(0)).collect();
    for n in 0..4 {
        pick(&mut a, n, "card-1");
    }
    assert_eq!(zone(&a, "discard"), first);
    let ropes = first.iter().filter(|card| *card == "rope").count();
    let tracks = a.state().truth.get(Subject::Game, &Fact(name!("tracks")));
    let counted = tracks.unwrap().get(&name!("ropes")).unwrap().as_int();
    assert_eq!(counted, i64::try_from(ropes).ok());
}

#[test]
fn a_pick_has_to_be_ones_own_cards_and_as_many_as_asked() {
    let game = game(
        &json!([deck(), { "deal": 3 }]),
        &json!([{ "put": 2, "who": "leader" }]),
    );
    let mut a = started(&game);
    assert_eq!(waits_for(&a), [0]);
    let mut refused = |seat, args: Json| {
        let input = by(Actor::Seat(SeatId(seat)), name!("pick"), value(&args));
        a.submit(input).unwrap_err().reason().to_string()
    };
    assert_eq!(refused(1, json!(["card-1", "card-2"])), "not-allowed");
    for wrong in [
        json!("card-1"),
        json!(["card-1", "card-1"]),
        json!(["card-1", "card-4"]),
        json!(["card-0", "card-1"]),
        json!(["rope", "lamp"]),
    ] {
        assert_eq!(refused(0, wrong), "bad-answer");
    }
}

#[test]
fn whoever_abilities_marked_puts_down_a_card_for_each_marker() {
    let who = json!({ "marked": "owes" });
    let play = json!([{ "put": 1, "who": "leader" }, { "put": 1, "who": who, "shown": true }]);
    let game = game(&json!([deck(), { "deal": 3 }]), &play);
    let mut a = started(&game);
    marked(&mut a, 2, &name!("owes"), 2);
    pick(&mut a, 0, "card-1");
    assert_eq!(waits_for(&a), [2]);
    a.submit(by(
        Actor::Seat(SeatId(2)),
        name!("pick"),
        value(&json!(["card-1", "card-3"])),
    ))
    .unwrap();
    assert_eq!(hands(&a), [2, 3, 1, 3]);
    assert_eq!(
        store::count_markers(a.state(), SeatId(2), &name!("owes")),
        0
    );
}

#[test]
fn a_leader_can_draw_drop_one_and_pass_the_rest_on() {
    // What a government does with a policy deck.
    let play = json!([
        { "deal": 3, "who": "leader" },
        { "put": 1, "who": "leader" },
        { "hand-to": { "marked": "partner" }, "who": "leader" },
        { "put": 1, "who": { "marked": "enacts" } },
        { "put": 1, "who": { "marked": "played" }, "to": "wall", "shown": true },
    ]);
    let game = game(&json!([deck()]), &play);
    let mut a = started(&game);
    marked(&mut a, 3, &name!("partner"), 1);
    marked(&mut a, 3, &name!("enacts"), 1);
    marked(&mut a, 3, &name!("played"), 1);
    pick(&mut a, 0, "card-1");
    assert_eq!(hands(&a), [0, 0, 0, 2]);
    assert_eq!(waits_for(&a), [3]);
    pick(&mut a, 3, "card-2");
    assert_eq!((zone(&a, "wall").len(), zone(&a, "discard").len()), (1, 2));
    assert_eq!(story(&a, "hand-given"), 1);
}

#[test]
fn whoever_has_no_cards_left_is_out() {
    let leader = json!({ "put": 1, "who": "leader" });
    let play = json!([leader, { "out": "empty-handed" }, leader]);
    let game = game(&json!([deck(), { "deal": 2 }]), &play);
    let mut a = started(&game);
    let alive = |a: &Authority<'_>| -> Vec<bool> {
        let seats = a.view(Viewer::Public).table.seats;
        seats.iter().map(|seat| seat.alive).collect()
    };
    // Ana's last card goes without a question, so she's out when the next round looks.
    pick(&mut a, 0, "card-1");
    assert_eq!((hands(&a), alive(&a)), (vec![0, 2, 2, 2], vec![true; 4]));
    let told = a.view(Viewer::Seat(SeatId(0))).you.unwrap().told;
    let last = told.last().unwrap();
    let none = value(&json!(["none"]));
    assert_eq!((&last.fact, &last.value), (&CARD, &(&none).into()));
    pick(&mut a, 1, "card-1");
    assert_eq!(alive(&a), [false, true, true, true]);
}

// Dealing in stages ---------------------------------------------------------------------------

/// Loyalty cards kept apart from the hand: one for everyone, and then another for each leader, who
/// has a question to answer before the next.
fn loyalty(first: &Json, second: &Json) -> Game {
    let turns = json!({ "turns": { "turncoat": "raiders" } });
    let deal = json!({ "kept-in": "loyalty", "steps": [
        { "fill": "loyalties", "with": first },
        { "deal": 1, "from": "loyalties" },
        turns,
    ] });
    let play = json!({ "kept-in": "loyalty", "steps": [
        { "fill": "loyalties", "with": second },
        { "deal": 1, "from": "loyalties", "who": "leader" },
        turns,
        { "put": 1, "to": "spent", "who": "leader" },
    ] });
    build(&deal, &play)
}

fn dealt(game: &Game, seed: u64) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn team(a: &Authority<'_>, seat: u16) -> Option<String> {
    let team = a.state().truth.get(Subject::Seat(SeatId(seat)), &TEAM);
    Some(team?.as_name()?.to_string())
}

/// What a viewer was told, as fact and value.
fn learned(a: &Authority<'_>, viewer: Viewer) -> Vec<(String, Value)> {
    let events = events(a, viewer).into_iter();
    let told = events.filter_map(|e| match e {
        PlayerEvent::Learned { fact, value, .. } => Some((fact.0.to_string(), value)),
        _ => None,
    });
    told.collect()
}

#[test]
fn a_card_dealt_later_can_change_its_players_team() {
    let loyal = json!({ "faithful": 4 });
    let game = loyalty(&loyal, &json!({ "turncoat": 1 }));
    let mut a = dealt(&game, 7);
    let teams = |a: &Authority<'_>| -> Vec<bool> { (0..4).map(|n| team(a, n).is_some()).collect() };
    assert_eq!(teams(&a), [true, false, false, false], "Ana leads");
    let told = learned(&a, Viewer::Seat(SeatId(0)));
    let cards = value(&json!(["faithful", "turncoat"]));
    assert!(told.contains(&("loyalty".to_owned(), cards)));
    let joined = ("team".to_owned(), value(&json!("raiders")));
    assert_eq!(told.last(), Some(&joined));
    assert_eq!(learned(&a, Viewer::Public), []);
    let badges = a.view(Viewer::Public).table.seats;
    assert!(
        badges
            .iter()
            .all(|seat| seat.badges.iter().all(|b| b.key != "cards-in-hand"))
    );
    pick(&mut a, 0, "card-1");
    assert_eq!(teams(&a), [true, true, false, false], "and then Ben");
}

#[test]
fn nobody_else_can_tell_who_a_card_turned() {
    let one = json!({ "faithful": 3, "turncoat": 1 });
    let game = loyalty(&one, &json!({ "faithful": 1 }));
    let games: Vec<Authority<'_>> = (0..12).map(|seed| dealt(&game, seed)).collect();
    let turned = |a: &Authority<'_>| (0..4).find(|n| team(a, *n).is_some()).unwrap();
    let first = &games[0];
    let mut others = games[1..]
        .iter()
        .filter(|a| turned(a) != turned(first))
        .peekable();
    assert!(others.peek().is_some());
    for other in others {
        let holders = [turned(first), turned(other)].map(|n| Viewer::Seat(SeatId(n)));
        for viewer in viewers().into_iter().filter(|v| !holders.contains(v)) {
            assert_eq!(first.project(viewer), other.project(viewer));
            assert_eq!(first.view(viewer), other.view(viewer));
        }
    }
}

// Time, and people who go ---------------------------------------------------------------------

#[test]
fn out_of_time_the_rest_is_picked_at_random() {
    let game = everyone_puts(false);
    let mut a = started(&game);
    let mine = hand(&a, 1);
    pick(&mut a, 1, "card-1");
    let deadline = CARDS_TIMER;
    a.submit(Input::TimerFired { deadline }).unwrap();
    assert_eq!(hands(&a), [2; 4]);
    assert_eq!(hand(&a, 1), mine[1..], "what they picked still counts");
}

#[test]
fn nobody_waits_for_someone_who_died_or_left() {
    let game = everyone_puts(false);
    for goes in [dies, leaves] {
        let mut a = started(&game);
        for n in 0..3 {
            pick(&mut a, n, "card-1");
        }
        goes(&mut a, 3);
        assert_eq!(zone(&a, "discard").len(), 3);
    }
}

#[test]
fn settings_with_a_mistake_are_refused_in_words() {
    let wrong = |steps: Json| {
        let settings = value(&json!({ "steps": steps }));
        Cards::default()
            .check_settings(&PLAY, &settings)
            .unwrap_err()
    };
    let steps = "steps must be steps that each start with fill, deal, put, hand-to, turns or out";
    assert_eq!(wrong(json!([{ "burn": 1 }])), steps);
    assert_eq!(wrong(json!([])), "steps must be a list of steps");
    assert_eq!(
        wrong(json!([{ "fill": "deck" }])),
        "fill needs with to be set too"
    );
    assert_eq!(
        wrong(json!([{ "deal": 1, "who": "nobody" }])),
        "who must be everyone, leader, team, or { marked: … }"
    );
    assert_eq!(
        wrong(json!([{ "hand-to": "team" }])),
        "hand-to must be from one player to another"
    );
    let kept = value(&json!({ "kept-in": "team", "steps": [{ "deal": 1 }] }));
    let kept = Cards::default().check_settings(&PLAY, &kept).unwrap_err();
    assert_eq!(kept, "kept-in must be a name of its own, such as loyalty");
    let ends = |settings: Json| {
        let ends = Cards::default().unattended(&value(&settings));
        ends == Unattended::Ends(vec![CARDS_DONE])
    };
    assert!(ends(json!({ "steps": [{ "deal": 1 }] })));
    assert!(!ends(json!({ "steps": [{ "put": 1 }] })));
    assert!(ends(json!({ "steps": [{ "put": 1 }], "seconds": 9 })));
}

// Whole games ---------------------------------------------------------------------------------

/// What a pack would word.
const PACK_WORDING: &str = "
card-rope = Rope
card-lamp = Lamp
zone-wall = the wall
track-ropes = Ropes
";

/// Plays the game by picking among every answer anyone could give, with a timer now and then.
fn step(a: &mut Authority<'_>, pick: usize) {
    if pick.is_multiple_of(7)
        && let Some(deadline) = a.state().deadlines.keys().next().cloned()
    {
        a.submit(Input::TimerFired { deadline }).unwrap();
        return;
    }
    let mut open: Vec<(Viewer, PromptAnswer)> = check::open_answers(a);
    let ends = |id: &str| id.starts_with("declare-") || id.starts_with("advance");
    open.retain(|(_, answer)| !ends(&answer.prompt.0));
    let (by, answer) = open[pick % open.len()].clone();
    a.answer(by, &answer).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// However it's played, no card is lost or made, every prompt can be answered, everything
    /// shown is worded, and the log replays and runs again the same.
    #[test]
    fn games_hold_together_however_they_are_played(
        seed: u64,
        shown: bool,
        picks in prop::collection::vec(any::<usize>(), 1..50),
    ) {
        let play = json!([
            { "deal": 3, "up-to": true, "refill": "discard" },
            { "put": 1, "shown": shown },
            { "put": 1, "who": "leader", "to": "deck", "shuffle": true },
        ]);
        let game = game(&json!([deck()]), &play);
        let words = check::messages(&[PACK_WORDING, ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        let all = all_cards(&a);
        for pick in picks {
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            for viewer in check::viewers(&a) {
                for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            step(&mut a, pick);
            prop_assert_eq!(&all_cards(&a), &all);
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }

    /// Swapping two cards that nobody has been shown changes nothing for anyone but whoever holds
    /// them, as long as they're put down unseen.
    #[test]
    fn a_hand_shows_to_nobody_else(seed: u64, answers in prop::collection::vec(0..2_usize, 1..12)) {
        let game = everyone_puts(false);
        let [mut one, mut other] = ["rope", "lamp"].map(|card| {
            let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
            a.submit(Input::Start).unwrap();
            let zones = value(&json!({ "hand": [card, card] }));
            a.submit(edit(Edit::Truth {
                subject: Subject::Seat(SeatId(2)),
                fact: Fact(name!("zones")),
                value: zones,
            }))
            .unwrap();
            a
        });
        for (n, answer) in (0..4).cycle().zip(answers) {
            for a in [&mut one, &mut other] {
                let prompt = asked(a, n).pop();
                if let Some(prompt) = prompt {
                    let card = Name::new(format!("card-{}", answer + 1)).unwrap();
                    let answer = PromptAnswer {
                        prompt: prompt.id,
                        for_seat: None,
                        answer: Answer::Options(vec![card]),
                    };
                    // By the second round there's only one card, and nobody is asked.
                    a.answer(Viewer::Seat(SeatId(n)), &answer).unwrap();
                }
            }
            for viewer in viewers().into_iter().filter(|v| *v != Viewer::Seat(SeatId(2))) {
                prop_assert_eq!(one.project(viewer), other.project(viewer));
                prop_assert_eq!(one.view(viewer), other.view(viewer));
            }
        }
    }
}
