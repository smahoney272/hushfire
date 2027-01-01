//! How games end: end checks by category and by how many are alive, results abilities declare,
//! and abilities that block a win or change who won.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::end_check::{EndCheck, declare};
use hushfire_stdlib::day::vote::execute;
use serde_json::{Value as Json, json};
use support::{DUSK, NIGHT, Table, end_check, game_checking, map, n, seat, viewer};

/// The seats: 0 the pack's wisp, 1 a thrall in the pack, the rest the village.
fn seats(count: u16) -> Value {
    let mut seats = vec![
        map(&[("team", n("pack")), ("category", n("wisp"))]),
        map(&[("team", n("pack")), ("category", n("thrall"))]),
    ];
    seats.extend((2..count).map(|_| n("village")));
    Value::List(seats)
}

/// Rules with these abilities, held by the game itself.
fn rules(abilities: &[Json]) -> Arc<Rules> {
    let ids: Vec<Json> = abilities.iter().map(|a| a["id"].clone()).collect();
    let defs: Vec<Json> = abilities.iter().map(|a| json!({ "ability": a })).collect();
    let rules = json!({
        "roles": { "pack": {}, "village": {} },
        "abilities": defs,
        "game-abilities": ids,
    });
    Arc::new(Rules::compile(serde_json::from_value(rules).unwrap()).unwrap())
}

/// End-check settings with these rules.
fn checking(rules: &[Value]) -> Value {
    map(&[("rules", Value::List(rules.to_vec()))])
}

fn rule(entries: &[(&str, Value)]) -> Value {
    map(entries)
}

/// The usual Narrator-led rules: the village wins when no wisp is left, the pack with two alive.
fn wisp_rules() -> Value {
    checking(&[
        rule(&[
            ("wins", n("village")),
            ("when", n("none-left")),
            ("category", n("wisp")),
        ]),
        rule(&[
            ("wins", n("pack")),
            ("when", n("alive-at-most")),
            ("count", Value::Int(2)),
        ]),
    ])
}

fn game(abilities: &[Json], check: &Value, count: u16) -> Game {
    game_checking(rules(abilities), seats(count), Value::Unit, check)
}

/// Executes `target` from the voting phase, which then moves on to `dusk` and its end check.
fn executes(t: &mut Table<'_>, target: u16) {
    t.ok(execute(seat(target)));
}

/// Moves from `night` to the next day's voting.
fn next_day(t: &mut Table<'_>) {
    for _ in 0..2 {
        t.ok(Input::Advance {
            by: Actor::Facilitator,
        });
    }
}

fn winner(t: &Table<'_>) -> Option<Value> {
    let won = t.seen_named(Viewer::Public, "team-won");
    won.last()
        .map(|data| data.get(&name!("team")).unwrap().clone())
}

// Rules by category and by how many are alive -------------------------------------------------

#[test]
fn the_village_wins_when_no_seat_of_a_category_is_left() {
    let game = game(&[], &wisp_rules(), 6);
    let mut t = Table::at_voting(&game);
    executes(&mut t, 1);
    assert_eq!(t.phase(), Some(NIGHT), "a thrall isn't the wisp");
    next_day(&mut t);
    executes(&mut t, 0);
    assert!(t.ended());
    assert_eq!(winner(&t), Some(n("village")));
}

#[test]
fn the_pack_wins_when_only_two_are_left() {
    let game = game(&[], &wisp_rules(), 4);
    let mut t = Table::at_voting(&game);
    executes(&mut t, 3);
    assert_eq!(t.phase(), Some(NIGHT), "three are left");
    next_day(&mut t);
    executes(&mut t, 2);
    assert_eq!(winner(&t), Some(n("pack")));
}

#[test]
fn a_rule_by_category_or_count_needs_what_it_counts() {
    let game = |rules: Value| {
        let rules = checking(&[rules]);
        support::plan_checking(seats(4), Value::Unit, &rules)
            .check_settings(&[&EndCheck::default()])
    };
    let cases = [
        (
            rule(&[("wins", n("village")), ("when", n("alive-at-most"))]),
            "count",
        ),
        (
            rule(&[
                ("wins", n("village")),
                ("when", n("none-left")),
                ("of", n("pack")),
                ("category", n("wisp")),
            ]),
            "can't be used together",
        ),
        (
            rule(&[
                ("wins", n("village")),
                ("when", n("only-left")),
                ("count", Value::Int(2)),
            ]),
            "can't be used together",
        ),
    ];
    for (settings, problem) in cases {
        let errors = game(settings).unwrap_err();
        assert!(
            errors.iter().any(|e| e.to_string().contains(problem)),
            "{errors:?}"
        );
    }
}

// Results abilities declare -------------------------------------------------------------------

/// A game ability: when seat 2 is voted out, these win (or lose, or draw).
fn when_two_is_executed(who: &Json, result: &str) -> Json {
    json!({
        "id": "martyr",
        "options": { "flags": { "dead-ok": true } },
        "trigger": { "event": { "event": "death", "filter": { "and": [
            { "cmp": [{ "field": { "of": "event", "field": "victim" } }, "eq", { "lit": { "seat": 2 } }] },
            { "cmp": [{ "field": { "of": "event", "field": "cause" } }, "eq", { "name": "execution" }] },
        ] } } },
        "body": [{ "win": { "who": { "of": [who] }, "result": result } }],
    })
}

#[test]
fn a_result_an_ability_declares_ends_the_game_before_any_rule() {
    let game = game(
        &[when_two_is_executed(&json!({ "name": "pack" }), "win")],
        &wisp_rules(),
        6,
    );
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    assert!(t.ended());
    assert_eq!(winner(&t), Some(n("pack")));
}

#[test]
fn a_seat_in_a_result_wins_for_its_team() {
    let game = game(
        &[when_two_is_executed(
            &json!({ "lit": { "seat": 0 } }),
            "win",
        )],
        &wisp_rules(),
        6,
    );
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    assert_eq!(winner(&t), Some(n("pack")));
}

#[test]
fn a_team_that_loses_hands_the_win_to_the_other_teams() {
    let game = game(
        &[when_two_is_executed(&json!({ "name": "village" }), "lose")],
        &wisp_rules(),
        6,
    );
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    assert_eq!(winner(&t), Some(n("pack")));
}

#[test]
fn a_result_can_be_a_draw() {
    let game = game(
        &[when_two_is_executed(&json!({ "name": "village" }), "draw")],
        &wisp_rules(),
        6,
    );
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    assert!(t.ended());
    assert_eq!(t.seen_named(Viewer::Public, "game-drawn"), [Value::Unit]);
    assert_eq!(t.seen_named(Viewer::Public, "team-won"), []);
}

#[test]
fn nobody_but_the_narrator_learns_a_result_before_the_end_check_announces_it() {
    let game = game(
        &[when_two_is_executed(&json!({ "name": "pack" }), "win")],
        // The result is raised during the vote, and announced by the check at dusk.
        &wisp_rules(),
        6,
    );
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    for v in [Viewer::Public, viewer(0), viewer(2)] {
        assert_eq!(t.seen_named(v, "result"), [], "{v:?}");
    }
}

// Blocks and layers ---------------------------------------------------------------------------

/// The village can't win while seat 5 lives.
fn shield() -> Json {
    json!({
        "id": "shield",
        "trigger": { "intercept": { "event": "team-won", "filter": { "and": [
            { "cmp": [{ "field": { "of": "event", "field": "team" } }, "eq", { "name": "village" }] },
            { "cmp": [{ "attr": { "of": { "lit": { "seat": 5 } }, "facet": "alive" } }, "eq", { "lit": { "bool": true } }] },
        ] } } },
        "body": ["cancel"],
    })
}

#[test]
fn an_ability_can_block_a_win_and_the_game_goes_on() {
    let game = game(&[shield()], &wisp_rules(), 6);
    let mut t = Table::at_voting(&game);
    executes(&mut t, 0);
    assert!(!t.ended());
    assert_eq!(t.phase(), Some(NIGHT));
    assert_eq!(t.seen_named(Viewer::Public, "team-won"), []);
    next_day(&mut t);
    executes(&mut t, 5);
    assert_eq!(winner(&t), Some(n("village")), "the block is gone");
}

#[test]
fn layers_change_who_won_in_order() {
    // Layer 1 turns the village's win into the pack's. Layer 2 turns the pack's back into the
    // village's: it sees what layer 1 did, so the last layer has its say.
    let invert = |id: &str, layer: i64, from: &str, to: &str| {
        json!({
            "id": id,
            "options": { "order": { "layer": layer } },
            "trigger": { "intercept": { "event": "team-won", "filter": {
                "cmp": [{ "field": { "of": "event", "field": "team" } }, "eq", { "name": from }],
            } } },
            "body": [{ "rewrite": { "field": "team", "value": { "name": to } } }],
        })
    };
    let one = [invert("turn", 1, "village", "pack")];
    let game_one = game(&one, &wisp_rules(), 6);
    let mut t = Table::at_voting(&game_one);
    executes(&mut t, 0);
    assert_eq!(winner(&t), Some(n("pack")));
    let won = t.seen_named(Viewer::Public, "team-won");
    assert_eq!(
        won[0].get(&name!("teams")),
        None,
        "the pack wins alone: the village no longer wins"
    );

    let two = [
        invert("turn", 1, "village", "pack"),
        invert("turn-back", 2, "pack", "village"),
    ];
    let game_two = game(&two, &wisp_rules(), 6);
    let mut t = Table::at_voting(&game_two);
    executes(&mut t, 0);
    assert_eq!(winner(&t), Some(n("village")));
}

#[test]
fn the_narrators_declaration_isnt_intercepted() {
    let rules = rules(&[shield()]);
    let game = game_checking(rules, seats(6), Value::Unit, &end_check());
    let mut t = Table::at_voting(&game);
    t.ok(declare(name!("village")));
    assert_eq!(winner(&t), Some(n("village")));
    assert_ne!(t.phase(), Some(DUSK));
}

#[test]
fn a_shared_win_names_every_team() {
    let mut shared = when_two_is_executed(&json!({ "name": "village" }), "co-win");
    shared["body"][0]["win"]["who"] =
        json!({ "of": [{ "name": "village" }, { "lit": { "seat": 0 } }] });
    let game = game(&[shared], &wisp_rules(), 6);
    let mut t = Table::at_voting(&game);
    executes(&mut t, 2);
    let won = t.seen_named(Viewer::Public, "team-won");
    let data = &won[0];
    assert_eq!(
        data.get(&name!("teams")),
        Some(&Value::List(vec![n("village"), n("pack")]))
    );
    let told = EndCheck::default().story(&name!("team-won"), data).unwrap();
    assert_eq!(told.key, "teams-won");
}
