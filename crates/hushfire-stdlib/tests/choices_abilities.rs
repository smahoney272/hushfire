//! Abilities hear each round's result when it closes. What they do is told to the table, deaths
//! first, as the vote tells what abilities do.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Fact, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::{Projection, PublicView, SeatView};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::choices::{CHOICES, Choices};
use serde_json::{Value as Json, json};

const TALK: PhaseId = PhaseId(name!("talk"));
const ANA: SeatId = SeatId(0);
const BEN: SeatId = SeatId(1);
const CAI: SeatId = SeatId(2);
const DEE: SeatId = SeatId(3);

/// A game of four seats whose choices module hears with these abilities, held by the game.
fn game(abilities: &[Json]) -> Game {
    game_with(abilities, Value::Unit)
}

/// As [`game`], with the Narrator asked for the abilities' choices.
fn asking(abilities: &[Json]) -> Game {
    let settings = Value::Map(
        [(name!("narrator-choices"), Value::Name(name!("ask")))]
            .into_iter()
            .collect(),
    );
    game_with(abilities, settings)
}

fn game_with(abilities: &[Json], settings: Value) -> Game {
    let ids: Vec<Json> = abilities.iter().map(|a| a["id"].clone()).collect();
    let defs: Vec<Json> = abilities.iter().map(|a| json!({ "ability": a })).collect();
    let rules = json!({
        "roles": { "village": {} },
        "abilities": defs,
        "game-abilities": ids,
        "decls": { "events": { "howl": "public" } },
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    let plan = PhasePlan {
        start: TALK,
        phases: vec![Phase {
            id: TALK,
            modules: vec![ModuleUse {
                module: CHOICES,
                settings,
            }],
            exits: vec![Exit {
                when: Trigger::Advance,
                to: Transition::End,
            }],
        }],
    };
    let choices = Choices::with_rules(Arc::new(rules));
    Game::new(plan, vec![Box::new(choices)], 4).unwrap()
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(5), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn command(by: Actor, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor: by,
        module: CHOICES,
        action: Name::new(action).unwrap(),
        args,
    })
}

fn narrator(a: &mut Authority<'_>, action: &str, args: Value) {
    a.submit(command(Actor::Facilitator, action, args)).unwrap();
}

/// The Narrator starts a round of this kind for these seats.
fn start(a: &mut Authority<'_>, kind: &str, who: &[SeatId]) {
    narrator(a, "pick-kind", Value::Name(Name::new(kind).unwrap()));
    let seats = who.iter().copied().map(Value::Seat).collect();
    narrator(a, "start", Value::List(seats));
}

fn choose(a: &mut Authority<'_>, seat: SeatId, answer: Value) {
    a.submit(command(Actor::Seat(seat), "choose", answer))
        .unwrap();
}

/// What a player or the public saw.
fn seen(a: &Authority<'_>, viewer: Viewer) -> Vec<PlayerEvent> {
    match a.project(viewer) {
        Projection::Seat(SeatView { events, .. })
        | Projection::Public(PublicView { events, .. }) => events,
        Projection::Truth(_) => Vec::new(),
    }
}

/// Whether this viewer saw the seat's death announced.
fn saw_death(a: &Authority<'_>, viewer: Viewer, seat: SeatId) -> bool {
    seen(a, viewer).iter().any(|e| {
        matches!(e, PlayerEvent::Announced { about: Subject::Seat(s), fact, value }
            if *s == seat && *fact == Fact(name!("alive")) && *value == Value::Bool(false))
    })
}

fn howls(a: &Authority<'_>, viewer: Viewer) -> usize {
    seen(a, viewer)
        .iter()
        .filter(|e| matches!(e, PlayerEvent::Module { name, .. } if name.as_str() == "howl"))
        .count()
}

/// Whoever is pointed at most dies, and everyone is told.
fn the_most_pointed_at_dies() -> Json {
    json!({
        "id": "pointed-out",
        "trigger": { "event": { "event": "pointing-result", "filter": {
            "not": { "cmp": [{ "field": { "of": "event", "field": "most" } }, "eq", { "lit": "unit" }] },
        } } },
        "body": [{ "kill": { "target": { "field": { "of": "event", "field": "most" } }, "cause": "pointed" } }],
    })
}

/// After a pointing round, everyone dies but two of the living, whom the Narrator spares.
fn all_but_two_die() -> Json {
    let alive = json!({ "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": true } }, "lens": "true" } });
    json!({
        "id": "blast",
        "trigger": { "event": { "event": "pointing-result" } },
        "body": [
            { "let": { "var": "living", "value": { "set": { "players": alive } } } },
            { "pick": { "var": "spared", "from": { "value": { "get": "living" } }, "by": "fac", "n": 2 } },
            { "each": {
                "var": "s",
                "set": { "minus": [{ "value": { "get": "living" } }, { "value": { "get": "spared" } }] },
                "body": [{ "kill": { "target": { "get": "s" }, "cause": "blast", "bypass": true } }],
            } },
        ],
    })
}

/// A pointing round of Ana, Ben and Cai, closed.
fn point_and_close(a: &mut Authority<'_>) {
    start(a, "point", &[ANA, BEN, CAI]);
    choose(a, ANA, Value::Seat(CAI));
    narrator(a, "close", Value::Unit);
}

/// The Narrator's question about an ability's choice, if they're asked one.
fn decision(a: &Authority<'_>) -> Option<Prompt> {
    a.view(Viewer::Truth)
        .narrator
        .unwrap()
        .prompts
        .into_iter()
        .find(|prompt| prompt.label.as_str() == "choice-decide")
}

fn dead(a: &Authority<'_>) -> Vec<SeatId> {
    [ANA, BEN, CAI, DEE]
        .into_iter()
        .filter(|seat| saw_death(a, Viewer::Public, *seat))
        .collect()
}

#[test]
fn with_nobody_to_ask_an_abilitys_pick_is_random() {
    let game = game(&[all_but_two_die()]);
    let mut a = started(&game);
    point_and_close(&mut a);
    assert_eq!(dead(&a).len(), 2);
    assert_eq!(decision(&a), None);
}

#[test]
fn the_narrator_makes_an_abilitys_pick_with_a_random_one_filled_in() {
    let unattended = game(&[all_but_two_die()]);
    let mut drawn = started(&unattended);
    point_and_close(&mut drawn);
    let spared: Vec<SeatId> = [ANA, BEN, CAI, DEE]
        .into_iter()
        .filter(|seat| !dead(&drawn).contains(seat))
        .collect();

    let game = asking(&[all_but_two_die()]);
    let mut a = started(&game);
    point_and_close(&mut a);
    assert_eq!(
        dead(&a),
        Vec::<SeatId>::new(),
        "nobody dies until the Narrator says"
    );
    let question = decision(&a).expect("the Narrator is asked");
    assert_eq!(
        question.kind,
        PromptKind::ChooseSeats {
            choices: vec![ANA, BEN, CAI, DEE],
            least: 2,
            most: 2,
        }
    );
    assert_eq!(
        question.suggested,
        Some(Answer::Seats(spared)),
        "the same random draw"
    );
    assert_eq!(question.current, None, "suggested, not given");
    assert_eq!(question.wording.key.as_str(), "choice-decide");

    narrator(
        &mut a,
        "decide",
        Value::List(vec![Value::Seat(BEN), Value::Seat(DEE)]),
    );
    assert_eq!(dead(&a), vec![ANA, CAI]);
    assert_eq!(decision(&a), None);
}

#[test]
fn only_the_narrator_sees_what_they_are_asked_to_pick() {
    let game = asking(&[all_but_two_die()]);
    let mut a = started(&game);
    point_and_close(&mut a);
    assert!(decision(&a).is_some());
    for viewer in [
        Viewer::Public,
        Viewer::Seat(ANA),
        Viewer::Seat(BEN),
        Viewer::Seat(DEE),
    ] {
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(
            !view.contains("choice-decide"),
            "{viewer:?} sees the question"
        );
        assert!(!view.contains("blast"), "{viewer:?} sees the ability");
        let told = serde_json::to_string(&a.story(viewer)).unwrap();
        assert!(
            !told.contains("decid"),
            "{viewer:?} is told of the question"
        );
    }
}

#[test]
fn the_narrators_pick_must_fit_and_holds_up_the_next_round() {
    let game = asking(&[all_but_two_die()]);
    let mut a = started(&game);
    point_and_close(&mut a);
    for wrong in [
        Value::List(vec![Value::Seat(BEN)]),
        Value::List(vec![Value::Seat(BEN), Value::Seat(BEN)]),
        Value::List(vec![Value::Seat(BEN), Value::Seat(SeatId(9))]),
        Value::Unit,
    ] {
        assert!(
            a.submit(command(Actor::Facilitator, "decide", wrong.clone()))
                .is_err(),
            "{wrong:?}"
        );
    }
    narrator(&mut a, "pick-kind", Value::Name(name!("point")));
    let refused = a.submit(command(
        Actor::Facilitator,
        "start",
        Value::List(vec![Value::Seat(ANA)]),
    ));
    assert!(refused.is_err(), "a round waits for the Narrator's pick");
    assert!(
        a.submit(command(
            Actor::Seat(ANA),
            "decide",
            Value::List(vec![Value::Seat(ANA), Value::Seat(BEN)])
        ))
        .is_err()
    );
    assert!(
        a.submit(command(Actor::Facilitator, "decide", Value::Unit))
            .is_err()
    );
    narrator(
        &mut a,
        "decide",
        Value::List(vec![Value::Seat(ANA), Value::Seat(BEN)]),
    );
    assert_eq!(dead(&a), vec![CAI, DEE]);
    assert!(
        a.submit(command(
            Actor::Facilitator,
            "decide",
            Value::List(vec![Value::Seat(ANA), Value::Seat(BEN)])
        ))
        .is_err(),
        "nothing left to decide"
    );
}

#[test]
fn an_ability_hears_a_pointing_result_and_its_death_is_told_to_everyone() {
    let game = game(&[the_most_pointed_at_dies()]);
    let mut a = started(&game);
    start(&mut a, "point", &[ANA, BEN, CAI]);
    choose(&mut a, ANA, Value::Seat(CAI));
    choose(&mut a, BEN, Value::Seat(CAI));
    choose(&mut a, CAI, Value::Seat(ANA));
    narrator(&mut a, "close", Value::Unit);
    for viewer in [Viewer::Public, Viewer::Seat(ANA), Viewer::Seat(CAI)] {
        assert!(saw_death(&a, viewer, CAI), "{viewer:?}");
    }
    assert!(!saw_death(&a, Viewer::Public, ANA));
}

#[test]
fn an_ability_hears_a_duel_result() {
    let howl = json!({
        "id": "howl-at-duels",
        "trigger": { "event": { "event": "duel-result" } },
        "body": [{ "emit": { "event": "howl" } }],
    });
    let game = game(&[howl]);
    let mut a = started(&game);
    start(&mut a, "duel", &[ANA, BEN]);
    assert_eq!(howls(&a, Viewer::Public), 0);
    narrator(&mut a, "close", Value::Unit);
    assert_eq!(howls(&a, Viewer::Public), 1);
}

/// A countdown that runs out by itself is heard as well.
#[test]
fn an_ability_hears_a_countdown_that_runs_out() {
    let game = game(&[the_most_pointed_at_dies()]);
    let mut a = started(&game);
    start(&mut a, "countdown", &[ANA, BEN, CAI]);
    choose(&mut a, ANA, Value::Seat(BEN));
    choose(&mut a, CAI, Value::Seat(BEN));
    a.submit(Input::TimerFired {
        deadline: hushfire_stdlib::choices::COUNTDOWN_DEADLINE,
    })
    .unwrap();
    assert!(saw_death(&a, Viewer::Public, BEN));
}
