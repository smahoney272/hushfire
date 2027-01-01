//! A test for each ability pattern that no preset and no pack here shows.
//! `docs/design/pattern-coverage.md` lists where every pattern is tested.

use serde_json::{Value as Json, json};

use crate::id::{Name, SeatId};
use crate::layers::Subject;
use crate::value::Value;
use crate::visibility::Viewer;

use super::super::events;
use super::super::run::{Done, LangError};
use super::super::store::Boundary;
use super::{Table, check_declared_visibility, name, preset, role, rules, seat};

const NOTHING: Vec<Value> = Vec::new();

/// An ability that runs each night at a place in the order.
pub(super) fn nightly(id: &str, order: i64, body: Json) -> Json {
    json!({ "ability": {
        "id": id,
        "trigger": { "phase": { "phase": "night" } },
        "body": body,
        "options": { "order": { "first": order, "other": order } },
    } })
}

/// An ability that declares one target, `t`, whom it visits, before it does anything.
pub(super) fn call_on(id: &str, order: i64, body: Json) -> Json {
    let mut a = nightly(id, order, body);
    a["ability"]["signature"] = json!({ "targets": [
        { "var": "t", "from": { "players": null }, "visit": true }
    ] });
    a
}

/// An ability that runs when an event passes a test.
pub(super) fn hears(id: &str, event: &str, filter: Json, body: Json) -> Json {
    json!({ "ability": {
        "id": id,
        "trigger": { "event": { "event": event, "filter": filter } },
        "body": body,
    } })
}

/// An ability that steps in before an event that passes a test.
pub(super) fn stops(id: &str, event: &str, filter: Json, body: Json) -> Json {
    json!({ "ability": {
        "id": id,
        "trigger": { "intercept": { "event": event, "filter": filter } },
        "body": body,
    } })
}

/// Picks any player as `var`, without going to them.
pub(super) fn pick(var: &str) -> Json {
    json!({ "pick": { "var": var, "from": { "players": null } } })
}

/// The night's kill of the seat picked as `t`, with a strength.
pub(super) fn kill(tier: i64) -> Json {
    json!({ "kill": { "target": { "get": "t" }, "cause": "strike", "tier": { "int": tier } } })
}

/// Marks a seat.
pub(super) fn mark(on: Json, kind: &str, until: &str) -> Json {
    json!({ "mark": { "on": on, "kind": kind, "until": until } })
}

/// Tells the holder something.
pub(super) fn tell(fact: &str, value: Json) -> Json {
    json!({ "tell": { "to": { "of": ["me"] }, "fact": fact, "value": value } })
}

/// Whether a field of the event is a value.
pub(super) fn event_is(field: &str, value: Json) -> Json {
    json!({ "cmp": [event(field), "eq", value] })
}

/// A field of the event.
pub(super) fn event(field: &str) -> Json {
    json!({ "field": { "of": "event", "field": field } })
}

/// A field of the logged event being tested.
fn it(field: &str) -> Json {
    json!({ "field": { "of": "it", "field": field } })
}

/// The holder withstands attacks of the first strength.
pub(super) fn tough() -> Json {
    json!({ "ability": { "id": "tough", "trigger": { "static": {
        "query": "defence",
        "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", "me"] },
        "value": { "int": 1 },
    } } } })
}

/// Runs steps at the end of the night, once everyone has acted.
fn react(body: Json) -> Json {
    json!({ "after": { "when": { "step": "react" }, "body": body } })
}

/// A game of a holder, a fiend that visits and strikes, and villagers.
fn game(holder: &[&str], extra: Vec<Json>) -> Json {
    let mut abilities = vec![call_on("strike", 50, json!([kill(1)]))];
    abilities.extend(extra);
    json!({
        "roles": {
            "holder": role("good", "folk", holder),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": abilities,
    })
}

const SEATS: [&str; 4] = ["holder", "fiend", "villager", "villager"];

fn table(holder: &[&str], extra: Vec<Json>) -> Table {
    Table::new(rules(game(holder, extra)), &SEATS)
}

fn night(t: &mut Table, answers: impl IntoIterator<Item = Value>) -> Done {
    t.answer(answers);
    t.enter("night")
}

/// Nobody but the seat learnt the fact.
fn only_seat_learned(t: &Table, s: u16, fact: &str) {
    assert_ne!(t.learned_fact(s, fact), NOTHING);
    for other in t.state.seats.iter().map(|o| o.0).filter(|o| *o != s) {
        assert_eq!(t.learned_fact(other, fact), NOTHING, "seat {other}");
    }
    check_declared_visibility(t);
}

/// `INFO-ROLE-2`
#[test]
fn a_role_check_can_give_the_truth_among_decoys() {
    let mut t = table(
        &["hint"],
        vec![nightly(
            "hint",
            60,
            json!([
                pick("t"),
                { "pick": { "var": "decoy", "by": "rand", "from": { "roles": { "filter": {
                    "cmp": ["it", "ne", { "attr": { "of": { "get": "t" }, "facet": "role", "lens": "true" } }]
                } } } } },
                tell("could-be", json!({ "stmt": { "template": "one-of", "slots": {
                    "who": { "get": "t" },
                    "options": { "set": { "of": [
                        { "attr": { "of": { "get": "t" }, "facet": "role" } }, { "get": "decoy" }
                    ] } },
                } } }))
            ]),
        )],
    );
    night(&mut t, [seat(2), seat(1)]);
    let told = t.learned_fact(0, "could-be");
    let options = told[0].get(&Name::new("options").unwrap()).unwrap();
    let options = options.as_list().unwrap();
    assert_eq!(options.len(), 2);
    assert!(options.contains(&name("fiend")));
    only_seat_learned(&t, 0, "could-be");
}

/// `INFO-BEHAV-1`
#[test]
fn a_player_learns_whether_someone_acted() {
    let mut t = table(
        &["listen"],
        vec![nightly(
            "listen",
            10,
            json!([
                pick("t"),
                react(json!([tell(
                    "went-out",
                    json!({ "test": { "qnt": {
                    "q": "any", "var": "v",
                    "set": { "log": { "event": "visit", "window": "phase" } },
                    "test": { "cmp": [{ "field": { "of": { "get": "v" }, "field": "actor" } }, "eq", { "get": "t" }] },
                } } })
                )]))
            ]),
        )],
    );
    night(&mut t, [seat(1), seat(2)]);
    t.at_step("react");
    night(&mut t, [seat(2), seat(3)]);
    t.at_step("react");
    assert_eq!(
        t.learned_fact(0, "went-out"),
        [Value::Bool(true), Value::Bool(false)]
    );
    only_seat_learned(&t, 0, "went-out");
}

/// `INFO-VISIT-2`
#[test]
fn a_player_is_followed_to_whoever_they_visit() {
    let mut t = table(
        &["follow"],
        vec![nightly(
            "follow",
            10,
            json!([
                pick("t"),
                react(json!([tell(
                    "went-to",
                    json!({ "set": { "project": [
                    { "log": { "event": "visit", "window": "phase", "filter": {
                        "cmp": [it("actor"), "eq", { "get": "t" }]
                    } } },
                    "target"
                ] } })
                )]))
            ]),
        )],
    );
    night(&mut t, [seat(1), seat(3)]);
    t.at_step("react");
    assert_eq!(t.learned_fact(0, "went-to"), [Value::List(vec![seat(3)])]);
    only_seat_learned(&t, 0, "went-to");
}

/// `INFO-VISIT-3`
#[test]
fn a_trap_tells_the_role_of_whoever_comes() {
    let mut t = table(
        &["set-trap", "spring"],
        vec![
            nightly(
                "set-trap",
                10,
                json!([pick("t"), mark(json!({ "get": "t" }), "trap", "dawn")]),
            ),
            hears(
                "spring",
                "visit",
                json!({ "has": { "on": event("target"), "kind": "trap", "owner": "me" } }),
                json!([tell(
                    "visitor-role",
                    json!({ "attr": { "of": event("actor"), "facet": "role" } })
                )]),
            ),
        ],
    );
    night(&mut t, [seat(2), seat(3)]);
    assert_eq!(t.learned_fact(0, "visitor-role"), NOTHING, "nobody came");
    t.expire(Boundary::Dawn);
    night(&mut t, [seat(2), seat(2)]);
    assert_eq!(t.learned_fact(0, "visitor-role"), [name("fiend")]);
    only_seat_learned(&t, 0, "visitor-role");
}

/// `INFO-VISIT-4`
#[test]
fn a_player_learns_where_a_whole_team_went() {
    let mut t = Table::new(
        rules(game(
            &["track"],
            vec![nightly(
                "track",
                60,
                json!([react(json!([tell(
                    "team-went",
                    json!({ "set": { "project": [
                    { "log": { "event": "visit", "window": "phase", "filter": {
                        "is": { "of": it("actor"), "facet": "team", "value": { "name": "evil" } }
                    } } },
                    "target"
                ] } })
                )]))]),
            )],
        )),
        &["holder", "fiend", "fiend", "villager", "villager"],
    );
    night(&mut t, [seat(3), seat(4)]);
    t.at_step("react");
    assert_eq!(
        t.learned_fact(0, "team-went"),
        [Value::List(vec![seat(3), seat(4)])]
    );
    only_seat_learned(&t, 0, "team-went");
}

/// `INFO-STATUS-1`
#[test]
fn a_player_learns_what_was_done_to_someone() {
    let done_to = |event: &str| {
        json!({ "agg": { "agg": "count", "set": { "log": {
            "event": event, "window": "phase",
            "filter": { "cmp": [it("target"), "eq", { "get": "t" }] },
        } } } })
    };
    let mut t = table(
        &["examine"],
        vec![nightly(
            "examine",
            10,
            json!([
                pick("t"),
                react(json!([
                    tell("attacks", done_to("kill-attempt")),
                    tell("callers", done_to("visit"))
                ]))
            ]),
        )],
    );
    night(&mut t, [seat(2), seat(2)]);
    t.at_step("react");
    assert_eq!(t.learned_fact(0, "attacks"), [Value::Int(1)]);
    assert_eq!(t.learned_fact(0, "callers"), [Value::Int(1)]);
    only_seat_learned(&t, 0, "attacks");
}

/// `INFO-INPLAY-1`
#[test]
fn a_player_learns_a_role_in_play_and_not_who_holds_it() {
    let mut t = table(
        &["rumour"],
        vec![nightly(
            "rumour",
            10,
            json!([
                { "pick": { "var": "r", "by": "fac", "from": { "roles": {
                    "among": "in-play",
                    "filter": { "is": { "of": "it", "facet": "team", "value": { "name": "evil" } } }
                } } } },
                tell("in-play", json!({ "get": "r" }))
            ]),
        )],
    );
    night(&mut t, [name("fiend"), seat(2)]);
    assert_eq!(
        t.learned(0),
        [(Subject::Game, "in-play".to_owned(), name("fiend"))],
        "it's about the game, not a seat"
    );
    only_seat_learned(&t, 0, "in-play");
}

/// `INFO-GRIM-1`
#[test]
fn a_player_sees_everyones_true_role() {
    let mut t = table(
        &["read-all"],
        vec![nightly(
            "read-all",
            60,
            json!([{ "reveal": {
                "to": { "of": ["me"] }, "of": { "players": null },
                "facets": ["role"], "lens": "true",
            } }]),
        )],
    );
    night(&mut t, [seat(2)]);
    assert_eq!(t.learned_fact(0, "role"), SEATS.map(name));
    only_seat_learned(&t, 0, "role");
}

/// `INFO-OBSERVE-1`
#[test]
fn a_player_watches_the_whole_night() {
    let mut t = table(
        &["sit-up"],
        vec![nightly(
            "sit-up",
            10,
            json!([react(json!([tell(
                "night",
                json!({ "view": {
                "view": "activity", "lens": "true"
            } })
            )]))]),
        )],
    );
    night(&mut t, [seat(3)]);
    t.at_step("react");
    let seen = format!("{:?}", t.learned_fact(0, "night"));
    assert!(
        seen.contains("SeatId(1)") && seen.contains("SeatId(3)"),
        "{seen}"
    );
    only_seat_learned(&t, 0, "night");
}

/// `PROT-SELF-1`
#[test]
fn a_player_protects_themself_only_so_many_times() {
    let mut vest = nightly("vest", 10, json!([mark(json!("me"), "protect", "dawn")]));
    vest["ability"]["options"]["limit"] = json!({ "uses": 1 });
    let mut def = game(
        &["vest"],
        vec![vest, preset("protected", "protect-markers", json!({}))],
    );
    def["game-abilities"] = json!(["protected"]);
    let mut t = Table::new(rules(def), &SEATS);
    night(&mut t, [seat(0)]);
    assert!(t.alive(0));
    t.expire(Boundary::Dawn);
    night(&mut t, [seat(0)]);
    assert!(!t.alive(0), "the one use is spent");
}

/// `PROT-COND-1`
#[test]
fn protection_can_hold_only_while_a_neighbour_lives() {
    let mut t = table(
        &["leaning"],
        vec![
            json!({ "ability": { "id": "leaning", "trigger": { "static": {
            "query": "defence",
            "filter": { "and": [
                { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", "me"] },
                { "qnt": {
                    "q": "any", "var": "n",
                    "set": { "ring": { "from": "me", "k": { "int": 1 } } },
                    "test": { "and": [
                        { "is": { "of": { "get": "n" }, "facet": "alive", "value": { "lit": { "bool": true } } } },
                        { "is": { "of": { "get": "n" }, "facet": "team", "value": { "name": "good" } } }
                    ] }
                } }
            ] },
            "value": { "int": 1 },
        } } } }),
        ],
    );
    night(&mut t, [seat(0)]);
    assert!(t.alive(0), "the villager beside them lives");
    night(&mut t, [seat(3)]);
    night(&mut t, [seat(0)]);
    assert!(!t.alive(0), "and now nobody does");
}

/// An ability that turns the holder's first death away.
fn second_life(then: Json) -> Json {
    let mut body = vec![json!("cancel")];
    body.extend(then.as_array().unwrap().clone());
    let mut a = stops(
        "second-life",
        "death",
        event_is("victim", json!("me")),
        json!(body),
    );
    a["ability"]["options"] = json!({ "limit": { "uses": 1 } });
    a
}

/// `PROT-EXTRALIFE-1`
#[test]
fn a_player_survives_their_first_death_and_not_their_second() {
    let mut t = table(&["second-life"], vec![second_life(json!([]))]);
    night(&mut t, [seat(0)]);
    assert!(t.alive(0));
    assert_eq!(t.raised(&events::DEATH), [] as [&crate::event::Event; 0]);
    night(&mut t, [seat(0)]);
    assert!(!t.alive(0));
}

/// `REG-STATE-1`
#[test]
fn a_player_looks_dead_to_others_abilities_while_alive() {
    let mut def = game(
        &["second-life"],
        vec![
            second_life(json!([{ "present": {
                "of": "me", "facet": "alive", "as": { "lit": { "bool": false } }
            } }])),
            nightly(
                "count",
                60,
                json!([tell(
                    "living",
                    json!({ "agg": { "agg": "count", "set": { "players": {
                    "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": true } } }
                } } } })
                )]),
            ),
        ],
    );
    def["roles"]["counter"] = role("good", "folk", &["count"]);
    let mut t = Table::new(rules(def), &["holder", "fiend", "counter"]);
    night(&mut t, [seat(0)]);
    assert!(t.alive(0), "the truth");
    assert_eq!(t.learned_fact(2, "living"), [Value::Int(2)], "the look");
    only_seat_learned(&t, 2, "living");
}

/// `PROT-CLEANSE-1`
#[test]
fn a_healer_lifts_poison_and_a_pending_death() {
    let lift =
        |kind: &str| json!({ "mark": { "on": { "get": "t" }, "kind": kind, "op": "remove" } });
    let mut t = Table::new(
        rules(json!({
            "roles": {
                "healer": role("good", "folk", &["cleanse"]),
                "brewer": role("evil", "servant", &["poison"]),
                "hexer": role("evil", "fiend", &["curse"]),
                "counter": role("good", "folk", &["count"]),
            },
            "abilities": [
                nightly("poison", 5, json!([pick("t"), mark(json!({ "get": "t" }), "malfunction", "dusk")])),
                preset("curse", "slow-curse", json!({})),
                nightly("cleanse", 20, json!([pick("t"), lift("malfunction"), lift("doomed")])),
                nightly("count", 60, json!([tell("seats", json!({ "agg": {
                    "agg": "count", "set": { "players": null }
                } }))])),
            ],
            "decls": { "falsifiers": { "seats": { "number": { "min": 0, "max": 9 } } } },
        })),
        &["healer", "brewer", "hexer", "counter"],
    );
    t.set(
        Subject::Seat(SeatId(3)),
        "markers",
        Value::List(vec![Value::Map(
            [(Name::new("kind").unwrap(), name("doomed"))].into(),
        )]),
    );
    // The poison, the healer, then the curse, which has no place in the order and so goes last.
    night(&mut t, [seat(3), seat(3), seat(1)]);
    assert!(!t.has_marker(3, "doomed") && !t.has_marker(3, "malfunction"));
    assert_eq!(t.learned_fact(3, "seats"), [Value::Int(4)], "the truth");
}

/// `SETUP-ALIGN-1`
#[test]
fn a_role_can_start_on_the_other_side_and_only_its_player_is_told() {
    let mut t = table(
        &["turncoat"],
        vec![json!({ "ability": {
            "id": "turncoat",
            "trigger": { "phase": { "phase": "setup", "n": "first" } },
            "body": [
                { "pick": { "var": "p", "by": "fac", "from": { "players": {
                    "is": { "of": "it", "facet": "role", "value": { "name": "villager" }, "lens": "true" }
                } } } },
                { "become": { "target": { "get": "p" }, "set": { "team": { "name": "evil" } }, "inform": true } }
            ],
        } })],
    );
    t.answer([seat(3)]);
    t.enter("setup");
    let fact = |s: u16, f: &str| t.fact(Subject::Seat(SeatId(s)), f);
    assert_eq!(fact(3, "team"), name("evil"));
    assert_eq!(fact(3, "role"), name("villager"), "the same role");
    assert_eq!(fact(2, "team"), name("good"), "nobody else turned");
    only_seat_learned(&t, 3, "team");
}

/// `KILL-COND-1`
#[test]
fn a_kill_waits_for_a_day_on_which_nobody_died() {
    let mut t = table(
        &["reckon"],
        vec![json!({ "ability": {
            "id": "reckon",
            "trigger": { "phase": { "phase": "night" } },
            "guard": { "cmp": [
                { "agg": { "agg": "count", "set": { "log": { "event": "death" } } } }, "eq", { "int": 0 }
            ] },
            "body": [pick("t"), kill(1)],
            "options": { "order": { "first": 90, "other": 90 } },
        } })],
    );
    night(&mut t, [seat(2)]);
    assert!(
        t.alive(1) && t.alive(3),
        "somebody died, so it isn't offered"
    );
    let mut quiet = Table::new(t.rules.clone(), &["holder", "villager"]);
    night(&mut quiet, [seat(1)]);
    assert!(!quiet.alive(1));
}

/// `KILL-VISITOR-1`, and `PRIO-VISIT-2`: whoever acts from afar isn't there to be caught.
#[test]
fn whoever_comes_to_a_player_on_guard_dies_and_whoever_acts_from_afar_doesnt() {
    let mut def = game(
        &["on-guard", "tough"],
        vec![
            tough(),
            hears(
                "on-guard",
                "visit",
                event_is("target", json!("me")),
                json!([{ "kill": { "target": event("actor"), "cause": "guard", "tier": { "int": 2 } } }]),
            ),
            nightly(
                "curse",
                40,
                json!([pick("t"), mark(json!({ "get": "t" }), "hexed", "game")]),
            ),
        ],
    );
    def["roles"]["hexer"] = role("evil", "servant", &["curse"]);
    let mut t = Table::new(rules(def), &["holder", "fiend", "hexer", "villager"]);
    night(&mut t, [seat(0), seat(0)]);
    assert!(!t.alive(1), "it came to the door");
    assert!(t.alive(2), "it never left home");
    assert!(t.has_marker(0, "hexed"), "and its curse still landed");
    assert_eq!(t.raised(&events::VISIT).len(), 1);
}

/// `KILL-GUESS-1`
#[test]
fn a_kill_needs_the_right_role_named() {
    let mut t = table(
        &["name-them"],
        vec![nightly(
            "name-them",
            10,
            json!([
                pick("t"),
                { "pick": { "var": "r", "from": { "roles": {} } } },
                { "if": {
                    "cond": { "is": { "of": { "get": "t" }, "facet": "role", "value": { "get": "r" }, "lens": "true" } },
                    "then": [kill(1)]
                } }
            ]),
        )],
    );
    night(&mut t, [seat(1), name("villager"), seat(3)]);
    assert!(t.alive(1), "the wrong role");
    night(&mut t, [seat(1), name("fiend"), seat(2)]);
    assert!(!t.alive(1));
}

/// `MALF-BLOCK-2`: they're still asked, so nobody can tell, and nothing comes of it.
#[test]
fn an_ability_can_be_stopped_for_the_rest_of_the_game() {
    let mut strip = nightly(
        "strip",
        10,
        json!([pick("t"), mark(json!({ "get": "t" }), "stripped", "game")]),
    );
    strip["ability"]["options"]["limit"] = json!({ "uses": 1 });
    let mut def = game(
        &["strip"],
        vec![
            strip,
            stops(
                "stripped",
                "action-declared",
                json!({ "has": { "on": event("me"), "kind": "stripped" } }),
                json!(["cancel"]),
            ),
        ],
    );
    def["game-abilities"] = json!(["stripped"]);
    let mut t = Table::new(rules(def), &SEATS);
    night(&mut t, [seat(1), seat(2)]);
    for _ in 0..2 {
        t.expire(Boundary::Dawn);
        t.enter("day");
        t.expire(Boundary::Dusk);
        night(&mut t, [seat(2)]);
    }
    assert_eq!(t.raised(&events::KILL_ATTEMPT).len(), 0, "on any night");
    assert!(t.alive(2));
    assert_eq!(t.learned(1), [], "they aren't told");
}

/// `MALF-FAKEMSG-1`
#[test]
fn a_forged_message_looks_the_same_as_a_real_one() {
    let mut def = game(
        &["forge"],
        vec![
            nightly(
                "forge",
                10,
                json!([
                    pick("t"),
                    { "tell": {
                        "to": { "of": [{ "get": "t" }] }, "fact": "you-were", "value": { "name": "attacked" }
                    } }
                ]),
            ),
            hears(
                "feel",
                "kill-attempt",
                event_is("blocked", json!({ "lit": { "bool": true } })),
                json!([{ "tell": {
                    "to": { "of": [event("target")] }, "fact": "you-were", "value": { "name": "attacked" }
                } }]),
            ),
            json!({ "ability": { "id": "tough", "trigger": { "static": {
                "query": "defence", "value": { "int": 1 }
            } } } }),
        ],
    );
    def["game-abilities"] = json!(["feel", "tough"]);
    let mut t = Table::new(rules(def), &SEATS);
    night(&mut t, [seat(3), seat(2)]);
    assert_eq!(t.learned(2).len(), 1);
    assert_eq!(
        t.learned_fact(3, "you-were"),
        t.learned_fact(2, "you-were"),
        "the forged and the real"
    );
    let subjects = |s: u16| t.learned(s)[0].0;
    assert_eq!(subjects(2), subjects(3));
    assert_eq!(t.learned(0), [], "nobody else hears of it");
    assert_eq!(t.learned(1), []);
}

/// `MALF-FOG-1`
#[test]
fn a_fog_keeps_everyone_home_for_one_night() {
    let mut fog = nightly("fog", 1, json!([mark(json!("me"), "fog", "dawn")]));
    fog["ability"]["options"]["limit"] = json!({ "uses": 1 });
    let mut def = game(
        &["fog"],
        vec![
            fog,
            stops(
                "in-fog",
                "action-declared",
                json!({ "cmp": [
                    { "agg": { "agg": "count", "set": { "marks": { "kind": "fog" } } } }, "gt", { "int": 0 }
                ] }),
                json!(["cancel"]),
            ),
        ],
    );
    def["game-abilities"] = json!(["in-fog"]);
    let mut t = Table::new(rules(def), &["holder", "fiend", "fiend", "villager"]);
    night(&mut t, [seat(3), seat(3)]);
    assert!(t.alive(3));
    assert_eq!(t.raised(&events::VISIT).len(), 0);
    t.expire(Boundary::Dawn);
    night(&mut t, [seat(3), seat(0)]);
    assert!(!t.alive(3), "the fog lifted");
}

/// `DEATH-LINK-1`
#[test]
fn a_linked_player_dies_with_the_other() {
    let mut t = table(
        &["bond", "follow"],
        vec![
            json!({ "ability": {
                "id": "bond",
                "trigger": { "phase": { "phase": "setup", "n": "first" } },
                "body": [
                    { "pick": { "var": "t", "by": "fac", "from": { "players": { "cmp": ["it", "ne", "me"] } } } },
                    mark(json!({ "get": "t" }), "bound", "game")
                ],
            } }),
            hears(
                "follow",
                "death",
                json!({ "has": { "on": event("victim"), "kind": "bound", "owner": "me" } }),
                json!([{ "kill": { "target": "me", "cause": "grief", "bypass": true } }]),
            ),
        ],
    );
    t.answer([seat(2)]);
    t.enter("setup");
    night(&mut t, [seat(3)]);
    assert!(t.alive(0), "nobody they're tied to");
    night(&mut t, [seat(2)]);
    assert!(!t.alive(2) && !t.alive(0));
}

/// `DEATH-CORPSE-1`
#[test]
fn a_dead_players_ability_is_used_through_their_body() {
    let mut t = table(
        &["raise"],
        vec![nightly(
            "raise",
            60,
            json!([
                { "pick": { "var": "body", "from": { "players": { "and": [
                    { "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": false } } } },
                    { "not": { "has": { "on": "it", "kind": "used" } } }
                ] } }, "optional": true } },
                { "if": { "cond": { "is": { "of": { "get": "body" }, "facet": "role", "value": { "name": "fiend" } } },
                    "then": [
                        { "pick": { "var": "at", "from": { "players": null } } },
                        { "use": { "ability": "strike", "actor": { "get": "body" }, "targets": { "t": { "get": "at" } } } },
                        mark(json!({ "get": "body" }), "used", "game")
                    ] } }
            ]),
        )],
    );
    t.set(Subject::Seat(SeatId(1)), "alive", Value::Bool(false));
    night(&mut t, [seat(1), seat(3)]);
    assert!(!t.alive(3), "the dead fiend's strike");
    let err = {
        t.answer([seat(1)]);
        t.fire(super::super::run::Fire::Phase {
            phase: crate::id::PhaseId::new("night").unwrap(),
            edge: super::super::ast::Edge::Start,
        })
    };
    assert!(
        matches!(err, Err(LangError::BadChoice(_))),
        "once a body: {err:?}"
    );
}

/// `DEATH-GUILT-1`
#[test]
fn killing_your_own_side_costs_your_life_the_next_night() {
    let mut t = table(
        &["shoot", "guilt"],
        vec![
            call_on("shoot", 60, json!([kill(1)])),
            hears(
                "guilt",
                "death",
                json!({ "and": [
                    event_is("attacker", json!("me")),
                    { "is": { "of": event("victim"), "facet": "team",
                        "value": { "attr": { "of": "me", "facet": "team", "lens": "true" } }, "lens": "true" } }
                ] }),
                json!([{ "after": { "when": { "next": { "phase": "day" } }, "body": [
                    { "kill": { "target": "me", "cause": "guilt", "bypass": true } }
                ] } }]),
            ),
        ],
    );
    t.set(Subject::Seat(SeatId(1)), "alive", Value::Bool(false));
    let mut right = Table::new(t.rules.clone(), &["holder", "villager", "fiend"]);
    night(&mut t, [seat(2)]);
    assert!(!t.alive(2) && t.alive(0));
    t.enter("day");
    assert!(!t.alive(0), "one of their own");
    // The holder and the fiend act in order: the fiend strikes the villager, then is shot.
    night(&mut right, [seat(1), seat(2)]);
    right.enter("day");
    assert!(!right.alive(2) && right.alive(0), "an enemy costs nothing");
}

/// `XFORM-PROGRESS-1`
#[test]
fn an_attack_grows_stronger_with_each_kill() {
    let mut def = game(
        &["hunt", "blooded"],
        vec![
            call_on(
                "hunt",
                60,
                json!([{ "kill": { "target": { "get": "t" }, "cause": "hunt", "tier": { "op": { "add": [
                    { "int": 1 },
                    { "agg": { "agg": "count", "set": { "marks": { "kind": "blood", "holder": "me" } } } }
                ] } } } }]),
            ),
            hears(
                "blooded",
                "death",
                event_is("attacker", json!("me")),
                json!([mark(json!("me"), "blood", "game")]),
            ),
            tough(),
        ],
    );
    def["roles"]["oak"] = role("good", "folk", &["tough"]);
    let mut t = Table::new(rules(def), &["holder", "oak", "villager"]);
    night(&mut t, [seat(1)]);
    assert!(t.alive(1), "too tough at first");
    night(&mut t, [seat(2)]);
    night(&mut t, [seat(1)]);
    assert!(!t.alive(1), "not after a kill");
}

/// `COMM-WHISPER-1`
#[test]
fn an_eavesdropper_sits_in_on_a_teams_channel_for_one_night() {
    let mut def = game(
        &["eavesdrop"],
        vec![nightly(
            "eavesdrop",
            10,
            json!([{ "channel": { "channel": "den", "members": { "of": ["me"] },
                "anonymous": { "of": ["me"] }, "until": "dawn" } }]),
        )],
    );
    def["decls"] = json!({ "channels": { "den": {
        "members": { "players": { "is": { "of": "it", "facet": "team", "value": { "name": "evil" } } } }
    } } });
    let mut t = Table::new(rules(def), &SEATS);
    assert_eq!(t.channel("den").unwrap().members, [SeatId(1)]);
    night(&mut t, [seat(2)]);
    let den = t.channel("den").unwrap();
    assert_eq!(den.members, [SeatId(0), SeatId(1)]);
    assert_eq!(den.anonymous, [SeatId(0)], "they aren't named");
    for e in t.raised(&events::CHANNEL_CHANGED) {
        assert!(e.project(Viewer::Seat(SeatId(2))).is_none());
        assert!(e.project(Viewer::Public).is_none());
    }
    t.expire(Boundary::Dawn);
    assert!(
        !t.channel("den")
            .is_some_and(|c| c.members.contains(&SeatId(0)))
    );
}

/// `PRIO-SCHED-1`
#[test]
fn an_ability_can_keep_to_certain_nights() {
    let on = |id: &str, n: Json| {
        json!({ "ability": {
            "id": id,
            "trigger": { "phase": { "phase": "night", "n": n } },
            "body": [tell(id, json!({ "int": 1 }))],
        } })
    };
    let mut t = Table::new(
        rules(json!({
            "roles": { "holder": role("good", "folk", &["even", "third"]) },
            "abilities": [on("even", json!({ "every": 2 })), on("third", json!({ "nth": 3 }))],
        })),
        &["holder"],
    );
    let mut counts = Vec::new();
    for _ in 0..4 {
        t.enter("night");
        counts.push((
            t.learned_fact(0, "even").len(),
            t.learned_fact(0, "third").len(),
        ));
    }
    assert_eq!(counts, [(0, 0), (1, 0), (1, 1), (2, 1)]);
}
