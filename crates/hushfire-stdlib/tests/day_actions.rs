//! Day actions: abilities used by day, publicly or privately, with the same prompts as at night.
//! Shots, public guesses, claims, consent, the Narrator's choices and a day choice read at night,
//! and a neighbour killed with the other neighbour's consent.
//! Role names here are placeholders, not content.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, Fact, FreeTextRef, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::events::DEATH_TOLD;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::prompt::PromptKind;
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::written;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility, VisibilityClass};
use hushfire_stdlib::abilities::JUDGE_NOTED;
use hushfire_stdlib::day::actions::{
    ANSWER, DAY_ACTION, DAY_ACTION_SECRET, DAY_ACTIONS, DAY_ANSWERED, DAY_ANSWERED_SECRET,
    DAY_ASKED, DAY_DEATH, DAY_OFFERS, DAY_RESULT, DECIDE, DayActions, USE,
};
use hushfire_stdlib::day::end_check::{END_CHECK, EndCheck, GAME_CONTINUES, TEAM_WON};
use hushfire_stdlib::day::{ALIVE, TEAM};
use hushfire_stdlib::night::{CLOSE_SLOT, DAWN, MODULE as NIGHT_ORDER, NightOrder};
use hushfire_stdlib::setup::{ROLE, ROLE_LIST};
use serde_json::{Value as Json, json};

const HARPOONER: u16 = 0;
const WOLF: u16 = 1;
const VILLAGER: u16 = 2;
const ORACLE: u16 = 3;
const MATCHMAKER: u16 = 4;
const GAMBLER: u16 = 5;

const ROLES: [&str; 6] = [
    "harpooner",
    "wolf",
    "villager",
    "oracle",
    "matchmaker",
    "gambler",
];

const DEAL: ModuleId = ModuleId(name!("test-deal"));

fn n(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

fn s(seat: u16) -> Value {
    Value::Seat(SeatId(seat))
}

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(k, v)| (Name::new(k).unwrap(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Deals the roles in its settings, one per seat, with teams, and publishes the role list.
#[derive(Debug)]
struct Deal;

impl Module for Deal {
    fn id(&self) -> ModuleId {
        DEAL
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("dealt"), VisibilityClass::Public)]
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        let mut events = Vec::new();
        for (seat, role) in ctx.state.seats.iter().zip(ROLES) {
            let team = if role == "wolf" { "pack" } else { "village" };
            for (fact, value) in [(ROLE, n(role)), (TEAM, n(team))] {
                events.push(Event::TruthSet {
                    subject: Subject::Seat(*seat),
                    fact,
                    value,
                });
            }
            events.push(Event::Told {
                seat: *seat,
                about: Subject::Seat(*seat),
                fact: ROLE,
                look: hushfire_engine::layers::Look {
                    truth: n(role),
                    shown: n(role),
                    chosen_by: hushfire_engine::layers::Chooser::Truth,
                },
            });
        }
        events.push(Event::Announced {
            about: Subject::Game,
            fact: ROLE_LIST,
            value: Value::List(ROLES.iter().map(|r| n(r)).collect()),
        });
        events.push(Event::Module {
            module: DEAL,
            name: name!("dealt"),
            data: Value::Unit,
            visibility: Visibility::Public,
        });
        events
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }
}

fn team_is(seat: &Json, team: &str) -> Json {
    json!({ "cmp": [{ "attr": { "of": seat, "facet": "team" } }, "eq", { "name": team }] })
}

fn other_player(var: &str) -> Json {
    json!({ "pick": { "var": var, "from": { "players": { "cmp": ["it", "ne", "me"] } } } })
}

/// The nearest living seat each way around the table from the one using the ability.
fn living_neighbours() -> Json {
    json!({ "ring": {
        "from": "me",
        "k": { "int": 1 },
        "skip": { "not": { "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": true } } } } },
    } })
}

fn ability(id: &str, window: &str, body: &Json) -> Json {
    json!({ "ability": { "id": id, "trigger": { "act": { "window": window } }, "body": body } })
}

/// The test roles and their abilities.
fn rules() -> Rules {
    let t = json!({ "get": "t" });
    let kill = |target: &Json| json!({ "kill": { "target": target, "cause": "day" } });
    let def = json!({
        "roles": {
            "harpooner": { "facets": { "team": { "name": "village" } }, "abilities": ["harpoon"] },
            "wolf": { "facets": { "team": { "name": "pack" } }, "abilities": ["brawl", "stalk", "stalk-told"] },
            "villager": { "facets": { "team": { "name": "village" } }, "abilities": ["yield", "cry"] },
            "oracle": { "facets": { "team": { "name": "village" } },
                        "abilities": ["consult", "visit", "dream", "portent"] },
            "matchmaker": { "facets": { "team": { "name": "village" } }, "abilities": ["propose"] },
            "gambler": { "facets": { "team": { "name": "village" } },
                         "abilities": ["wager", "omen", "dare", "augury", "vision", "curse",
                                       "haunt"] },
        },
        "abilities": [
            // Once, by day, names a player, who dies if a wolf. Anyone may claim to.
            { "ability": {
                "id": "harpoon",
                "trigger": { "act": { "window": "day", "claim": "harpooner" } },
                "options": { "limit": { "uses": 1 } },
                "body": [other_player("t"), { "if": { "cond": team_is(&t, "pack"), "then": [kill(&t)] } }],
            } },
            // Privately, gives the game to the pack.
            ability("yield", "day", &json!([{ "win": { "who": { "of": [{ "name": "pack" }] } } }])),
            // Privately, learns a player's team.
            ability("consult", "day", &json!([other_player("t"), { "tell": {
                "to": { "of": ["me"] }, "about": t, "fact": "team",
                "value": { "attr": { "of": t, "facet": "team" } },
            } }])),
            // Privately, visits the Narrator; tonight it dreams.
            ability("visit", "day", &json!([{ "mark": { "on": "me", "kind": "visited", "until": "dawn" } }])),
            { "ability": {
                "id": "dream",
                "trigger": { "act": { "window": "night" } },
                "guard": { "has": { "on": "me", "kind": "visited" } },
                "body": [{ "tell": { "to": { "of": ["me"] }, "fact": "dreamt", "value": { "lit": { "bool": true } } } }],
            } },
            // Once a day, picks a living neighbour, who dies if the other living neighbour agrees.
            { "ability": {
                "id": "brawl",
                "trigger": { "act": { "window": "day" } },
                "options": { "limit": { "uses": 1, "per": "day" } },
                "body": [
                    { "let": { "var": "near", "value": { "set": living_neighbours() } } },
                    { "pick": { "var": "t", "from": { "value": { "get": "near" } } } },
                    { "each": {
                        "var": "other",
                        "set": { "minus": [{ "value": { "get": "near" } }, { "of": [t] }] },
                        "body": [
                            { "pick": { "var": "yes",
                                        "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                                        "by": { "seat": { "get": "other" } } } },
                            { "if": { "cond": { "cmp": [{ "get": "yes" }, "eq", { "name": "yes" }] },
                                      "then": [kill(&t)] } },
                        ],
                    } },
                ],
            } },
            // Proposes to a player, who may accept; both are then paired.
            ability("propose", "day", &json!([
                other_player("t"),
                { "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                            "by": { "seat": t } } },
                { "if": { "cond": { "cmp": [{ "get": "yes" }, "eq", { "name": "yes" }] }, "then": [
                    { "mark": { "on": t, "kind": "paired" } },
                    { "mark": { "on": "me", "kind": "paired" } },
                ] } },
            ])),
            // Publicly guesses the wolf: right, the wolf dies; wrong, the gambler does.
            ability("wager", "day", &json!([other_player("t"), { "if": {
                "cond": team_is(&t, "pack"), "then": [kill(&t)], "else": [kill(&json!("me"))],
            } }])),
            // The Narrator picks the omen the gambler is told.
            ability("omen", "day", &json!([
                { "pick": { "var": "o", "from": { "of": [{ "name": "storm" }, { "name": "calm" }] },
                            "by": "fac", "default": "first" } },
                { "tell": { "to": { "of": ["me"] }, "fact": "omen", "value": { "get": "o" } } },
            ])),
            // The Narrator picks the portent the oracle is told.
            ability("portent", "day", &json!([
                { "pick": { "var": "p", "from": { "of": [{ "name": "dawn" }, { "name": "dusk" }] },
                            "by": "fac", "default": "first" } },
                { "tell": { "to": { "of": ["me"] }, "fact": "portent", "value": { "get": "p" } } },
            ])),
            // Reads the signs: the Narrator does what its words say, then the gambler is marked.
            ability("augury", "day", &json!(["judge", { "mark": { "on": "me", "kind": "augured" } }])),
            // Sees a vision: the Narrator does what its words say and writes down what they did.
            ability("vision", "day", &json!([
                { "judge": { "note": "required" } },
                { "mark": { "on": "me", "kind": "visioned" } },
            ])),
            // Dares a player, who may take the dare and is then marked.
            ability("dare", "day", &json!([
                other_player("t"),
                { "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                            "by": { "seat": t } } },
                { "if": { "cond": { "cmp": [{ "get": "yes" }, "eq", { "name": "yes" }] }, "then": [
                    { "mark": { "on": t, "kind": "dared" } },
                ] } },
            ])),
        ],
    });
    let mut def = def;
    def["abilities"]
        .as_array_mut()
        .unwrap()
        .extend(dead_abilities());
    def["abilities"]
        .as_array_mut()
        .unwrap()
        .extend(hidden_abilities());
    Rules::compile(serde_json::from_value(def).unwrap()).unwrap()
}

/// The gambler's abilities for when it's dead: a curse by day, and being marked as haunting when
/// it learns it died.
fn dead_abilities() -> [Json; 2] {
    let t = json!({ "get": "t" });
    [
        // Once, by day, while dead, curses a player.
        json!({ "ability": {
                "id": "curse",
                "trigger": { "act": { "window": "day" } },
                "guard": { "is": { "of": "me", "facet": "alive", "value": { "lit": { "bool": false } } } },
                "options": { "limit": { "uses": 1 }, "flags": { "dead-ok": true } },
                "body": [other_player("t"), { "mark": { "on": t, "kind": "cursed" } }],
            } }),
        // On learning it died, the gambler is marked as haunting.
        json!({ "ability": {
                "id": "haunt",
                "trigger": { "event": { "event": "death-told", "filter": {
                    "cmp": [{ "field": { "of": "event", "field": "victim" } }, "eq", "me"],
                } } },
                "options": { "flags": { "dead-ok": true } },
                "body": [{ "mark": { "on": "me", "kind": "haunting" } }],
            } }),
    ]
}

/// Killing without the table being told, and telling it (ADR 0040).
fn hidden_abilities() -> [Json; 3] {
    let t = json!({ "get": "t" });
    let stalk = |id: &str, victim: &str| {
        ability(
            id,
            "day",
            &json!([other_player("t"), { "kill": {
            "target": t, "cause": "stalked", "hidden": true, "victim": victim,
        } }]),
        )
    };
    [
        // In secret, kills a player, who isn't told.
        stalk("stalk", "not-told"),
        // In secret, kills a player, who is told.
        stalk("stalk-told", "told"),
        // Tells the table of every hidden death.
        ability("cry", "day", &json!([{ "reveal-deaths": {} }])),
    ]
}

/// The usual actions: the harpoon, the wager and the proposal in public, the rest in private.
fn usual_actions() -> Vec<Value> {
    let action = |ability: &str, public: bool| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(public)),
        ])
    };
    vec![
        action("harpoon", true),
        action("consult", false),
        action("visit", false),
        action("propose", true),
        action("wager", true),
        action("omen", false),
    ]
}

fn exit(when: Trigger, to: Transition) -> Exit {
    Exit { when, to }
}

fn on(module: ModuleId, name: Name) -> Trigger {
    Trigger::Event { module, name }
}

/// deal → day ⇄ check (after a day death or result) → night (the oracle dreams) → day …
fn game(settings: Value) -> Game {
    let day = PhaseId(name!("day"));
    let check = PhaseId(name!("check"));
    let night = PhaseId(name!("night"));
    let rules_check = map(vec![(
        "rules",
        Value::List(vec![
            map(vec![
                ("wins", n("village")),
                ("when", n("none-left")),
                ("of", n("pack")),
            ]),
            map(vec![("wins", n("pack")), ("when", n("at-least-half"))]),
        ]),
    )]);
    let night_settings = map(vec![
        ("style", n("ordered")),
        ("steps", Value::List(vec![map(vec![("role", n("oracle"))])])),
    ]);
    let plan = PhasePlan {
        start: PhaseId(name!("deal")),
        phases: vec![
            Phase {
                id: PhaseId(name!("deal")),
                modules: vec![ModuleUse {
                    module: DEAL,
                    settings: Value::Unit,
                }],
                exits: vec![exit(on(DEAL, name!("dealt")), Transition::To(day.clone()))],
            },
            Phase {
                id: day.clone(),
                modules: vec![ModuleUse {
                    module: DAY_ACTIONS,
                    settings,
                }],
                exits: vec![
                    exit(
                        on(DAY_ACTIONS, DAY_DEATH),
                        Transition::Interrupt(check.clone()),
                    ),
                    exit(
                        on(DAY_ACTIONS, DAY_RESULT),
                        Transition::Interrupt(check.clone()),
                    ),
                    exit(Trigger::Advance, Transition::To(night.clone())),
                ],
            },
            Phase {
                id: check,
                modules: vec![ModuleUse {
                    module: END_CHECK,
                    settings: rules_check,
                }],
                exits: vec![
                    exit(on(END_CHECK, TEAM_WON), Transition::End),
                    exit(on(END_CHECK, GAME_CONTINUES), Transition::Resume),
                ],
            },
            Phase {
                id: night,
                modules: vec![ModuleUse {
                    module: NIGHT_ORDER,
                    settings: night_settings,
                }],
                exits: vec![exit(on(NIGHT_ORDER, DAWN), Transition::To(day))],
            },
        ],
    };
    let rules = Arc::new(rules());
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Deal),
        Box::new(DayActions::with_rules(Arc::clone(&rules))),
        Box::new(EndCheck::with_rules(Arc::clone(&rules))),
        Box::new(NightOrder::with_rules(rules)),
    ];
    Game::new(plan, modules, 6).unwrap()
}

fn settings_with(actions: Vec<Value>, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![("actions", Value::List(actions))];
    entries.extend(extra);
    map(entries)
}

fn usual() -> Game {
    game(settings_with(usual_actions(), vec![("reveal", n("role"))]))
}

fn start(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn command(actor: Actor, module: ModuleId, action: Name, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module,
        action,
        args,
    })
}

/// Seat `by` uses `ability` with `choice`.
fn use_(by: u16, ability: &str, choice: Value) -> Input {
    command(
        Actor::Seat(SeatId(by)),
        DAY_ACTIONS,
        USE,
        map(vec![("ability", n(ability)), ("choice", choice)]),
    )
}

fn answer(by: u16, answer: Value) -> Input {
    command(Actor::Seat(SeatId(by)), DAY_ACTIONS, ANSWER, answer)
}

fn viewer(seat: u16) -> Viewer {
    Viewer::Seat(SeatId(seat))
}

fn seen(a: &Authority<'_>, viewer: Viewer) -> Vec<PlayerEvent> {
    match a.project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => panic!("use the state for truth"),
    }
}

/// The data of each module event of this name `viewer` has seen.
fn named(a: &Authority<'_>, viewer: Viewer, event: &Name) -> Vec<Value> {
    seen(a, viewer)
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { name, data, .. } if name == *event => Some(data),
            _ => None,
        })
        .collect()
}

fn learned(a: &Authority<'_>, seat: u16, fact: &str) -> Vec<Value> {
    seen(a, viewer(seat))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { fact: f, value, .. } if f.0.as_str() == fact => Some(value),
            _ => None,
        })
        .collect()
}

fn alive(a: &Authority<'_>, seat: u16) -> bool {
    a.state().truth.get(Subject::Seat(SeatId(seat)), &ALIVE) != Some(&Value::Bool(false))
}

fn marked(a: &Authority<'_>, seat: u16, kind: &str) -> bool {
    let markers = a
        .state()
        .truth
        .get(Subject::Seat(SeatId(seat)), &Fact(name!("markers")))
        .and_then(Value::as_list)
        .unwrap_or_default();
    markers.iter().any(|m| {
        m.get(&name!("kind"))
            .and_then(Value::as_name)
            .map(Name::as_str)
            == Some(kind)
    })
}

fn refused(a: &mut Authority<'_>, input: Input) -> String {
    match a.submit(input) {
        Err(Rejection::Refused(Refusal(reason))) => reason.to_string(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn offered(a: &Authority<'_>, seat: u16) -> Vec<String> {
    let offers = named(a, viewer(seat), &DAY_OFFERS);
    let Some(last) = offers.last() else {
        return Vec::new();
    };
    last.get(&name!("actions"))
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .map(|o| {
            o.get(&name!("ability"))
                .unwrap()
                .as_name()
                .unwrap()
                .to_string()
        })
        .collect()
}

fn phase(a: &Authority<'_>) -> String {
    a.state()
        .phase
        .current()
        .map_or_else(String::new, ToString::to_string)
}

// Offers -----------------------------------------------------------------------------------------

#[test]
fn each_player_is_told_privately_what_they_may_use_and_everyone_may_claim_the_harpoon() {
    let game = usual();
    let a = start(&game);
    assert_eq!(offered(&a, HARPOONER), ["harpoon"]);
    assert_eq!(offered(&a, WOLF), ["harpoon"]);
    assert_eq!(offered(&a, ORACLE), ["harpoon", "consult", "visit"]);
    assert_eq!(offered(&a, GAMBLER), ["harpoon", "wager", "omen"]);
    // Only the seat itself sees its offers.
    assert_eq!(named(&a, Viewer::Public, &DAY_OFFERS).len(), 0);
    assert_eq!(named(&a, viewer(WOLF), &DAY_OFFERS).len(), 1);
}

#[test]
fn the_harpoon_is_offered_to_its_holder_and_a_claimant_alike() {
    let game = usual();
    let a = start(&game);
    let offer = |seat| {
        named(&a, viewer(seat), &DAY_OFFERS)[0]
            .get(&name!("actions"))
            .unwrap()
            .as_list()
            .unwrap()[0]
            .clone()
    };
    assert_eq!(offer(HARPOONER), offer(VILLAGER));
    assert_eq!(offer(HARPOONER).get(&name!("claim")), Some(&n("harpooner")));
}

#[test]
fn offers_become_prompts() {
    let game = usual();
    let a = start(&game);
    let you = a.view(viewer(GAMBLER)).you.unwrap();
    let labels: Vec<&str> = you.prompts.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["use", "use", "use"]);
    assert!(matches!(
        you.prompts[0].kind,
        PromptKind::ChooseSeats { .. }
    ));
    assert!(
        matches!(you.prompts[2].kind, PromptKind::Acknowledge),
        "the omen asks nothing"
    );
}

// Shots and claims -------------------------------------------------------------------------------

#[test]
fn a_shot_at_the_wolf_kills_it_in_front_of_everyone_and_the_game_is_checked() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(HARPOONER, "harpoon", s(WOLF))).unwrap();
    let action = named(&a, Viewer::Public, &DAY_ACTION);
    assert_eq!(
        action,
        [map(vec![
            ("by", s(HARPOONER)),
            ("ability", n("harpoon")),
            ("choice", s(WOLF)),
            ("claim", n("harpooner")),
        ])]
    );
    assert!(!alive(&a, WOLF));
    assert_eq!(
        named(&a, Viewer::Public, &DAY_DEATH),
        [map(vec![("seats", Value::List(vec![s(WOLF)]))])]
    );
    assert!(
        matches!(a.state().phase, PhaseStatus::Ended),
        "no wolves left: the village won"
    );
}

#[test]
fn a_shot_that_misses_spends_it_and_the_day_goes_on() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(HARPOONER, "harpoon", s(VILLAGER))).unwrap();
    assert!(alive(&a, VILLAGER));
    assert_eq!(named(&a, Viewer::Public, &DAY_DEATH).len(), 0);
    assert_eq!(phase(&a), "day");
    // It's still offered, as a claim; using it again does nothing.
    assert_eq!(offered(&a, HARPOONER), ["harpoon"]);
    a.submit(use_(HARPOONER, "harpoon", s(WOLF))).unwrap();
    assert!(alive(&a, WOLF));
    assert_eq!(named(&a, Viewer::Public, &DAY_ACTION).len(), 2);
}

// Results ----------------------------------------------------------------------------------------

/// The usual actions, and the villager's private yield.
fn with_yield() -> Game {
    let mut actions = usual_actions();
    actions.push(map(vec![
        ("ability", n("yield")),
        ("public", Value::Bool(false)),
    ]));
    game(settings_with(actions, vec![]))
}

#[test]
fn an_action_that_decides_the_game_tells_everyone_only_that() {
    let game = with_yield();
    let mut a = start(&game);
    a.submit(use_(VILLAGER, "yield", Value::Unit)).unwrap();
    // Everyone sees that the game is decided, and nothing about who decided it or how.
    assert_eq!(named(&a, Viewer::Public, &DAY_RESULT), [Value::Unit]);
    for seat in 0..6 {
        assert_eq!(
            named(&a, viewer(seat), &DAY_RESULT),
            [Value::Unit],
            "seat {seat}"
        );
    }
    // The action itself stays private to its user.
    assert_eq!(named(&a, viewer(VILLAGER), &DAY_ACTION_SECRET).len(), 1);
    for seat in [HARPOONER, WOLF, ORACLE, MATCHMAKER, GAMBLER] {
        assert!(
            named(&a, viewer(seat), &DAY_ACTION_SECRET).is_empty(),
            "seat {seat}"
        );
    }
    assert_eq!(named(&a, Viewer::Public, &DAY_ACTION_SECRET).len(), 0);
    // The plan's end check honours the result at once.
    assert!(matches!(a.state().phase, PhaseStatus::Ended));
    assert_eq!(
        named(&a, Viewer::Public, &TEAM_WON),
        [map(vec![("team", n("pack"))])]
    );
}

#[test]
fn an_action_that_decides_nothing_publishes_no_result() {
    let game = with_yield();
    let mut a = start(&game);
    a.submit(use_(HARPOONER, "harpoon", s(VILLAGER))).unwrap();
    a.submit(use_(ORACLE, "consult", s(WOLF))).unwrap();
    // A death that ends the game is the end check's to find, not a result.
    a.submit(use_(GAMBLER, "wager", s(WOLF))).unwrap();
    assert!(matches!(a.state().phase, PhaseStatus::Ended));
    assert_eq!(named(&a, Viewer::Public, &DAY_RESULT).len(), 0);
}

#[test]
fn a_claimed_shot_looks_the_same_and_does_nothing() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(VILLAGER, "harpoon", s(WOLF))).unwrap();
    assert!(alive(&a, WOLF));
    assert_eq!(
        named(&a, Viewer::Public, &DAY_ACTION),
        [map(vec![
            ("by", s(VILLAGER)),
            ("ability", n("harpoon")),
            ("choice", s(WOLF)),
            ("claim", n("harpooner")),
        ])]
    );
    assert_eq!(phase(&a), "day");
}

#[test]
fn an_action_that_isnt_yours_or_isnt_offered_is_refused() {
    let game = usual();
    let mut a = start(&game);
    assert_eq!(
        refused(&mut a, use_(VILLAGER, "consult", s(WOLF))),
        "not-yours"
    );
    assert_eq!(
        refused(&mut a, use_(ORACLE, "dream", Value::Unit)),
        "not-a-day-action"
    );
    assert_eq!(
        refused(&mut a, use_(HARPOONER, "harpoon", n("wolf"))),
        "bad-target"
    );
}

#[test]
fn the_dead_cant_act() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "wager", s(VILLAGER))).unwrap();
    assert!(!alive(&a, GAMBLER), "a wrong guess costs the gambler");
    assert_eq!(refused(&mut a, use_(GAMBLER, "omen", Value::Unit)), "dead");
    assert_eq!(offered(&a, GAMBLER).len(), 0);
}

/// The wager and the curse in public, and the omen in private.
fn cursing() -> Game {
    let action = |ability: &str, public: bool| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(public)),
        ])
    };
    let actions = vec![
        action("wager", true),
        action("curse", true),
        action("omen", false),
    ];
    game(settings_with(actions, vec![]))
}

#[test]
fn the_dead_use_actions_that_work_while_dead() {
    let game = cursing();
    let mut a = start(&game);
    assert!(
        !offered(&a, GAMBLER).contains(&"curse".to_owned()),
        "its guard wants a dead gambler"
    );
    a.submit(use_(GAMBLER, "wager", s(VILLAGER))).unwrap();
    assert!(!alive(&a, GAMBLER));
    assert_eq!(offered(&a, GAMBLER), ["curse"]);
    assert_eq!(refused(&mut a, use_(GAMBLER, "omen", Value::Unit)), "dead");
    a.submit(use_(GAMBLER, "curse", s(ORACLE))).unwrap();
    assert!(marked(&a, ORACLE, "cursed"));
    assert_eq!(offered(&a, GAMBLER), [""; 0], "once only");
}

#[test]
fn a_seat_dead_only_in_the_truth_is_offered_and_refused_what_a_living_seat_is() {
    let game = usual();
    let mut living = start(&game);
    let mut dead = start(&game);
    // Nobody is told of this death, so the table still shows the gambler alive.
    dead.submit(killed(GAMBLER)).unwrap();
    for a in [&mut living, &mut dead] {
        // Offers are told again after any action, here a claimed harpoon that does nothing.
        a.submit(use_(VILLAGER, "harpoon", s(ORACLE))).unwrap();
    }
    for seat in [GAMBLER, WOLF, VILLAGER] {
        assert_eq!(offered(&dead, seat), offered(&living, seat), "seat {seat}");
    }
    assert!(offered(&dead, GAMBLER).contains(&"omen".to_owned()));
    // Accepted, as from the living. Nothing comes of it, since the dead can't use it.
    dead.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
    assert_eq!(learned(&dead, GAMBLER, "omen"), [Value::Unit; 0]);
}

/// The wolf's stalking in private, the villager's cry in public, the gambler's omen in private.
fn stalking() -> Game {
    let action = |ability: &str, public: bool| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(public)),
        ])
    };
    let actions = vec![
        action("stalk", false),
        action("stalk-told", false),
        action("cry", true),
        action("omen", false),
    ];
    game(settings_with(actions, vec![("reveal", n("role"))]))
}

/// Whether `viewer` was told that `seat` is dead.
fn told_dead(a: &Authority<'_>, viewer: Viewer, seat: u16) -> bool {
    let known = match a.project(viewer) {
        Projection::Seat(view) => view.known,
        Projection::Public(view) => view.known,
        Projection::Truth(_) => panic!("not a player's view"),
    };
    known.iter().any(|k| {
        k.about == Subject::Seat(SeatId(seat)) && k.fact == ALIVE && k.value == Value::Bool(false)
    })
}

const EVERYONE: [u16; 6] = [HARPOONER, WOLF, VILLAGER, ORACLE, MATCHMAKER, GAMBLER];

#[test]
fn a_hidden_kill_tells_nobody_and_the_victim_plays_on() {
    let game = stalking();
    let mut a = start(&game);
    let offers = offered(&a, GAMBLER);
    a.submit(use_(WOLF, "stalk", s(GAMBLER))).unwrap();
    assert!(!alive(&a, GAMBLER));
    assert_eq!(phase(&a), "day", "no death for the end check");
    for v in EVERYONE.map(viewer).into_iter().chain([Viewer::Public]) {
        assert!(!told_dead(&a, v, GAMBLER), "{v:?} was told");
        assert_eq!(
            named(&a, v, &DAY_DEATH),
            [Value::Unit; 0],
            "{v:?} saw a death"
        );
        assert_eq!(named(&a, v, &DEATH_TOLD), [Value::Unit; 0]);
    }
    assert!(!marked(&a, GAMBLER, "haunting"), "it never learned it died");
    // Not told, it plays on: offered what it was, and its omen still comes, maybe false.
    assert_eq!(offered(&a, GAMBLER), offers);
    a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
}

#[test]
fn a_victim_told_learns_it_alone_and_is_offered_only_what_works_while_dead() {
    let game = stalking();
    let mut a = start(&game);
    a.submit(use_(WOLF, "stalk-told", s(GAMBLER))).unwrap();
    assert!(told_dead(&a, viewer(GAMBLER), GAMBLER));
    for v in [HARPOONER, WOLF, VILLAGER]
        .map(viewer)
        .into_iter()
        .chain([Viewer::Public])
    {
        assert!(!told_dead(&a, v, GAMBLER), "{v:?} was told");
    }
    // It knows, so its own offers can say so. Nobody else sees them.
    assert_eq!(offered(&a, GAMBLER), [""; 0]);
    assert_eq!(
        refused(&mut a, use_(GAMBLER, "omen", Value::Unit)),
        "not-yours"
    );
}

#[test]
fn revealing_hidden_deaths_tells_the_table_and_the_victim_hears_it() {
    let game = stalking();
    let mut a = start(&game);
    a.submit(use_(WOLF, "stalk", s(GAMBLER))).unwrap();
    a.submit(use_(VILLAGER, "cry", Value::Unit)).unwrap();
    for v in EVERYONE.map(viewer).into_iter().chain([Viewer::Public]) {
        assert!(told_dead(&a, v, GAMBLER), "{v:?} wasn't told");
    }
    assert!(
        marked(&a, GAMBLER, "haunting"),
        "death-told comes with the reveal"
    );
    assert_eq!(
        named(&a, Viewer::Public, &DAY_DEATH).len(),
        1,
        "the end check is asked"
    );
}

/// The Narrator tells everyone, by a correction, that `seat` is dead.
fn announced_dead(seat: u16) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit: hushfire_engine::input::Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: ALIVE,
            value: Value::Bool(false),
        },
        reason: None,
    }
}

/// The Narrator reveals `seat`'s hidden death, by a correction.
fn revealed(seat: u16) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit: hushfire_engine::input::Edit::Truth {
            subject: Subject::Seat(SeatId(seat)),
            fact: Fact(name!("hidden-death")),
            value: Value::Unit,
        },
        reason: None,
    }
}

#[test]
fn a_death_the_narrator_corrects_is_told_offers_follow_at_once_and_the_game_is_checked() {
    let game = cursing();
    let mut a = start(&game);
    a.submit(killed(GAMBLER)).unwrap();
    let outcomes = a.submit(announced_dead(GAMBLER)).unwrap().outcomes.clone();
    assert_eq!(
        offered(&a, GAMBLER),
        ["curse"],
        "without waiting for another action"
    );
    assert!(
        marked(&a, GAMBLER, "haunting"),
        "death-told comes with the correction"
    );
    assert_eq!(named(&a, Viewer::Public, &DAY_DEATH).len(), 1);
    let told = outcomes
        .iter()
        .filter(|e| matches!(e, Event::Module { name, .. } if *name == DEATH_TOLD))
        .count();
    assert_eq!(
        told, 1,
        "told once, though more than one module could tell it"
    );
    for v in [Viewer::Public, viewer(GAMBLER), viewer(WOLF)] {
        assert_eq!(named(&a, v, &DEATH_TOLD), [Value::Unit; 0], "{v:?} saw it");
    }
}

#[test]
fn the_narrator_reveals_a_hidden_death_from_the_corrections() {
    let game = stalking();
    let mut a = start(&game);
    a.submit(use_(WOLF, "stalk", s(GAMBLER))).unwrap();
    a.submit(revealed(GAMBLER)).unwrap();
    for v in EVERYONE.map(viewer).into_iter().chain([Viewer::Public]) {
        assert!(told_dead(&a, v, GAMBLER), "{v:?} wasn't told");
    }
    assert!(marked(&a, GAMBLER, "haunting"));
    assert_eq!(named(&a, Viewer::Public, &DAY_DEATH).len(), 1);
}

#[test]
fn a_correction_about_anything_else_tells_nothing() {
    let game = usual();
    let mut a = start(&game);
    let outcomes = a
        .submit(Input::Edit {
            by: Actor::Facilitator,
            edit: hushfire_engine::input::Edit::Announce {
                about: Subject::Game,
                fact: Fact(name!("weather")),
                value: n("rain"),
            },
            reason: None,
        })
        .unwrap()
        .outcomes
        .clone();
    assert_eq!(outcomes.len(), 1, "only the correction: {outcomes:?}");
}

#[test]
fn a_seat_told_it_died_by_day_hears_it_at_once() {
    let game = cursing();
    let mut a = start(&game);
    assert!(!marked(&a, GAMBLER, "haunting"));
    a.submit(use_(GAMBLER, "wager", s(VILLAGER))).unwrap();
    assert!(marked(&a, GAMBLER, "haunting"));
    for v in [Viewer::Public, viewer(GAMBLER), viewer(WOLF)] {
        assert_eq!(named(&a, v, &DEATH_TOLD), [Value::Unit; 0], "{v:?} saw it");
    }
}

// Public guesses ---------------------------------------------------------------------------------

#[test]
fn a_public_guess_is_seen_by_everyone_with_its_result() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "wager", s(WOLF))).unwrap();
    for v in [Viewer::Public, viewer(WOLF), viewer(ORACLE)] {
        assert_eq!(named(&a, v, &DAY_ACTION).len(), 1);
    }
    assert!(!alive(&a, WOLF));
    assert!(matches!(a.state().phase, PhaseStatus::Ended));
}

// Private actions --------------------------------------------------------------------------------

#[test]
fn a_private_action_and_what_it_learns_are_seen_only_by_its_user() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(ORACLE, "consult", s(WOLF))).unwrap();
    assert_eq!(named(&a, viewer(ORACLE), &DAY_ACTION_SECRET).len(), 1);
    assert_eq!(learned(&a, ORACLE, "team"), [n("pack")]);
    for other in [Viewer::Public, viewer(WOLF), viewer(HARPOONER)] {
        assert_eq!(named(&a, other, &DAY_ACTION_SECRET).len(), 0);
        assert_eq!(named(&a, other, &DAY_ACTION).len(), 0);
    }
    assert_eq!(learned(&a, WOLF, "team").len(), 0);
}

#[test]
fn a_private_day_choice_is_read_at_night() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(ORACLE, "visit", Value::Unit)).unwrap();
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    assert_eq!(phase(&a), "night");
    a.submit(command(
        Actor::Facilitator,
        NIGHT_ORDER,
        CLOSE_SLOT,
        Value::Int(0),
    ))
    .unwrap();
    assert_eq!(learned(&a, ORACLE, "dreamt"), [Value::Bool(true)]);
}

#[test]
fn without_the_visit_nothing_comes_at_night() {
    let game = usual();
    let mut a = start(&game);
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    a.submit(command(
        Actor::Facilitator,
        NIGHT_ORDER,
        CLOSE_SLOT,
        Value::Int(0),
    ))
    .unwrap();
    assert_eq!(learned(&a, ORACLE, "dreamt").len(), 0);
}

// Consent ----------------------------------------------------------------------------------------

#[test]
fn a_proposal_asks_its_target_who_may_accept() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    let asked = named(&a, viewer(VILLAGER), &DAY_ASKED);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        named(&a, Viewer::Public, &DAY_ASKED).len(),
        0,
        "the question is the target's"
    );
    assert_eq!(named(&a, viewer(MATCHMAKER), &DAY_ASKED).len(), 0);
    let you = a.view(viewer(VILLAGER)).you.unwrap();
    assert_eq!(you.prompts[0].label.as_str(), "day-asked");
    // While it waits, its user can't act again and isn't offered to, but anyone else can.
    assert_eq!(offered(&a, MATCHMAKER), Vec::<String>::new());
    assert_eq!(
        refused(&mut a, use_(MATCHMAKER, "propose", s(ORACLE))),
        "busy"
    );
    assert_eq!(refused(&mut a, answer(WOLF, n("yes"))), "not-asked");
    a.submit(answer(VILLAGER, n("yes"))).unwrap();
    assert!(marked(&a, VILLAGER, "paired"));
    assert!(marked(&a, MATCHMAKER, "paired"));
    // The action was public, so its answer is too.
    assert_eq!(named(&a, Viewer::Public, &DAY_ANSWERED).len(), 1);
    assert!(!offered(&a, MATCHMAKER).is_empty(), "offered again");
    a.submit(use_(MATCHMAKER, "propose", s(ORACLE))).unwrap();
}

#[test]
fn a_refused_proposal_does_nothing() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    a.submit(answer(VILLAGER, n("no"))).unwrap();
    assert!(!marked(&a, VILLAGER, "paired"));
    assert!(!marked(&a, MATCHMAKER, "paired"));
}

#[test]
fn a_private_proposals_answer_is_seen_only_by_its_target() {
    let mut actions = usual_actions();
    actions[3] = map(vec![
        ("ability", n("propose")),
        ("public", Value::Bool(false)),
    ]);
    let game = game(settings_with(actions, vec![]));
    let mut a = start(&game);
    a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    assert_eq!(named(&a, Viewer::Public, &DAY_ACTION).len(), 0);
    a.submit(answer(VILLAGER, n("yes"))).unwrap();
    assert_eq!(named(&a, viewer(VILLAGER), &DAY_ANSWERED_SECRET).len(), 1);
    for other in [Viewer::Public, viewer(MATCHMAKER)] {
        assert_eq!(named(&a, other, &DAY_ANSWERED_SECRET).len(), 0);
        assert_eq!(named(&a, other, &DAY_ANSWERED).len(), 0);
    }
    assert!(marked(&a, MATCHMAKER, "paired"));
}

#[test]
fn the_narrator_can_answer_for_the_seat_asked() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    a.submit(command(
        Actor::Facilitator,
        DAY_ACTIONS,
        ANSWER,
        map(vec![("seat", s(VILLAGER)), ("answer", n("yes"))]),
    ))
    .unwrap();
    assert!(marked(&a, VILLAGER, "paired"));
}

// A neighbour, with the other neighbour's consent ------------------------------------------------

/// The usual actions, and the wolf's brawl in public.
fn brawling() -> Game {
    let mut actions = usual_actions();
    actions.push(map(vec![
        ("ability", n("brawl")),
        ("public", Value::Bool(true)),
    ]));
    game(settings_with(actions, vec![]))
}

/// The Narrator kills a seat by hand.
fn killed(seat: u16) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit: hushfire_engine::input::Edit::Truth {
            subject: Subject::Seat(SeatId(seat)),
            fact: ALIVE,
            value: Value::Bool(false),
        },
        reason: None,
    }
}

#[test]
fn a_neighbour_dies_if_the_other_neighbour_agrees() {
    let game = brawling();
    let mut a = start(&game);
    // The wolf sits between the harpooner and the villager.
    a.submit(use_(WOLF, "brawl", s(HARPOONER))).unwrap();
    assert_eq!(named(&a, viewer(VILLAGER), &DAY_ASKED).len(), 1);
    for other in [
        Viewer::Public,
        viewer(HARPOONER),
        viewer(WOLF),
        viewer(ORACLE),
    ] {
        assert_eq!(named(&a, other, &DAY_ASKED).len(), 0, "{other:?} is asked");
    }
    assert!(alive(&a, HARPOONER), "nothing happens before the answer");
    a.submit(answer(VILLAGER, n("yes"))).unwrap();
    assert!(!alive(&a, HARPOONER));
    assert!(alive(&a, VILLAGER));
}

#[test]
fn a_neighbour_lives_if_the_other_neighbour_refuses() {
    let game = brawling();
    let mut a = start(&game);
    a.submit(use_(WOLF, "brawl", s(VILLAGER))).unwrap();
    assert_eq!(refused(&mut a, answer(VILLAGER, n("yes"))), "not-asked");
    a.submit(answer(HARPOONER, n("no"))).unwrap();
    assert!(alive(&a, VILLAGER));
    assert!(alive(&a, HARPOONER));
}

#[test]
fn a_seat_that_isnt_a_living_neighbour_comes_to_nothing() {
    let game = brawling();
    let mut a = start(&game);
    // As with any choice the ability doesn't allow, nothing is refused and nothing happens.
    a.submit(use_(WOLF, "brawl", s(ORACLE))).unwrap();
    for seat in [HARPOONER, VILLAGER, ORACLE] {
        assert_eq!(named(&a, viewer(seat), &DAY_ASKED).len(), 0);
        assert!(alive(&a, seat));
    }
}

#[test]
fn the_dead_are_passed_over_to_find_the_neighbours() {
    let game = brawling();
    let mut a = start(&game);
    // With the villager dead, the oracle is the wolf's neighbour on that side.
    a.submit(killed(VILLAGER)).unwrap();
    a.submit(use_(WOLF, "brawl", s(ORACLE))).unwrap();
    assert_eq!(named(&a, viewer(HARPOONER), &DAY_ASKED).len(), 1);
    a.submit(answer(HARPOONER, n("yes"))).unwrap();
    assert!(!alive(&a, ORACLE));
}

#[test]
fn a_brawl_is_once_a_day() {
    let game = brawling();
    let mut a = start(&game);
    a.submit(use_(WOLF, "brawl", s(HARPOONER))).unwrap();
    a.submit(answer(VILLAGER, n("no"))).unwrap();
    let again = refused(&mut a, use_(WOLF, "brawl", s(VILLAGER)));
    assert_ne!(again, "", "the second brawl today is refused");
}

// Actions waiting side by side -------------------------------------------------------------------

/// Every action: the usual ones, with the proposal private, and the dare and the portent.
fn side_by_side() -> Game {
    let action = |ability: &str, public: bool| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(public)),
        ])
    };
    let mut actions = usual_actions();
    actions[3] = action("propose", false);
    actions.push(action("dare", true));
    actions.push(action("portent", false));
    game(settings_with(actions, vec![("narrator-choices", n("ask"))]))
}

/// What a command's sender is told: that it was taken, or why not.
fn reply(a: &mut Authority<'_>, input: Input) -> Result<(), String> {
    match a.submit(input) {
        Ok(_) => Ok(()),
        Err(Rejection::Refused(Refusal(reason))) => Err(reason.to_string()),
        Err(other) => Err(format!("{other:?}")),
    }
}

/// Plays a day in which the oracle consults on the wolf and visits, and the gambler wagers
/// wrongly on the harpooner and dies, so the day is checked and resumed. With `waiting`, the
/// matchmaker has first proposed in private to the villager, who hasn't answered.
fn a_day_beside(game: &Game, waiting: bool) -> (Authority<'_>, Vec<Result<(), String>>) {
    let mut a = start(game);
    if waiting {
        a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    }
    let replies = vec![
        reply(&mut a, use_(ORACLE, "consult", s(WOLF))),
        reply(&mut a, use_(ORACLE, "visit", Value::Unit)),
        reply(&mut a, use_(GAMBLER, "wager", s(HARPOONER))),
        reply(&mut a, use_(ORACLE, "consult", s(GAMBLER))),
        reply(&mut a, answer(ORACLE, n("yes"))),
    ];
    assert!(!alive(&a, GAMBLER));
    assert_eq!(phase(&a), "day");
    (a, replies)
}

/// One seat's private action waiting for an answer shows nowhere else: a third seat's view, and
/// what it's told when it acts, are the same whether or not that action waits.
#[test]
fn a_waiting_private_action_shows_nowhere_but_to_those_it_involves() {
    let game = side_by_side();
    let (with, with_replies) = a_day_beside(&game, true);
    let (without, without_replies) = a_day_beside(&game, false);
    assert_eq!(with_replies, without_replies);
    assert_eq!(with_replies[0], Ok(()), "the oracle isn't kept waiting");
    for v in [
        Viewer::Public,
        viewer(ORACLE),
        viewer(GAMBLER),
        viewer(WOLF),
    ] {
        assert_eq!(
            serde_json::to_value(with.project(v)).unwrap(),
            serde_json::to_value(without.project(v)).unwrap(),
            "{v:?} could tell an action was waiting",
        );
        assert_eq!(
            serde_json::to_value(with.view(v)).unwrap(),
            serde_json::to_value(without.view(v)).unwrap(),
            "{v:?}'s screen showed an action was waiting",
        );
    }
    // The proposal is still waiting, and its answer still counts.
    let mut with = with;
    with.submit(answer(VILLAGER, n("yes"))).unwrap();
    assert!(marked(&with, MATCHMAKER, "paired"));
}

/// Two seats' actions wait side by side, and each resolves when its own answer comes, in
/// whichever order the answers come.
#[test]
fn two_seats_waiting_actions_resolve_in_either_order() {
    let game = side_by_side();
    for villager_first in [true, false] {
        let mut a = start(&game);
        a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
        a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
        // Each user waits on their own action, and nobody else does.
        for (by, ability) in [(MATCHMAKER, "propose"), (GAMBLER, "wager")] {
            assert_eq!(refused(&mut a, use_(by, ability, s(ORACLE))), "busy");
        }
        let villager = answer(VILLAGER, n("yes"));
        let narrator = command(Actor::Facilitator, DAY_ACTIONS, DECIDE, n("storm"));
        let (first, second) = if villager_first {
            (villager, narrator)
        } else {
            (narrator, villager)
        };
        a.submit(first).unwrap();
        assert_eq!(
            marked(&a, MATCHMAKER, "paired"),
            villager_first,
            "only the answered action resolves ({villager_first})"
        );
        assert_eq!(
            learned(&a, GAMBLER, "omen").len(),
            usize::from(!villager_first)
        );
        a.submit(second).unwrap();
        assert!(marked(&a, MATCHMAKER, "paired") && marked(&a, VILLAGER, "paired"));
        assert_eq!(learned(&a, GAMBLER, "omen"), [n("storm")]);
        // Both users are free again.
        a.submit(use_(MATCHMAKER, "propose", s(ORACLE))).unwrap();
        a.submit(use_(GAMBLER, "wager", s(WOLF))).unwrap();
    }
}

/// A seat two actions ask is asked one thing at a time, in the order the actions asked, and
/// each answer goes to the action that asked it.
#[test]
fn a_seat_two_actions_ask_answers_them_one_at_a_time() {
    let game = side_by_side();
    let mut a = start(&game);
    a.submit(use_(MATCHMAKER, "propose", s(VILLAGER))).unwrap();
    a.submit(use_(GAMBLER, "dare", s(VILLAGER))).unwrap();
    let asked = |a: &Authority<'_>| named(a, viewer(VILLAGER), &DAY_ASKED);
    assert_eq!(asked(&a).len(), 1, "the dare waits its turn");
    assert_eq!(asked(&a)[0].get(&name!("by")), Some(&s(MATCHMAKER)));
    a.submit(answer(VILLAGER, n("no"))).unwrap();
    assert!(!marked(&a, MATCHMAKER, "paired"));
    assert_eq!(asked(&a).len(), 2, "now the dare is asked");
    assert_eq!(asked(&a)[1].get(&name!("by")), Some(&s(GAMBLER)));
    let you = a.view(viewer(VILLAGER)).you.unwrap();
    assert_eq!(you.prompts[0].label.as_str(), "day-asked");
    a.submit(answer(VILLAGER, n("yes"))).unwrap();
    assert!(marked(&a, VILLAGER, "dared"));
    assert_eq!(refused(&mut a, answer(VILLAGER, n("yes"))), "not-asked");
}

/// The Narrator decides each waiting action by its user, or the one waiting longest.
#[test]
fn the_narrator_decides_each_waiting_action_on_its_own() {
    let game = side_by_side();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
    a.submit(use_(ORACLE, "portent", Value::Unit)).unwrap();
    let board = a.view(Viewer::Truth).narrator.unwrap();
    let decisions = board
        .prompts
        .iter()
        .filter(|p| p.label.as_str() == "decide")
        .count();
    assert_eq!(decisions, 2, "{board:?}");
    a.submit(command(
        Actor::Facilitator,
        DAY_ACTIONS,
        DECIDE,
        map(vec![("by", s(ORACLE)), ("answer", n("dusk"))]),
    ))
    .unwrap();
    assert_eq!(learned(&a, ORACLE, "portent"), [n("dusk")]);
    assert_eq!(learned(&a, GAMBLER, "omen").len(), 0);
    assert_eq!(
        refused(
            &mut a,
            command(
                Actor::Facilitator,
                DAY_ACTIONS,
                DECIDE,
                map(vec![("by", s(ORACLE)), ("answer", n("dawn"))]),
            )
        ),
        "nothing-to-decide"
    );
    a.submit(command(Actor::Facilitator, DAY_ACTIONS, DECIDE, n("storm")))
        .unwrap();
    assert_eq!(learned(&a, GAMBLER, "omen"), [n("storm")]);
}

// The Narrator -----------------------------------------------------------------------------------

#[test]
fn the_narrator_can_act_for_a_player() {
    let game = usual();
    let mut a = start(&game);
    a.submit(command(
        Actor::Facilitator,
        DAY_ACTIONS,
        USE,
        map(vec![
            ("seat", s(HARPOONER)),
            (
                "use",
                map(vec![("ability", n("harpoon")), ("choice", s(WOLF))]),
            ),
        ]),
    ))
    .unwrap();
    assert!(!alive(&a, WOLF));
}

#[test]
fn choices_left_to_the_narrator_use_their_default_unless_the_narrator_is_asked() {
    let game = usual();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
    assert_eq!(
        learned(&a, GAMBLER, "omen"),
        [n("calm")],
        "the first, in canonical order"
    );

    let game = game_asking();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
    assert_eq!(
        learned(&a, GAMBLER, "omen").len(),
        0,
        "it waits for the Narrator"
    );
    let board = a.view(Viewer::Truth).narrator.unwrap();
    assert!(board.prompts.iter().any(|p| p.label.as_str() == "decide"));
    a.submit(command(Actor::Facilitator, DAY_ACTIONS, DECIDE, n("storm")))
        .unwrap();
    assert_eq!(learned(&a, GAMBLER, "omen"), [n("storm")]);
}

fn game_asking() -> Game {
    game(settings_with(
        usual_actions(),
        vec![("narrator-choices", n("ask"))],
    ))
}

// Settings ---------------------------------------------------------------------------------------

#[test]
fn settings_are_checked_against_the_abilities() {
    let module = DayActions::with_rules(Arc::new(rules()));
    let day = PhaseId(name!("day"));
    let check = |actions: Vec<Value>| {
        hushfire_engine::module::Module::check_settings(
            &module,
            &day,
            &settings_with(actions, vec![]),
        )
    };
    let action = |ability: &str, public: bool| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(public)),
        ])
    };
    assert!(check(usual_actions()).is_ok());
    assert!(
        check(vec![action("ghost", true)])
            .unwrap_err()
            .contains("no ability ghost")
    );
    assert!(
        check(vec![action("dream", false)])
            .unwrap_err()
            .contains("can't be used")
    );
    assert!(
        check(vec![action("harpoon", false)])
            .unwrap_err()
            .contains("must be public")
    );
    assert!(
        check(vec![action("visit", false), action("visit", false)])
            .unwrap_err()
            .contains("twice")
    );
    assert!(
        hushfire_engine::module::Module::check_settings(&module, &day, &Value::Unit)
            .unwrap_err()
            .contains("actions")
    );
    // A judged action needs the Narrator asked.
    assert!(
        check(vec![action("augury", false)])
            .unwrap_err()
            .contains("augury is carried out by the Narrator")
    );
    let asked = settings_with(
        vec![action("augury", false)],
        vec![("narrator-choices", n("ask"))],
    );
    assert_eq!(
        hushfire_engine::module::Module::check_settings(&module, &day, &asked),
        Ok(())
    );
}

#[test]
fn the_narrator_carries_out_a_judged_day_action_and_says_when_its_done() {
    let augury = map(vec![
        ("ability", n("augury")),
        ("public", Value::Bool(false)),
    ]);
    let game = game(settings_with(
        vec![augury],
        vec![("narrator-choices", n("ask"))],
    ));
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "augury", Value::Unit)).unwrap();
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let question = narrator
        .prompts
        .into_iter()
        .find(|prompt| prompt.label == DECIDE)
        .unwrap();
    // A text box for the Narrator's note, which they may leave empty.
    assert_eq!(question.kind, PromptKind::Write { most: 500 });
    assert_eq!(question.pass.map(|p| p.key), Some("judge-done".to_owned()));
    assert_eq!(question.wording.key.as_str(), "day-decide-judge");
    for v in [
        Viewer::Public,
        viewer(GAMBLER),
        viewer(WOLF),
        viewer(ORACLE),
    ] {
        let view = serde_json::to_string(&a.view(v)).unwrap();
        assert!(!view.contains("day-decide"), "{v:?} sees the question");
    }
    assert!(!marked(&a, GAMBLER, "augured"));
    a.submit(command(
        Actor::Facilitator,
        DAY_ACTIONS,
        DECIDE,
        Value::Unit,
    ))
    .unwrap();
    assert!(marked(&a, GAMBLER, "augured"));
}

/// The judged day actions on offer, with the Narrator asked.
fn judged_game() -> Game {
    let action = |ability: &str| {
        map(vec![
            ("ability", n(ability)),
            ("public", Value::Bool(false)),
        ])
    };
    game(settings_with(
        vec![action("augury"), action("vision")],
        vec![("narrator-choices", n("ask"))],
    ))
}

fn decide_for(by: u16, answer: Value) -> Input {
    command(
        Actor::Facilitator,
        DAY_ACTIONS,
        DECIDE,
        map(vec![("by", s(by)), ("answer", answer)]),
    )
}

/// The words of every stored text `viewer`'s screen mentions, and its story's keys.
fn mentions(a: &Authority<'_>, viewer: Viewer) -> (Vec<FreeTextRef>, Vec<String>) {
    let story = a.story(viewer);
    let texts = written::mentioned(&a.view(viewer), &story);
    (
        texts.into_iter().collect(),
        story.into_iter().map(|line| line.text.key).collect(),
    )
}

#[test]
fn the_narrators_note_on_a_judged_day_action_is_theirs_alone() {
    let game = judged_game();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "augury", Value::Unit)).unwrap();
    a.submit(decide_for(GAMBLER, Value::Text(FreeTextRef(4))))
        .unwrap();
    assert!(marked(&a, GAMBLER, "augured"), "the note says it's done");

    let (texts, story) = mentions(&a, Viewer::Truth);
    assert_eq!(texts, [FreeTextRef(4)]);
    assert!(story.contains(&"judge-noted".to_owned()), "{story:?}");
    let noted = a
        .story(Viewer::Truth)
        .into_iter()
        .find(|line| line.text.key == "judge-noted")
        .unwrap();
    assert_eq!(
        noted.text.details.get(&name!("ability")),
        Some(&Detail::Name(name!("augury")))
    );
    assert_eq!(
        noted.text.details.get(&name!("holder")),
        Some(&Detail::Seat(SeatId(GAMBLER)))
    );
    for v in [
        Viewer::Public,
        viewer(GAMBLER),
        viewer(WOLF),
        viewer(ORACLE),
    ] {
        let (texts, story) = mentions(&a, v);
        assert!(texts.is_empty(), "{v:?} is sent the note's words");
        assert!(
            !story.iter().any(|k| k.starts_with("judge-noted")),
            "{v:?}: {story:?}"
        );
        assert!(named(&a, v, &JUDGE_NOTED).is_empty(), "{v:?} sees the note");
    }
}

#[test]
fn a_judged_day_action_that_requires_a_note_is_done_only_with_one() {
    let game = judged_game();
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "vision", Value::Unit)).unwrap();
    let question = a
        .view(Viewer::Truth)
        .narrator
        .unwrap()
        .prompts
        .into_iter()
        .find(|prompt| prompt.label == DECIDE)
        .unwrap();
    assert_eq!(question.kind, PromptKind::Write { most: 500 });
    assert_eq!(question.pass, None, "it can't be left without a note");

    let refused = a.submit(decide_for(GAMBLER, Value::Unit)).unwrap_err();
    assert_eq!(refused.reason().as_str(), "note-needed");
    assert!(!marked(&a, GAMBLER, "visioned"));
    a.submit(decide_for(GAMBLER, Value::Text(FreeTextRef(9))))
        .unwrap();
    assert!(marked(&a, GAMBLER, "visioned"));
    assert_eq!(mentions(&a, Viewer::Truth).0, [FreeTextRef(9)]);
    assert_eq!(mentions(&a, viewer(GAMBLER)).0, Vec::<FreeTextRef>::new());
}

#[test]
fn only_a_judged_ability_takes_written_words() {
    let omen = map(vec![("ability", n("omen")), ("public", Value::Bool(false))]);
    let game = game(settings_with(
        vec![omen],
        vec![("narrator-choices", n("ask"))],
    ));
    let mut a = start(&game);
    a.submit(use_(GAMBLER, "omen", Value::Unit)).unwrap();
    let refused = a
        .submit(decide_for(GAMBLER, Value::Text(FreeTextRef(2))))
        .unwrap_err();
    assert_eq!(refused.reason().as_str(), "bad-answer");
}
