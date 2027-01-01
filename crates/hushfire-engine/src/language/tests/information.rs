//! Decision types and the policies that decide without a Narrator
//! ([ADR 0072](../../../../../docs/adr/0072-information-policies.md)).

use serde_json::json;

use super::*;
use crate::deciding::Decider;
use crate::language::ast::PromptKind;
use crate::language::information::{Policies, Policy};
use crate::language::run::Earlier;
use crate::language::store::LIED_TO;
use crate::layers::{Chooser, Known, Look, Subject};
use crate::name as constant;

/// The counter learns a number that's really 1, of 0 to 4, each night.
fn counting(truth: &str, suited: Option<&[&str]>) -> Rules {
    let tell = json!({ "tell": { "to": { "of": ["me"] }, "fact": "evil-count",
        "value": { "int": 1 }, "truth": truth } });
    let mut decls = json!({ "falsifiers": { "evil-count": { "number": { "min": 0, "max": 4 } } } });
    if let Some(suited) = suited {
        decls["policies"] = json!({ "count": suited });
    }
    rules(json!({
        "roles": {
            "counter": role("good", "folk", &["count"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [{ "ability": { "id": "count",
            "trigger": { "phase": { "phase": "night" } }, "body": [tell] } }],
        "decls": decls,
    }))
}

fn table(rules: Rules) -> Table {
    Table::new(rules, &["counter", "villager"])
}

fn malfunctioning(mut t: Table) -> Table {
    let marker = store::record([
        (constant!("kind"), name("malfunction")),
        (constant!("stacks"), Value::Int(1)),
    ]);
    t.set(
        Subject::Seat(SeatId(0)),
        "markers",
        Value::List(vec![marker]),
    );
    t
}

/// What the counter is told on each of `nights` nights with nobody to ask.
fn unattended(mut t: Table, policy: Policy, nights: usize) -> Vec<Look> {
    t.facilitator = false;
    t.rules = t.rules.clone().with_policies(Policies {
        policy,
        abilities: BTreeMap::new(),
    });
    for _ in 0..nights {
        t.enter("night");
    }
    looks(&t)
}

fn looks(t: &Table) -> Vec<Look> {
    let told = t.history.iter().filter_map(|e| match e {
        Event::Told { look, .. } => Some(look.clone()),
        _ => None,
    });
    told.collect()
}

fn shown(looks: &[Look]) -> Vec<i64> {
    let mut shown: Vec<i64> = looks.iter().filter_map(|l| l.shown.as_int()).collect();
    shown.sort_unstable();
    shown.dedup();
    shown
}

#[test]
fn what_may_be_false_is_true_until_the_ability_malfunctions() {
    let mut t = table(counting("may-be-false", None));
    t.enter("night");
    assert_eq!(t.prompts, []);
    assert_eq!(looks(&t)[0].chosen_by, Chooser::Truth);

    let mut t = malfunctioning(table(counting("may-be-false", None)));
    t.answer([Value::Int(1)]);
    t.enter("night");
    let prompt = &t.prompts[0];
    let all: Vec<Value> = (0..=4).map(Value::Int).collect();
    assert_eq!(prompt.options, all, "the true answer is one of them");
    assert_eq!(prompt.kind, PromptKind::Info);
    assert_eq!(prompt.truth, Some(Value::Int(1)));
    // The Narrator chose the truth, and the log says it was they who chose.
    let look = &looks(&t)[0];
    assert_eq!(look.shown, look.truth);
    assert_eq!(look.chosen_by, Chooser::Facilitator);
    check_declared_visibility(&t);
}

#[test]
fn what_must_be_false_never_offers_the_truth_but_shows_it_to_the_narrator() {
    let mut t = table(counting("false", None));
    t.answer([Value::Int(3)]);
    t.enter("night");
    assert_eq!(t.prompts[0].kind, PromptKind::FalseInfo);
    assert_eq!(t.prompts[0].truth, Some(Value::Int(1)));
    assert!(!t.prompts[0].options.contains(&Value::Int(1)));
}

#[test]
fn a_question_says_what_was_last_told_about_the_same_thing() {
    let mut t = table(counting("arbitrary", None));
    let count = Fact(constant!("evil-count"));
    let told = |about, fact: &Fact, value| Known {
        about,
        fact: fact.clone(),
        value: Value::Int(value),
        learned_at: BatchIndex(0),
    };
    let own = |seat| Earlier {
        seat: Some(SeatId(seat)),
        value: Value::Int(4),
    };
    t.state.knowledge.public = vec![
        told(Subject::Game, &count, 3),
        // Another fact, and the same one about a player.
        told(Subject::Game, &Fact(constant!("other")), 9),
        told(Subject::Seat(SeatId(1)), &count, 9),
    ];
    // Another player was told something too, which is no business of this one's.
    t.state
        .knowledge
        .seats
        .insert(SeatId(1), vec![told(Subject::Game, &count, 9)]);
    t.answer([Value::Int(4), Value::Int(4)]);
    t.enter("night");
    let table = Earlier {
        seat: None,
        value: Value::Int(3),
    };
    assert_eq!(t.prompts[0].earlier, std::slice::from_ref(&table));
    t.enter("night");
    assert_eq!(t.prompts[1].earlier, [table, own(0)]);
}

#[test]
fn an_arbitrary_answer_is_the_narrators_even_when_the_ability_works() {
    let mut t = table(counting("arbitrary", None));
    t.answer([Value::Int(4)]);
    t.enter("night");
    assert_eq!(t.learned_fact(0, "evil-count"), [Value::Int(4)]);
    assert_eq!(looks(&t)[0].truth, Value::Int(1));
}

#[test]
fn nobody_is_asked_for_a_random_answer() {
    let mut t = table(counting("random", None));
    for _ in 0..60 {
        t.enter("night");
    }
    assert_eq!(t.prompts, []);
    let looks = looks(&t);
    assert_eq!(shown(&looks), [0, 1, 2, 3, 4]);
    assert!(looks.iter().all(|l| l.chosen_by == Chooser::Random));
}

#[test]
fn a_seat_lied_to_never_learns_the_truth() {
    for truth in ["auto", "may-be-false", "arbitrary", "random"] {
        for policy in Policy::ALL {
            let mut t = table(counting(truth, None));
            let me = Subject::Seat(SeatId(0));
            t.set(me, LIED_TO.as_str(), Value::Bool(true));
            let looks = unattended(t, policy, 30);
            assert!(!shown(&looks).contains(&1), "{truth} with {policy:?}");
        }
    }
}

#[test]
fn true_when_allowed_tells_the_truth_wherever_it_may() {
    let policy = Policy::TrueWhenAllowed;
    for truth in ["may-be-false", "arbitrary"] {
        let looks = unattended(malfunctioning(table(counting(truth, None))), policy, 10);
        assert_eq!(shown(&looks), [1], "{truth}");
        assert_eq!(looks[0].chosen_by, Chooser::Policy(policy.name()));
    }
    // Where it has to be false, it still is.
    let looks = unattended(malfunctioning(table(counting("auto", None))), policy, 60);
    assert_eq!(shown(&looks), [0, 2, 3, 4]);
}

#[test]
fn most_misleading_gives_the_number_furthest_from_the_truth() {
    let policy = Policy::MostMisleading;
    let looks = unattended(malfunctioning(table(counting("auto", None))), policy, 10);
    assert_eq!(shown(&looks), [4]);
    assert_eq!(looks[0].truth, Value::Int(1));
    assert_eq!(looks[0].chosen_by, Chooser::Policy(policy.name()));
}

#[test]
fn most_misleading_puts_a_player_or_a_role_on_another_team() {
    let tell = |fact: &str, value| {
        json!({ "tell": { "to": { "of": ["me"] }, "fact": fact, "value": value,
            "truth": "false" } })
    };
    let r = rules(json!({
        "roles": {
            "watcher": role("good", "folk", &["watch"]),
            "villager": role("good", "folk", &[]),
            "wolf": role("evil", "folk", &[]),
        },
        "abilities": [{ "ability": { "id": "watch",
            "trigger": { "phase": { "phase": "night" } },
            "body": [
                tell("who", json!("me")),
                tell("what", json!({ "name": "villager" })),
            ] } }],
    }));
    let t = Table::new(r, &["watcher", "villager", "wolf", "villager"]);
    let looks = unattended(t, Policy::MostMisleading, 10);
    for look in looks {
        let far = [seat(2), name("wolf")];
        assert!(far.contains(&look.shown), "{look:?}");
    }
}

#[test]
fn a_policy_that_doesnt_suit_an_ability_gives_way_to_its_usual_one() {
    let suited = ["true-when-allowed", "random"];
    let rules = counting("may-be-false", Some(&suited));
    let count = constant!("count");
    let with = |policy, own: Option<Policy>| {
        let abilities = own.map(|own| (count.clone(), own)).into_iter().collect();
        let policies = Policies { policy, abilities };
        rules.clone().with_policies(policies).policy_for(&count)
    };
    assert_eq!(with(Policy::MostMisleading, None), Policy::TrueWhenAllowed);
    assert_eq!(with(Policy::Random, None), Policy::Random);
    // The setup's choice for the ability goes over its choice for them all.
    let own = Some(Policy::TrueWhenAllowed);
    assert_eq!(with(Policy::Random, own), Policy::TrueWhenAllowed);
}

#[test]
fn a_policy_list_has_to_name_a_real_ability_and_a_policy() {
    let refused = |policies: serde_json::Value| {
        let def = json!({ "decls": { "policies": policies } });
        let def: RulesDef = serde_json::from_value(def).unwrap();
        let errors = Rules::compile(def).unwrap_err();
        errors.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let missing = refused(json!({ "count": ["random"] }));
    assert_eq!(
        missing,
        ["policies names ability count, which doesn't exist"]
    );
    let empty = refused(json!({ "count": [] }));
    assert!(empty.contains(&"no information policy suits count".to_owned()));
}

#[test]
fn a_policy_reads_as_its_name() {
    for policy in Policy::ALL {
        let written = serde_json::to_value(policy).unwrap();
        assert_eq!(written, json!(policy.name().as_str()));
    }
}

#[test]
fn a_narrator_can_hand_an_abilitys_answers_over_and_take_them_back() {
    let count = constant!("count");
    let mut t = malfunctioning(table(counting("auto", None)));
    t.state
        .deciders
        .insert(count.clone(), Decider::MostMisleading);
    t.enter("night");
    assert_eq!(t.prompts, []);
    assert_eq!(shown(&looks(&t)), [4]);
    assert_eq!(
        looks(&t)[0].chosen_by,
        Chooser::Policy(Policy::MostMisleading.name())
    );
    t.state.deciders.insert(count, Decider::Narrator);
    t.answer([Value::Int(2)]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 1);
    assert_eq!(looks(&t)[1].chosen_by, Chooser::Facilitator);
}

#[test]
fn an_ability_that_isnt_handed_over_still_asks() {
    let mut t = malfunctioning(table(counting("auto", None)));
    t.state.deciders.insert(constant!("other"), Decider::Random);
    t.answer([Value::Int(2)]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 1);
}
