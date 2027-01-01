//! The hard interactions (H1 to H14) that nothing else here shows.
//! `docs/design/pattern-coverage.md` lists the rest.

use serde_json::{Value as Json, json};

use crate::event::Event;
use crate::id::{Name, SeatId};
use crate::layers::Subject;
use crate::value::Value;

use super::super::events;
use super::super::store::Boundary;
use super::patterns::{
    call_on, event, event_is, hears, kill, mark, nightly, pick, stops, tell, tough,
};
use super::{Table, check_declared_visibility, name, preset, role, rules, seat};

fn data(e: &Event, field: &str) -> Value {
    let Event::Module { data, .. } = e else {
        panic!("a language event")
    };
    data.get(&Name::new(field).unwrap()).cloned().unwrap()
}

/// Who died, of what and by whom, in order.
fn deaths(t: &Table) -> Vec<(Value, Value, Value)> {
    t.raised(&events::DEATH)
        .iter()
        .map(|e| (data(e, "victim"), data(e, "cause"), data(e, "attacker")))
        .collect()
}

/// Who went to whom, in order.
fn visits(t: &Table) -> Vec<(Value, Value)> {
    t.raised(&events::VISIT)
        .iter()
        .map(|e| (data(e, "actor"), data(e, "target")))
        .collect()
}

fn marked(on: Json, kind: &str) -> Json {
    json!({ "has": { "on": on, "kind": kind } })
}

/// A check of the team one player seems to be on.
fn check() -> Json {
    call_on(
        "check",
        70,
        json!([tell(
            "side",
            json!({ "attr": { "of": { "get": "t" }, "facet": "team" } })
        )]),
    )
}

fn learned(t: &Table, s: u16, fact: &str) -> Vec<Value> {
    t.learned_fact(s, fact)
}

/// H1: a fiend made mid-game acts that same night, and what it would have done to the setup
/// changes nobody already dealt.
#[test]
fn h1_a_fiend_made_mid_game_acts_that_night_and_redeals_nobody() {
    // It strikes at a step of its own, once the night's changes are made.
    let mut strike = call_on("strike", 50, json!([kill(1)]));
    strike["ability"]["trigger"] =
        json!({ "phase": { "phase": "night", "edge": { "step": "kill" } } });
    let r = rules(json!({
        "roles": {
            "maker": role("evil", "servant", &["make"]),
            "tide": role("evil", "fiend", &["strike", "tide"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            nightly("make", 10, json!([
                pick("t"),
                { "become": { "target": { "get": "t" }, "inform": true, "set": {
                    "role": { "name": "tide" }, "team": { "name": "evil" }
                } } }
            ])),
            strike,
            preset("tide", "extra-of-kind", json!({ "kind": { "expr": { "name": "wanderer" } }, "extra": { "expr": { "int": 2 } } })),
        ],
    }));
    let mut t = Table::new(r, &["maker", "villager", "villager", "villager"]);
    let counts = |t: &Table| t.query("setup-counts", vec![name("wanderer")]);
    let before = counts(&t);
    t.answer([seat(1), seat(2)]);
    t.enter("night");
    t.at_step("kill");
    assert!(!t.alive(2), "the new fiend struck in the same night");
    assert_eq!(learned(&t, 1, "role"), [name("tide")]);
    assert_eq!(learned(&t, 3, "role"), [], "nobody else is told");
    assert_ne!(counts(&t), before, "a setup dealt now would have more");
    for (s, r) in [(0, "maker"), (2, "villager"), (3, "villager")] {
        assert_eq!(t.fact(Subject::Seat(SeatId(s)), "role"), name(r));
    }
}

/// H2: a framed player is checked by someone poisoned. The false answer is false against what the
/// check would have shown, not against the truth, and the auditor counts it once.
#[test]
fn h2_poison_makes_a_check_false_against_what_a_frame_shows() {
    let r = |poison: bool| {
        let mut abilities = vec![
            check(),
            preset("frame", "frame", json!({})),
            preset("audit", "oddity-count", json!({})),
        ];
        let mut brew = vec!["frame"];
        if poison {
            abilities.push(nightly(
                "poison",
                6,
                json!([
                    pick("t"),
                    mark(json!({ "get": "t" }), "malfunction", "dusk")
                ]),
            ));
            brew.push("poison");
        }
        rules(json!({
            "roles": {
                "checker": role("good", "folk", &["check"]),
                "brewer": role("evil", "servant", &brew),
                "auditor": role("good", "folk", &["audit"]),
                "villager": role("good", "folk", &[]),
            },
            "abilities": abilities,
            "decls": { "falsifiers": { "side": { "one-of": [{ "name": "good" }, { "name": "evil" }] } } },
        }))
    };
    let seats = ["checker", "brewer", "auditor", "villager"];
    let mut healthy = Table::new(r(false), &seats);
    healthy.answer([seat(3), seat(3)]);
    healthy.enter("night");
    assert_eq!(learned(&healthy, 0, "side"), [name("evil")], "framed");
    assert_eq!(learned(&healthy, 2, "oddities"), [Value::Int(0)]);

    let mut poisoned = Table::new(r(true), &seats);
    // The frame, the poison, the check, then the Narrator's false answer, which has one option.
    poisoned.answer([seat(3), seat(0), seat(3), name("good")]);
    poisoned.enter("night");
    assert_eq!(learned(&poisoned, 0, "side"), [name("good")]);
    assert_eq!(learned(&poisoned, 2, "oddities"), [Value::Int(1)]);
    check_declared_visibility(&poisoned);
}

/// H3: a good player holds the fiend's ability beside their own. It acts for its new holder's
/// side, and losing it leaves theirs alone.
#[test]
fn h3_a_good_player_holds_an_evil_ability_beside_their_own() {
    let r = rules(json!({
        "roles": {
            "patron": role("evil", "servant", &["lend"]),
            "checker": role("good", "folk", &["check"]),
            "fiend": role("evil", "fiend", &["friends"]),
        },
        "abilities": [
            json!({ "ability": {
                "id": "lend",
                "trigger": { "phase": { "phase": "setup", "n": "first" } },
                "body": [{ "grant": { "target": { "lit": { "seat": 1 } }, "ability": { "name": "friends" }, "until": "dusk" } }],
            } }),
            check(),
            // Says how many seats share the holder's side.
            nightly("friends", 60, json!([tell("friends", json!({ "agg": { "agg": "count", "set": { "players": {
                "is": { "of": "it", "facet": "team", "value": { "attr": { "of": "me", "facet": "team", "lens": "true" } } }
            } } } }))])),
        ],
    }));
    let mut t = Table::new(r, &["patron", "checker", "fiend"]);
    t.enter("setup");
    t.answer([seat(2)]);
    t.enter("night");
    assert_eq!(learned(&t, 1, "friends"), [Value::Int(1)], "of the good");
    assert_eq!(learned(&t, 2, "friends"), [Value::Int(2)], "of the evil");
    assert_eq!(learned(&t, 1, "side"), [name("evil")]);
    t.expire(Boundary::Dusk);
    t.answer([seat(2)]);
    t.enter("night");
    assert_eq!(learned(&t, 1, "friends").len(), 1, "the loan ran out");
    assert_eq!(learned(&t, 1, "side").len(), 2, "their own did not");
}

/// H6: who the fiend is gets asked at the moment of the question, and follows a token.
#[test]
fn h6_who_the_fiend_is_follows_the_token() {
    let r = rules(json!({
        "roles": {
            "keeper": role("evil", "servant", &["pass-on"]),
            "seeker": role("good", "folk", &["seek"]),
        },
        "abilities": [
            nightly("pass-on", 30, json!([
                pick("t"),
                { "each": { "var": "p", "set": { "players": marked(json!("it"), "light") }, "body": [
                    { "mark": { "on": { "get": "p" }, "kind": "light", "op": "remove" } }
                ] } },
                mark(json!({ "get": "t" }), "light", "game")
            ])),
            nightly("seek", 60, json!([
                pick("t"),
                tell("is-fiend", json!({ "test": marked(json!({ "get": "t" }), "light") }))
            ])),
        ],
    }));
    let mut t = Table::new(r, &["keeper", "keeper", "seeker"]);
    // Both keepers pass it on, one after the other, before the seeker asks.
    t.answer([seat(0), seat(1), seat(1)]);
    t.enter("night");
    t.answer([seat(1), seat(0), seat(1)]);
    t.enter("night");
    assert_eq!(
        learned(&t, 2, "is-fiend"),
        [Value::Bool(true), Value::Bool(false)]
    );
    assert!(
        t.has_marker(0, "light") && !t.has_marker(1, "light"),
        "only one light"
    );
}

/// H8: everyone chosen says in secret whether they'd live, and one of them is already dead.
#[test]
fn h8_secret_choices_to_live_or_die_can_raise_the_dead() {
    let r = rules(json!({
        "roles": {
            "ferryman": role("evil", "fiend", &["ask"]),
            "villager": role("good", "folk", &["mourn"]),
        },
        "abilities": [
            nightly("ask", 50, json!([
                { "pick": { "var": "who", "from": { "players": { "cmp": ["it", "ne", "me"] } }, "n": 3 } },
                { "pick": { "var": "says", "by": { "each": { "value": { "get": "who" } } },
                    "from": { "of": [{ "name": "live" }, { "name": "die" }] },
                    "default": { "value": { "name": "live" } } } },
                { "each": { "var": "a", "set": { "value": { "get": "says" } }, "body": [
                    { "if": {
                        "cond": { "cmp": [{ "field": { "of": { "get": "a" }, "field": "1" } }, "eq", { "name": "die" }] },
                        "then": [{ "kill": { "target": { "field": { "of": { "get": "a" }, "field": "0" } }, "cause": "ferry" } }],
                        "else": [{ "become": { "target": { "field": { "of": { "get": "a" }, "field": "0" } },
                            "set": { "alive": { "lit": { "bool": true } } } } }]
                    } }
                ] } }
            ])),
            hears("mourn", "death", json!("true"), json!([tell("lost", event("victim"))])),
        ],
    }));
    let mut t = Table::new(
        r,
        &["ferryman", "villager", "villager", "villager", "villager"],
    );
    t.set(Subject::Seat(SeatId(1)), "alive", Value::Bool(false));
    t.answer([
        Value::List(vec![seat(1), seat(2), seat(3)]),
        name("live"),
        name("die"),
        name("live"),
    ]);
    t.enter("night");
    assert_eq!(
        (1..5).map(|s| t.alive(s)).collect::<Vec<_>>(),
        [true, false, true, true]
    );
    assert_eq!(t.raised(&events::REVIVED).len(), 1, "only the dead return");
    assert_eq!(deaths(&t).len(), 1);
    assert_eq!(learned(&t, 4, "lost"), [seat(2)]);
}

/// A game in which some seats' strikes are sent elsewhere before anyone goes anywhere.
fn redirected(extra: Vec<Json>, roles: &[(&str, &[&str])]) -> Json {
    let mut abilities = vec![
        call_on("strike", 50, json!([kill(1)])),
        nightly(
            "wire",
            1,
            json!([
                { "pick": { "var": "pair", "from": { "players": null }, "n": 2 } },
                { "each": { "var": "x", "set": { "value": { "get": "pair" } }, "body": [
                    mark(json!({ "get": "x" }), "swap-with", "dawn")
                ] } }
            ]),
        ),
        preset("rewire", "crossed-wires", json!({})),
        // The end-of-night record of who came to a player's door.
        nightly(
            "watch",
            2,
            json!([
                pick("t"),
                { "after": { "when": { "step": "react" }, "body": [
                    tell("callers", json!({ "set": { "project": [
                        { "log": { "event": "visit", "window": "phase", "filter": {
                            "cmp": [{ "field": { "of": "it", "field": "target" } }, "eq", { "get": "t" }]
                        } } }, "actor"
                    ] } }))
                ] } }
            ]),
        ),
        tough(),
        hears(
            "on-guard",
            "visit",
            event_is("target", json!("me")),
            json!([{ "kill": { "target": event("actor"), "cause": "guard", "tier": { "int": 2 } } }]),
        ),
        hears(
            "trap",
            "visit",
            json!({ "has": { "on": event("target"), "kind": "trapped", "owner": "me" } }),
            json!([tell("caught", event("actor"))]),
        ),
        nightly(
            "lay",
            3,
            json!([pick("t"), mark(json!({ "get": "t" }), "trapped", "dawn")]),
        ),
    ];
    abilities.extend(extra);
    let mut table = json!({
        "fiend": role("evil", "fiend", &["strike"]),
        "wirer": role("evil", "servant", &["wire", "rewire"]),
        "watcher": role("good", "folk", &["watch"]),
        "trapper": role("good", "folk", &["lay", "trap"]),
        "veteran": role("good", "folk", &["tough", "on-guard"]),
        "villager": role("good", "folk", &[]),
    });
    for (id, abilities) in roles {
        table[*id] = role("evil", "servant", abilities);
    }
    json!({ "roles": table, "abilities": abilities })
}

/// H9: a target is rewritten before anyone visits, so everyone who reacts to a visit agrees on
/// where the visitor went.
#[test]
fn h9_everyone_who_reacts_to_visits_sees_where_a_redirected_player_went() {
    let mut t = Table::new(
        rules(redirected(vec![], &[])),
        &[
            "wirer", "fiend", "watcher", "watcher", "trapper", "villager", "veteran",
        ],
    );
    // The villager and the veteran change places. One watcher and the trapper wait at the
    // veteran's, the other watcher at the villager's, where the fiend means to go.
    t.answer([
        Value::List(vec![seat(5), seat(6)]),
        seat(5),
        seat(6),
        seat(6),
        seat(5),
    ]);
    t.enter("night");
    t.at_step("react");
    assert_eq!(visits(&t), [(seat(1), seat(6))]);
    assert_eq!(learned(&t, 2, "callers"), [Value::List(vec![])]);
    assert_eq!(learned(&t, 3, "callers"), [Value::List(vec![seat(1)])]);
    assert_eq!(learned(&t, 4, "caught"), [seat(1)]);
    assert_eq!(
        deaths(&t),
        [(seat(1), name("guard"), seat(6))],
        "the veteran sees them off"
    );
}

/// H9: two redirections of one action happen one after the other, each from where the last left
/// it, and always the same way.
#[test]
fn h9_two_redirections_of_one_action_follow_one_another() {
    let mut t = Table::new(
        rules(redirected(vec![], &[])),
        &[
            "wirer", "wirer", "fiend", "villager", "villager", "villager",
        ],
    );
    t.answer([
        Value::List(vec![seat(3), seat(4)]),
        Value::List(vec![seat(4), seat(5)]),
        seat(3),
    ]);
    t.enter("night");
    assert_eq!(visits(&t), [(seat(2), seat(5))]);
    assert_eq!(deaths(&t), [(seat(5), name("strike"), seat(2))]);
}

/// H10: at one house, each guard takes one attack in seat order, and each death says who dealt it.
#[test]
fn h10_each_guard_at_a_house_takes_one_attack() {
    let r = rules(json!({
        "roles": {
            "guard": role("good", "folk", &["stand", "bodyguard"]),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            nightly("stand", 10, json!([pick("t"), mark(json!({ "get": "t" }), "guarded", "dawn")])),
            preset("bodyguard", "bodyguard", json!({})),
            call_on("strike", 50, json!([kill(1)])),
        ],
    }));
    let seats = ["guard", "guard", "fiend", "fiend", "fiend", "villager"];
    let mut t = Table::new(r, &seats);
    t.answer((0..5).map(|_| seat(5)));
    t.enter("night");
    let by = |victim: u16, cause: &str, attacker: u16| (seat(victim), name(cause), seat(attacker));
    assert_eq!(
        deaths(&t),
        [
            by(2, "guard", 0),
            by(0, "strike", 2),
            by(3, "guard", 1),
            by(1, "strike", 3),
            by(5, "strike", 4),
        ],
        "with both guards gone, the third attack lands"
    );
    assert_eq!(visits(&t).len(), 3);
}

/// H11: a lock and a party both keep someone in, but a key opens only the lock.
#[test]
fn h11_being_immune_to_one_kind_of_block_isnt_being_immune_to_another() {
    let play = |block: &str| {
        let r = rules(json!({
            "roles": {
                "blocker": role("good", "folk", &["block"]),
                "boss": role("evil", "fiend", &["strike", "key"]),
                "thug": role("evil", "servant", &["strike"]),
                "villager": role("good", "folk", &[]),
            },
            "abilities": [
                nightly("block", 10, json!([
                    { "pick": { "var": "p", "from": { "players": null }, "n": 2 } },
                    { "each": { "var": "x", "set": { "value": { "get": "p" } }, "body": [
                        mark(json!({ "get": "x" }), block, "dawn")
                    ] } }
                ])),
                call_on("strike", 50, json!([kill(1)])),
                // Whoever has a key can't be locked in.
                { "ability": { "id": "key", "trigger": { "static": {
                    "query": "unlockable",
                    "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", "me"] },
                    "value": { "lit": { "bool": true } }
                } } } },
                stops("held", "action-declared", json!({ "or": [
                    marked(event("me"), "party"),
                    { "and": [
                        marked(event("me"), "locked"),
                        { "not": { "holds": { "query": { "query": "unlockable", "args": [event("me")] } } } }
                    ] }
                ] }), json!(["cancel"])),
            ],
            "game-abilities": ["held"],
            "decls": { "queries": { "unlockable": { "combine": "any", "base": { "bool": false } } } },
        }));
        let mut t = Table::new(r, &["blocker", "boss", "thug", "villager", "villager"]);
        t.answer([Value::List(vec![seat(1), seat(2)]), seat(3), seat(4)]);
        t.enter("night");
        (t.alive(3), t.alive(4))
    };
    assert_eq!(play("locked"), (false, true), "the boss has a key");
    assert_eq!(play("party"), (true, true), "a key is no use at a party");
}

/// H12: two players tamper with one body. The higher layer has the last word for the table, and
/// the examiner, who reads the truth, isn't fooled.
#[test]
fn h12_the_last_layer_decides_what_a_death_shows_and_the_truth_is_kept() {
    let reveal = |stone: i64, forge: i64| {
        let tamper = |id: &str, layer: i64, shows: &str| {
            let mut a = stops(
                id,
                "death-reveal",
                json!("true"),
                json!([
                    { "rewrite": { "field": "role", "value": { "name": shows } } }
                ]),
            );
            a["ability"]["options"] = json!({ "order": { "layer": layer } });
            a
        };
        let r = rules(json!({
            "roles": {
                "gorgon": role("evil", "servant", &["stone"]),
                "forger": role("evil", "servant", &["forge"]),
                "examiner": role("good", "folk", &["examine"]),
                "villager": role("good", "folk", &[]),
            },
            "abilities": [
                tamper("stone", stone, "hidden"),
                tamper("forge", forge, "forger"),
                hears("examine", "death", json!("true"), json!([
                    tell("was", json!({ "attr": { "of": event("victim"), "facet": "role", "lens": "true" } })),
                    tell("by", event("cause"))
                ])),
            ],
        }));
        let mut t = Table::new(r, &["gorgon", "forger", "examiner", "villager"]);
        t.happen(vec![Event::Module {
            module: events::ABILITIES,
            name: events::DEATH,
            data: Value::Map(
                [("victim", seat(3)), ("cause", name("strike"))]
                    .map(|(k, v)| (Name::new(k).unwrap(), v))
                    .into(),
            ),
            visibility: crate::visibility::Visibility::TruthOnly,
        }]);
        assert_eq!(learned(&t, 2, "was"), [name("villager")]);
        assert_eq!(learned(&t, 2, "by"), [name("strike")]);
        assert_eq!(learned(&t, 0, "was"), []);
        let shown = t
            .fire(super::super::run::Fire::Pending {
                event: Name::new("death-reveal").unwrap(),
                data: Value::Map(
                    [("victim", seat(3)), ("role", name("villager"))]
                        .map(|(k, v)| (Name::new(k).unwrap(), v))
                        .into(),
                ),
            })
            .unwrap();
        shown
            .pending
            .unwrap()
            .get(&Name::new("role").unwrap())
            .cloned()
    };
    assert_eq!(reveal(2, 1), Some(name("hidden")));
    assert_eq!(reveal(1, 2), Some(name("forger")));
}

/// H13: when a role changes hands, its own store goes with it, and what was done to a player
/// stays with the player. What a role that leaves play was holding up falls.
#[test]
fn h13_a_roles_state_moves_with_it_and_a_players_stays() {
    let r = rules(json!({
        "roles": {
            "swapper": role("good", "folk", &["swap-two"]),
            "hoarder": role("evil", "fiend", &["hoard"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            nightly("hoard", 10, json!([
                pick("t"),
                mark(json!("me"), "soul", "game"),
                { "mark": { "on": { "get": "t" }, "kind": "cursed", "until": "game" } },
                { "mark": { "on": { "get": "t" }, "kind": "sleepless", "until": "source-loses-ability" } }
            ])),
            { "ability": { "id": "swap-two", "trigger": { "act": { "window": "night" } }, "body": [
                { "pick": { "var": "p", "from": { "players": null }, "n": 2 } },
                { "swap": {
                    "a": { "field": { "of": { "get": "p" }, "field": "0" } },
                    "b": { "field": { "of": { "get": "p" }, "field": "1" } },
                    "facets": ["role", "team"]
                } }
            ] } },
        ],
        "decls": { "markers": { "soul": { "scope": "role", "stacks": true } } },
    }));
    let mut t = Table::new(r, &["swapper", "hoarder", "villager", "villager"]);
    t.answer([seat(2)]);
    t.enter("night");
    assert!(t.has_marker(2, "sleepless"));
    t.answer([Value::List(vec![seat(1), seat(2)])]);
    t.act(0, "swap-two").unwrap();
    assert!(
        t.has_marker(2, "soul") && !t.has_marker(1, "soul"),
        "the role's"
    );
    assert!(
        t.has_marker(2, "cursed") && !t.has_marker(1, "cursed"),
        "the player's"
    );
    assert!(!t.has_marker(2, "sleepless"), "nobody holds it up now");
}

/// H14: a player wins if their target is put to death by the vote, and becomes something else if
/// the target dies any other way.
#[test]
fn h14_a_linked_goal_tells_an_execution_from_any_other_death() {
    let r = rules(json!({
        "roles": {
            "accuser": role("alone", "loner", &["grudge", "vindicated", "adrift"]),
            "jester": role("alone", "loner", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            { "ability": {
                "id": "grudge",
                "trigger": { "phase": { "phase": "setup", "n": "first" } },
                "body": [
                    { "pick": { "var": "t", "by": "fac", "from": { "players": { "cmp": ["it", "ne", "me"] } } } },
                    mark(json!({ "get": "t" }), "target", "game")
                ],
            } },
            hears("vindicated", "death", json!({ "and": [
                { "has": { "on": event("victim"), "kind": "target", "owner": "me" } },
                event_is("cause", json!({ "name": "execution" }))
            ] }), json!([{ "win": { "who": { "of": ["me"] }, "result": "co-win" } }])),
            hears("adrift", "death", json!({ "and": [
                { "has": { "on": event("victim"), "kind": "target", "owner": "me" } },
                { "not": event_is("cause", json!({ "name": "execution" })) }
            ] }), json!([{ "become": { "target": "me", "set": { "role": { "name": "jester" } }, "inform": true } }])),
        ],
    }));
    let play = |victim: u16, cause: &str| {
        let mut t = Table::new(r.clone(), &["accuser", "villager", "villager"]);
        t.answer([seat(1)]);
        t.enter("setup");
        t.happen(vec![Event::Module {
            module: events::ABILITIES,
            name: events::DEATH,
            data: Value::Map(
                [("victim", seat(victim)), ("cause", name(cause))]
                    .map(|(k, v)| (Name::new(k).unwrap(), v))
                    .into(),
            ),
            visibility: crate::visibility::Visibility::TruthOnly,
        }]);
        (
            t.raised(&events::RESULT).len(),
            t.fact(Subject::Seat(SeatId(0)), "role"),
        )
    };
    assert_eq!(play(1, "execution"), (1, name("accuser")));
    assert_eq!(play(1, "strike"), (0, name("jester")));
    assert_eq!(play(2, "execution"), (0, name("accuser")), "somebody else");
}
