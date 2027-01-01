//! Scripts: what they can work out, what stops them, and what's said when one is wrong
//! ([ADR 0105](../../../../../docs/adr/0105-scripts-calculate.md)).

use proptest::prelude::*;
use serde_json::json;

use crate::id::Name;
use crate::language::check::CheckError;
use crate::language::events::SCRIPT_FAILED;
use crate::language::rules::{Rules, RulesDef};
use crate::language::script::sandbox::FUNCTIONS;
use crate::language::script::{ScriptProblem, Scripts};
use crate::value::Value;
use crate::visibility::Viewer;

use super::{Table, check_declared_visibility, name, role, rules, seat};

fn named(name: &str) -> Name {
    Name::new(name).unwrap()
}

fn list(items: impl IntoIterator<Item = Value>) -> Value {
    Value::List(items.into_iter().collect())
}

/// Runs a script on its own with one input, `given`.
fn run(source: &str, given: &Value) -> Result<Value, ScriptProblem> {
    let sources = [(named("it"), source.to_owned())].into();
    let inputs = [(named("it"), vec![named("given")])].into();
    let scripts = Scripts::new(sources, &inputs).map_err(|errors| errors[0].1.why.clone())?;
    let given = [(named("given"), given.clone())].into();
    let answer = scripts.run(&named("it"), &given);
    assert_eq!(
        answer,
        scripts.run(&named("it"), &given),
        "the same every time"
    );
    answer.map_err(|error| error.why)
}

/// What's wrong with a script when it's read, with its place.
fn wrong(source: &str) -> String {
    let sources = [(named("it"), source.to_owned())].into();
    let inputs = [(named("it"), vec![named("their-votes")])].into();
    Scripts::new(sources, &inputs).unwrap_err()[0].1.to_string()
}

/// A game where a guide tells its holder what a script answers, and another seat watches.
fn guided(source: &str, otherwise: Option<serde_json::Value>) -> Rules {
    let mut script = json!({
        "script": "wisest",
        "with": { "the-living": { "set": { "players": "true" } } },
    });
    if let Some(otherwise) = otherwise {
        script["otherwise"] = otherwise;
    }
    let tell = json!({ "tell": {
        "to": { "of": ["me"] }, "fact": "wisest", "value": { "script": script },
    } });
    let guide =
        json!({ "id": "guide", "trigger": { "phase": { "phase": "night" } }, "body": [tell] });
    rules(json!({
        "roles": { "guide": role("good", "folk", &["guide"]), "folk": role("good", "folk", &[]) },
        "abilities": [{ "ability": guide }],
        "scripts": { "wisest": source },
    }))
}

#[test]
fn an_ability_uses_what_a_script_works_out() {
    let mut t = Table::new(
        guided("the_living[the_living.len() - 1]", None),
        &["guide", "folk", "folk"],
    );
    t.enter("night");
    assert_eq!(t.learned_fact(0, "wisest"), [seat(2)]);
    assert_eq!(t.learned_fact(1, "wisest"), []);
    assert_eq!(t.raised(&SCRIPT_FAILED).len(), 0);
}

#[test]
fn values_come_back_as_they_went() {
    let map = |entries: Vec<(&str, Value)>| {
        let entries = entries.into_iter().map(|(key, value)| (named(key), value));
        Value::Map(entries.collect())
    };
    let given = map(vec![
        ("empty", Value::Unit),
        ("yes", Value::Bool(true)),
        ("many", list([Value::Int(-3), Value::Int(i64::MAX)])),
        ("night-owl", name("night-owl")),
        ("seats", list([seat(4), seat(0)])),
    ]);
    assert_eq!(run("given", &given), Ok(given.clone()));
    assert_eq!(run(r#"given["night-owl"]"#, &given), Ok(name("night-owl")));
    // Seats can be compared, found and handed back.
    let found = "[given.contains(given[1]), given[0] == given[1], given.index_of(given[1])]";
    let seats = list([seat(4), seat(0)]);
    let answer = list([Value::Bool(true), Value::Bool(false), Value::Int(1)]);
    assert_eq!(run(found, &seats), Ok(answer));
    // Anything the game has no value for is refused.
    for not_a_value in ["\"two words\"", "'c'", "0..3", "|x| x", "given.len + 1.5"] {
        assert!(run(not_a_value, &given).is_err(), "{not_a_value}");
    }
    let nested = "let deep = []; for i in 0..20 { deep = [deep]; } deep";
    assert_eq!(run(nested, &given), Err(ScriptProblem::BadAnswer));
}

#[test]
fn a_hostile_script_is_stopped() {
    let problems = [
        ("let n = 0; loop { n += 1; }", ScriptProblem::TooLong),
        ("fn deep(n) { deep(n + 1) } deep(0)", ScriptProblem::TooDeep),
        ("let s = \"x\"; loop { s += s; }", ScriptProblem::TooBig),
        ("let a = []; loop { a.push(1); }", ScriptProblem::TooBig),
        ("let a = [1]; loop { a += a; }", ScriptProblem::TooBig),
        (
            "let a = [1]; loop { a = [a, a, a]; }",
            ScriptProblem::TooBig,
        ),
        ("let a = [1]; a.pad(100000, 1); a", ScriptProblem::TooBig),
        (
            "let m = #{}; for i in 0..5000 { m[`k${i}`] = i; } m",
            ScriptProblem::TooBig,
        ),
        ("[][5]", ScriptProblem::NoSuchItem),
        ("throw \"no\"", ScriptProblem::GaveUp("no".to_owned())),
    ];
    for (source, problem) in problems {
        assert_eq!(run(source, &Value::Unit), Err(problem), "{source}");
    }
    // Numbers that don't fit stop it too, and so does sorting that makes no sense.
    for source in [
        "9223372036854775807 + 1",
        "1 / 0",
        "-9223372036854775807 - 9",
        "let a = []; for i in 0..200 { a.push(i); } a.sort(|x, y| throw 1); a",
    ] {
        assert!(run(source, &Value::Unit).is_err(), "{source}");
    }
    let nonsense = "let a = []; for i in 0..90 { a.push(i); } a.sort(|x, y| 1); a.len()";
    assert_eq!(run(nonsense, &Value::Unit), Ok(Value::Int(90)));
    // Text goes nowhere.
    assert!(run("print(1)", &Value::Unit).is_err());
}

#[test]
fn a_script_cant_reach_anything_outside_the_game() {
    for reach in [
        "sleep(5)",
        "timestamp()",
        "eval(\"1\")",
        "import \"x\" as x;",
        "Fn(\"sleep\").call(5)",
        "[5].for_each(Fn(\"sleep\"))",
        "call(1)",
        "exit(1)",
        "parse_json(\"{}\")",
        "get_fn_metadata_list()",
    ] {
        let sources = [(named("it"), reach.to_owned())].into();
        let read = Scripts::new(sources, &[(named("it"), vec![])].into());
        assert!(read.is_err(), "{reach} was read");
    }
}

#[test]
fn a_mistake_is_explained_where_it_is() {
    insta::assert_snapshot!(
        [
            "let most = 0;\nfor v in their_votes {\n  if v > most { most = v;\n}\nmost",
            "let d = 2;\nif d = 2 { 1 }",
            "their_vote.len()",
            "their_votes.revrse()",
            "fn best(list) { list[0] }\nbset(their_votes)",
            "let a = 1\nlet b = 2;",
            "their_votes.size(",
        ]
        .map(wrong)
        .join("\n"),
        @r"
        line 5, column 5: `}` is missing here
        line 2, column 6: this sets a value; to compare two values, write `==`
        line 1, column 1: nothing here is called `their_vote`; did you mean `their_votes`?
        line 1, column 13: there's no function `revrse` that scripts can use; did you mean `reverse`?
        line 2, column 1: there's no function `bset` that scripts can use; did you mean `set`?
        line 1, column 10: `;` is missing here
        line 1, column 18: `)` is missing here
        "
    );
    let on_a_number = |source: &str| run(source, &Value::Int(1)).unwrap_err().to_string();
    insta::assert_snapshot!(
        ["given.push(2)", "given - \"one\""].map(on_a_number).join("\n"),
        @r"
        `push` can't work with what it's given here
        `-` can't work with what it's given here
        "
    );
}

#[test]
fn a_failure_is_logged_once_where_only_the_narrator_sees_it() {
    let source = "let n = 0;\nloop { n += 1; }";
    for (otherwise, told) in [
        (Some(json!({ "name": "nobody" })), name("nobody")),
        (None, Value::Unit),
    ] {
        let mut t = Table::new(guided(source, otherwise), &["guide", "folk"]);
        t.enter("night");
        assert_eq!(t.learned_fact(0, "wisest"), [told]);
        let logged = t.raised(&SCRIPT_FAILED);
        assert_eq!(logged.len(), 1);
        for viewer in [Viewer::Public, Viewer::Seat(crate::id::SeatId(0))] {
            assert_eq!(logged[0].project(viewer), None, "it could give a role away");
        }
        let said = serde_json::to_value(logged[0]).unwrap()["module"]["data"]["map"].clone();
        let expected = json!({
            "script": { "name": "wisest" }, "line": { "int": 2 }, "why": { "name": "too-long" },
        });
        assert_eq!(said, expected);
        check_declared_visibility(&t);
    }
}

#[test]
fn a_resolution_runs_only_so_many_scripts() {
    let each = json!({ "script": { "script": "one", "with": { "who": "it" } } });
    let sum = json!({ "agg": { "agg": "sum", "set": { "players": "true" }, "per": each } });
    let sum = json!({ "script": { "script": "one", "with": { "who": sum } } });
    let mark = json!({ "set": { "name": "tally", "scope": "game", "value": sum, "add": true } });
    let count = json!({ "id": "count", "trigger": { "phase": { "phase": "night" } }, "body": vec![mark; 40] });
    let rules = rules(json!({
        "roles": { "folk": role("good", "folk", &[]) },
        "abilities": [{ "ability": count }],
        "game-abilities": ["count"],
        "scripts": { "one": "1" },
    }));
    let mut t = Table::new(rules, &["folk"; 10]);
    t.enter("night");
    let failed = t.raised(&SCRIPT_FAILED);
    assert_eq!(failed.len(), 1);
    assert!(
        serde_json::to_string(failed[0])
            .unwrap()
            .contains("too-many")
    );
}

#[test]
fn the_checks_know_every_script_and_its_inputs() {
    let errors = |change: &dyn Fn(&mut RulesDef)| -> Vec<String> {
        let using = |id: &str, with: serde_json::Value| {
            let value = json!({ "script": { "script": "best", "with": with } });
            let set = json!({ "set": { "name": "best", "value": value } });
            let night = json!({ "phase": { "phase": "night" } });
            json!({ "ability": { "id": id, "trigger": night, "body": [set] } })
        };
        let mut def: RulesDef = serde_json::from_value(json!({
            "abilities": [
                using("first", json!({ "bids": { "int": 1 }, "coins": { "int": 2 } })),
                using("second", json!({ "bids": { "int": 3 } })),
            ],
            "scripts": { "best": "bids + 1" },
        }))
        .unwrap();
        change(&mut def);
        let errors = Rules::compile(def).err().unwrap_or_default();
        errors.iter().map(CheckError::to_string).collect()
    };
    assert_eq!(errors(&|_| ()), Vec::<String>::new());
    // The second use doesn't give `coins`.
    let coins = errors(&|def| drop(def.scripts.insert(named("best"), "bids + coins".into())));
    assert_eq!(
        coins,
        ["script best, line 1, column 8: nothing here is called `coins`"]
    );
    let gone = errors(&|def| def.scripts.clear());
    assert_eq!(gone.len(), 2, "{gone:?}");
    let spare = errors(&|def| drop(def.scripts.insert(named("spare"), "1".into())));
    assert_eq!(spare, ["no ability uses script spare"]);
}

fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Unit),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        "[a-z]{1,6}(-[a-z0-9]{1,4})?".prop_map(|it| name(&it)),
        (0_u16..20).prop_map(seat),
    ];
    leaf.prop_recursive(3, 40, 6, |inner| {
        let list = prop::collection::vec(inner.clone(), 0..6).prop_map(Value::List);
        let key = "[a-z]{1,6}".prop_map(|it| named(&it));
        let map = prop::collection::btree_map(key, inner, 0..6).prop_map(Value::Map);
        prop_oneof![list, map]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_value_survives_a_script(value in any_value()) {
        prop_assert_eq!(run("given", &value), Ok(value));
    }

    /// Whatever someone writes, it's read or refused, and stops. Nothing panics.
    #[test]
    fn no_script_takes_the_game_down(
        words in prop::collection::vec(
            prop::sample::select(vec![
                "given", "let", "x", "=", "==", "if", "{", "}", "(", ")", "[", "]", ";", "loop",
                "while", "for", "in", "0..9", "1", "-", "+", "*", "fn", "f", "|x|", ".", "push",
                "sort", "map", "filter", "#{", ":", ",", "\"a\"", "`${", "}`", "return", "break",
                "9223372036854775807", "<<", "%", "**", "!", "splice", "drain", "?.", "??",
            ]),
            1..30,
        ),
        given in any_value(),
    ) {
        let _ = run(&words.join(" "), &given);
    }
}

#[test]
fn the_guide_lists_every_function() {
    let guide = include_str!("../../../../../docs/pack-authors/scripts.md");
    let lists = guide.split("- **Numbers:**").nth(1).unwrap();
    let lists = lists.split("\n\n").next().unwrap();
    let mut listed: Vec<_> = lists.split('`').skip(1).step_by(2).collect();
    listed.sort_unstable();
    let mut known = FUNCTIONS.to_vec();
    known.sort_unstable();
    assert_eq!(listed, known);
}
