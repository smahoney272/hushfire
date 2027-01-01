//! A small test game for the night order: fixed roles, three abilities and a day that only waits.
//!
//! Roles: `watcher` learns a seat's team, `guard` protects a seat, `wolf` (taken together) kills
//! an unprotected seat, `villager` has no night step. None of this is real content.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "test helpers may panic, and each test file uses only some of them"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility, VisibilityClass};
use hushfire_stdlib::night::{
    CHOOSE, CLOSE_SLOT, MODULE, NightOrder, ROLE, ROLE_LIST, SLOT_TIMER, TELL,
};
use hushfire_stdlib::setup::BELIEVES;
use serde_json::json;

pub(crate) const WATCHER: Name = name!("watcher");
pub(crate) const GUARD: Name = name!("guard");
pub(crate) const WOLF: Name = name!("wolf");
pub(crate) const VILLAGER: Name = name!("villager");
pub(crate) const TEAM: Fact = Fact(name!("team"));
pub(crate) const DAY_TIMER: DeadlineId = DeadlineId(name!("day-timer"));

const DEAL: ModuleId = ModuleId(name!("test-deal"));

fn team_of(role: &Name) -> Value {
    if *role == WOLF {
        Value::Name(name!("pack"))
    } else {
        Value::Name(name!("village"))
    }
}

/// Deals the roles in its settings, one per seat, and publishes the role list.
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
        let roles = ctx
            .settings
            .get(&name!("roles"))
            .unwrap()
            .as_list()
            .unwrap();
        let mut events = Vec::new();
        for (seat, role) in ctx.state.seats.iter().zip(roles) {
            let role = role.as_name().unwrap();
            events.push(Event::TruthSet {
                subject: Subject::Seat(*seat),
                fact: ROLE,
                value: Value::Name(role.clone()),
            });
            events.push(Event::TruthSet {
                subject: Subject::Seat(*seat),
                fact: TEAM,
                value: team_of(role),
            });
        }
        let believes = ctx
            .settings
            .get(&name!("believes"))
            .and_then(Value::as_list);
        for belief in believes.unwrap_or_default() {
            let seat = belief.get(&name!("seat")).and_then(Value::as_seat).unwrap();
            events.push(Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: BELIEVES,
                value: belief.get(&name!("role")).unwrap().clone(),
            });
        }
        let grants = ctx.settings.get(&name!("grants")).and_then(Value::as_list);
        let mut granted: BTreeMap<SeatId, Vec<Value>> = BTreeMap::new();
        for grant in grants.unwrap_or_default() {
            let seat = grant.get(&name!("seat")).and_then(Value::as_seat).unwrap();
            // A copy as the language's `grant` stores it, lasting all game.
            granted.entry(seat).or_default().push(map(vec![
                ("ability", grant.get(&name!("ability")).unwrap().clone()),
                ("source", Value::Unit),
                ("until", Value::Name(name!("game"))),
                ("team", Value::Unit),
                ("borrowed", Value::Name(name!("as-holder"))),
                ("site", Value::List(Vec::new())),
            ]));
        }
        for (seat, copies) in granted {
            events.push(Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: Fact(name!("granted")),
                value: Value::List(copies),
            });
        }
        events.push(Event::Announced {
            about: Subject::Game,
            fact: ROLE_LIST,
            value: ctx.settings.get(&name!("list")).unwrap().clone(),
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

/// The test abilities, in the ability language.
pub(crate) fn rules() -> Rules {
    rules_with(&json!({}))
}

/// The test abilities, with some replaced or added by id. Each is given as its trigger and steps.
/// An id starting with a role's name belongs to that role.
pub(crate) fn rules_with(changes: &serde_json::Value) -> Rules {
    let night = json!({ "act": { "window": "night" } });
    let choose = json!({ "pick": { "var": "seat", "from": { "players": null } } });
    let mut abilities = json!({
        "watcher-looks": [night, [choose, { "tell": {
            "to": { "of": ["me"] }, "about": { "get": "seat" }, "fact": "team",
            "value": { "attr": { "of": { "get": "seat" }, "facet": "team" } },
        } }]],
        "guard-protects": [night, [choose, { "mark": {
            "on": { "get": "seat" }, "kind": "protected", "until": "dawn",
        } }]],
        "wolf-kills": [night, [choose, { "kill": {
            "target": { "get": "seat" }, "cause": "wolves",
        } }]],
    });
    let all = abilities.as_object_mut().unwrap();
    all.extend(changes.as_object().unwrap().clone());
    let held = |role: &Name| -> Vec<&String> {
        let prefix = format!("{role}-");
        all.keys().filter(|id| id.starts_with(&prefix)).collect()
    };
    let roles: serde_json::Map<_, _> = [WATCHER, GUARD, WOLF, VILLAGER]
        .iter()
        .map(|role| {
            let team = json!({ "name": team_of(role).as_name().unwrap() });
            let role_def = json!({ "facets": { "team": team }, "abilities": held(role) });
            (role.to_string(), role_def)
        })
        .collect();
    // An optional third part is the ability's signature, a fourth its options and a fifth its guard.
    let mut defs: Vec<serde_json::Value> = all
        .iter()
        .map(|(id, parts)| {
            let mut ability = json!({ "id": id, "trigger": parts[0], "body": parts[1] });
            if let Some(signature) = parts.get(2).filter(|s| !s.is_null()) {
                ability["signature"] = signature.clone();
            }
            if let Some(options) = parts.get(3) {
                ability["options"] = options.clone();
            }
            if let Some(guard) = parts.get(4) {
                ability["guard"] = guard.clone();
            }
            json!({ "ability": ability })
        })
        .collect();
    defs.push(json!({ "ability": { "id": "protection", "trigger": { "static": {
        "query": "defence",
        "filter": { "has": { "on": { "field": { "of": "arg", "field": "0" } }, "kind": "protected" } },
        "value": { "int": 1 },
    } } } }));
    // Abilities named `game-…` are the game's own, as rules a night can run.
    let mut game: Vec<String> = all
        .keys()
        .filter(|id| id.starts_with("game-"))
        .cloned()
        .collect();
    game.push("protection".to_owned());
    let def = json!({
        "roles": roles,
        "abilities": defs,
        "game-abilities": game,
        "decls": {
            "events": { "howl": "public", "whisper": "seats" },
            "states": { "jailed": { "withholds": ["abilities"] } },
        },
    });
    Rules::compile(serde_json::from_value(def).unwrap()).unwrap()
}

pub(crate) fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(k, v)| (Name::new(k).unwrap(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

pub(crate) fn names(list: &[Name]) -> Value {
    Value::List(list.iter().cloned().map(Value::Name).collect())
}

/// A step's settings, with extra entries.
pub(crate) fn step(role: &Name, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![("role", Value::Name(role.clone()))];
    entries.extend(extra);
    map(entries)
}

/// The usual night: guard, then the wolves together (released at dawn), then the watcher.
pub(crate) fn usual_steps() -> Vec<Value> {
    vec![
        step(&GUARD, vec![]),
        step(
            &WOLF,
            vec![
                ("acts", Value::Name(name!("together"))),
                ("release", Value::Name(name!("dawn"))),
            ],
        ),
        step(&WATCHER, vec![]),
    ]
}

pub(crate) fn settings(style: &str, steps: Vec<Value>) -> Value {
    map(vec![
        ("style", Value::Name(Name::new(style).unwrap())),
        ("steps", Value::List(steps)),
    ])
}

/// A game where seat `n` holds `roles[n]`, the role list is `list`, and nights use `night`.
pub(crate) fn game(roles: &[Name], list: &[Name], night: Value) -> Game {
    game_with(rules(), roles, list, night)
}

/// A game like [`game`], with these abilities.
pub(crate) fn game_with(abilities: Rules, roles: &[Name], list: &[Name], night: Value) -> Game {
    game_believing(abilities, roles, list, night, &[])
}

/// A game like [`game_with`], where each seat in `believes` believes it holds that role.
pub(crate) fn game_believing(
    abilities: Rules,
    roles: &[Name],
    list: &[Name],
    night: Value,
    believes: &[(u16, Name)],
) -> Game {
    game_granting(abilities, roles, list, night, believes, &[])
}

/// A game like [`game_believing`], where each seat in `grants` also holds a copy of that ability,
/// as the language's `grant` gives one.
pub(crate) fn game_granting(
    abilities: Rules,
    roles: &[Name],
    list: &[Name],
    night: Value,
    believes: &[(u16, Name)],
    grants: &[(u16, &str)],
) -> Game {
    let grants = grants
        .iter()
        .map(|(seat, ability)| {
            map(vec![
                ("seat", Value::Seat(SeatId(*seat))),
                ("ability", Value::Name(Name::new(*ability).unwrap())),
            ])
        })
        .collect();
    let believes = believes
        .iter()
        .map(|(seat, role)| {
            map(vec![
                ("seat", Value::Seat(SeatId(*seat))),
                ("role", Value::Name(role.clone())),
            ])
        })
        .collect();
    let plan = PhasePlan {
        start: PhaseId(name!("deal")),
        phases: vec![
            Phase {
                id: PhaseId(name!("deal")),
                modules: vec![ModuleUse {
                    module: DEAL,
                    settings: map(vec![
                        ("roles", names(roles)),
                        ("list", names(list)),
                        ("believes", Value::List(believes)),
                        ("grants", Value::List(grants)),
                    ]),
                }],
                exits: vec![Exit {
                    when: Trigger::Event {
                        module: DEAL,
                        name: name!("dealt"),
                    },
                    to: Transition::To(PhaseId(name!("night"))),
                }],
            },
            Phase {
                id: PhaseId(name!("night")),
                modules: vec![ModuleUse {
                    module: MODULE,
                    settings: night,
                }],
                exits: vec![Exit {
                    when: Trigger::Event {
                        module: MODULE,
                        name: hushfire_stdlib::night::DAWN,
                    },
                    to: Transition::To(PhaseId(name!("day"))),
                }],
            },
            Phase {
                id: PhaseId(name!("day")),
                modules: vec![],
                exits: vec![
                    Exit {
                        when: Trigger::Advance,
                        to: Transition::To(PhaseId(name!("night"))),
                    },
                    Exit {
                        when: Trigger::Deadline(DAY_TIMER),
                        to: Transition::End,
                    },
                ],
            },
        ],
    };
    let seats = u16::try_from(roles.len()).unwrap();
    let order = NightOrder::with_rules(Arc::new(abilities));
    Game::new(plan, vec![Box::new(Deal), Box::new(order)], seats).unwrap()
}

pub(crate) fn start(game: &Game, seed: u64) -> Authority<'_> {
    let mut authority = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    authority
}

fn command(actor: Actor, action: Name, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module: MODULE,
        action,
        args,
    })
}

/// Seat `by` chooses `target`.
pub(crate) fn choose(by: u16, target: u16) -> Input {
    command(Actor::Seat(SeatId(by)), CHOOSE, Value::Seat(SeatId(target)))
}

/// The Narrator closes slot `slot`.
pub(crate) fn close(slot: i64) -> Input {
    command(Actor::Facilitator, CLOSE_SLOT, Value::Int(slot))
}

/// The authority's slot timer closes slot `slot`.
pub(crate) fn timer(slot: i64) -> Input {
    command(Actor::Policy(SLOT_TIMER), CLOSE_SLOT, Value::Int(slot))
}

/// The Narrator tells `seat` that `about` has `value` for `fact`.
pub(crate) fn tell(seat: u16, about: u16, fact: &Fact, value: Value) -> Input {
    command(
        Actor::Facilitator,
        TELL,
        map(vec![
            ("seat", Value::Seat(SeatId(seat))),
            ("about", Value::Seat(SeatId(about))),
            ("fact", Value::Name(fact.0.clone())),
            ("value", value),
        ]),
    )
}

pub(crate) fn command_by(by: Actor, action: Name, args: Value) -> Input {
    command(by, action, args)
}

/// Everything `viewer` has seen so far.
pub(crate) fn seen(authority: &Authority<'_>, viewer: Viewer) -> Vec<PlayerEvent> {
    match authority.project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => panic!("use the state for truth"),
    }
}

/// What `viewer` sees of the last batch.
pub(crate) fn last(authority: &Authority<'_>, viewer: Viewer) -> Vec<PlayerEvent> {
    authority
        .log()
        .batches()
        .last()
        .unwrap()
        .outcomes
        .iter()
        .filter_map(|e| e.project(viewer))
        .collect()
}

/// The names of the night order's events in `events`.
pub(crate) fn night_events(events: &[PlayerEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { module, name, .. } if *module == MODULE => Some(name.to_string()),
            PlayerEvent::Learned { fact, .. } => Some(format!("learned {fact}")),
            PlayerEvent::Announced { fact, .. } => Some(format!("announced {fact}")),
            _ => None,
        })
        .collect()
}

/// The roles in each public `slot-opened` event, in order.
pub(crate) fn slot_roles(events: &[PlayerEvent]) -> Vec<Vec<String>> {
    events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Module {
                module, name, data, ..
            } if *module == MODULE && name.as_str() == "slot-opened" => Some(
                data.get(&name!("roles"))
                    .unwrap()
                    .as_list()
                    .unwrap()
                    .iter()
                    .map(|r| r.as_name().unwrap().to_string())
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}
