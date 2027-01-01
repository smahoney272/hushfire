//! Team missions: who leads, proposing and voting on a team, helping or harming in secret, and
//! tracks. Mostly, who can't see what.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, BatchIndex, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::{Projection, PublicView, SeatView};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::view::{Track, View};
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::day::end_check::{END_CHECK, EndCheck, EndCheckSettings};
use hushfire_stdlib::missions::contributions::{
    CONTRIBUTION_TIMER, CONTRIBUTIONS, CONTRIBUTIONS_FAILED, CONTRIBUTIONS_PASSED, Contributions,
};
use hushfire_stdlib::missions::leader::{LEADER_CHOSEN, LEADER_MODULE, LEADER_TIMER, Leader};
use hushfire_stdlib::missions::proposals::{
    PROPOSAL_TIMER, PROPOSALS, PROPOSALS_FAILED, Proposals, TEAM_APPROVED, TEAM_REJECTED,
};
use hushfire_stdlib::missions::tracks::{TRACKS_COUNTED, TRACKS_MODULE, Tracks};
use hushfire_stdlib::missions::{self, LEADER};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const LEAD: PhaseId = PhaseId(name!("lead"));
const PROPOSE: PhaseId = PhaseId(name!("propose"));
const MISSION: PhaseId = PhaseId(name!("mission"));
const COUNT: PhaseId = PhaseId(name!("count"));

/// Each phase's settings. Anything left out uses these.
#[derive(Debug, Clone)]
struct Rules {
    lead: Json,
    propose: Json,
    mission: Json,
    tracks: Json,
    end: Json,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            lead: json!({ "first": "first-seat" }),
            propose: json!({ "size": 2, "limit": 3 }),
            mission: json!({}),
            tracks: json!({ "tracks": [
                { "track": "passed", "steps": [2],
                  "counts": [{ "module": "contributions", "event": "contributions-passed" }] },
                { "track": "failed", "steps": [2],
                  "counts": [{ "module": "contributions", "event": "contributions-failed" }] },
            ] }),
            end: json!({ "rules": [
                { "wins": "keepers", "when": "track-reaches", "track": "passed", "count": 2 },
                { "wins": "wreckers", "when": "track-reaches", "track": "failed", "count": 2 },
            ] }),
        }
    }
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

fn plan(rules: &Rules) -> PhasePlan {
    let used = |module: ModuleId, settings: &Json| ModuleUse {
        module,
        settings: value(settings),
    };
    let on = |module: ModuleId, name: Name, to: Transition| Exit {
        when: Trigger::Event { module, name },
        to,
    };
    let phase = |id: PhaseId, modules, exits| Phase { id, modules, exits };
    PhasePlan {
        start: LEAD,
        phases: vec![
            phase(
                LEAD,
                vec![used(LEADER_MODULE, &rules.lead)],
                vec![on(LEADER_MODULE, LEADER_CHOSEN, Transition::To(PROPOSE))],
            ),
            phase(
                PROPOSE,
                vec![used(PROPOSALS, &rules.propose)],
                vec![
                    on(PROPOSALS, TEAM_APPROVED, Transition::To(MISSION)),
                    on(PROPOSALS, TEAM_REJECTED, Transition::To(LEAD)),
                    on(PROPOSALS, PROPOSALS_FAILED, Transition::End),
                ],
            ),
            phase(
                MISSION,
                vec![used(CONTRIBUTIONS, &rules.mission)],
                vec![
                    on(CONTRIBUTIONS, CONTRIBUTIONS_PASSED, Transition::To(COUNT)),
                    on(CONTRIBUTIONS, CONTRIBUTIONS_FAILED, Transition::To(COUNT)),
                ],
            ),
            phase(
                COUNT,
                vec![
                    used(TRACKS_MODULE, &rules.tracks),
                    used(END_CHECK, &rules.end),
                ],
                vec![
                    on(END_CHECK, name!("team-won"), Transition::End),
                    on(END_CHECK, name!("game-continues"), Transition::To(LEAD)),
                ],
            ),
        ],
    }
}

fn game(rules: &Rules, seats: u16) -> Game {
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Leader),
        Box::new(Proposals::default()),
        Box::new(Contributions),
        Box::new(Tracks::default()),
        Box::new(EndCheck::default()),
    ];
    let plan = plan(rules);
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    assert_eq!(missions::problems(&plan, &all), []);
    Game::new(plan, modules, seats).unwrap()
}

/// A game that's started, where the last two seats are wreckers.
fn started(game: &Game, seats: u16) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    for seat in 0..seats {
        let team = if seat + 2 >= seats {
            "wreckers"
        } else {
            "keepers"
        };
        a.submit(edit(Edit::Truth {
            subject: Subject::Seat(SeatId(seat)),
            fact: Fact(name!("team")),
            value: word(team),
        }))
        .unwrap();
    }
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

fn word(word: &str) -> Value {
    Value::Name(Name::new(word).unwrap())
}

fn seats(list: &[u16]) -> Value {
    Value::List(list.iter().map(|s| Value::Seat(SeatId(*s))).collect())
}

fn by(actor: Actor, module: ModuleId, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module,
        action: Name::new(action).unwrap(),
        args,
    })
}

fn seat(n: u16) -> Actor {
    Actor::Seat(SeatId(n))
}

fn propose(a: &mut Authority<'_>, team: &[u16]) {
    let leader = leader(a);
    a.submit(by(seat(leader), PROPOSALS, "propose", seats(team)))
        .unwrap();
}

/// These seats vote yes and everyone else no, in table order.
fn vote(a: &mut Authority<'_>, yes: &[u16], players: u16) {
    for n in 0..players {
        let vote = if yes.contains(&n) { "yes" } else { "no" };
        a.submit(by(seat(n), PROPOSALS, "vote", word(vote)))
            .unwrap();
    }
}

fn contribute(a: &mut Authority<'_>, n: u16, what: &str) {
    a.submit(by(seat(n), CONTRIBUTIONS, "contribute", word(what)))
        .unwrap();
}

fn refused(a: &mut Authority<'_>, input: Input) -> String {
    a.submit(input).unwrap_err().reason().to_string()
}

fn leader(a: &Authority<'_>) -> u16 {
    let leader = a.state().truth.get(Subject::Game, &LEADER).unwrap();
    leader.as_seat().unwrap().0
}

fn phase<'a>(a: &'a Authority<'_>) -> Option<&'a str> {
    a.state().phase.current().map(PhaseId::as_str)
}

fn prompts(a: &Authority<'_>, n: u16) -> Vec<Prompt> {
    a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts
}

fn viewers(players: u16) -> Vec<Viewer> {
    let seats = (0..players).map(|n| Viewer::Seat(SeatId(n)));
    seats.chain([Viewer::Public]).collect()
}

fn keys(a: &Authority<'_>, viewer: Viewer) -> Vec<String> {
    a.story(viewer).iter().map(|l| l.text.key.clone()).collect()
}

/// Runs `act`, and checks that it changed nothing anyone but `seat` is shown or sent.
fn seen_only_by(a: &mut Authority<'_>, n: u16, act: impl FnOnce(&mut Authority<'_>)) {
    let others: Vec<Viewer> = viewers(5)
        .into_iter()
        .filter(|v| *v != Viewer::Seat(SeatId(n)))
        .collect();
    let shown = |a: &Authority<'_>, v: Viewer| -> (View, Vec<String>, Projection) {
        (a.view(v), keys(a, v), a.project(v))
    };
    let before: Vec<_> = others.iter().map(|v| shown(a, *v)).collect();
    act(a);
    for (viewer, before) in others.iter().zip(before) {
        assert_eq!(shown(a, *viewer), before, "{viewer:?} was shown something");
    }
}

/// The data of every event called `name` that `viewer` may see.
fn all(a: &Authority<'_>, viewer: Viewer, name: &str) -> Vec<Value> {
    let named = |n: &Name| n.as_str() == name;
    match a.project(viewer) {
        Projection::Truth(truth) => truth
            .batches
            .iter()
            .flat_map(|b| &b.outcomes)
            .filter_map(|e| match e {
                Event::Module { name: n, data, .. } if named(n) => Some(data.clone()),
                _ => None,
            })
            .collect(),
        Projection::Seat(SeatView { events, .. })
        | Projection::Public(PublicView { events, .. }) => events
            .into_iter()
            .filter_map(|e| match e {
                PlayerEvent::Module { name: n, data, .. } if named(&n) => Some(data),
                _ => None,
            })
            .collect(),
    }
}

fn last(a: &Authority<'_>, viewer: Viewer, name: &str) -> Value {
    all(a, viewer, name).pop().unwrap()
}

fn get(data: &Value, key: &str) -> Option<Value> {
    data.get(&Name::new(key).unwrap()).cloned()
}

// Who leads -----------------------------------------------------------------------------------

#[test]
fn the_lead_goes_round_past_the_dead_and_those_who_left() {
    let game = game(
        &Rules {
            propose: json!({ "size": 2 }),
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    let turned_down = |a: &mut Authority<'_>| {
        let leader = leader(a);
        a.submit(by(seat(leader), PROPOSALS, "propose", seats(&[0, 4])))
            .unwrap();
        a.submit(by(Actor::Facilitator, PROPOSALS, "close", Value::Unit))
            .unwrap();
    };
    assert_eq!(leader(&a), 0);
    turned_down(&mut a);
    assert_eq!(leader(&a), 1);
    dies(&mut a, 2);
    turned_down(&mut a);
    assert_eq!(leader(&a), 3, "the dead don't lead");
    a.submit(edit(Edit::Leave { seat: SeatId(3) })).unwrap();
    // The leader has gone, so the Narrator is asked for the team.
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let prompt = narrator
        .prompts
        .iter()
        .find(|p| p.label.as_str() == "propose-team");
    let team = PromptAnswer {
        prompt: prompt.unwrap().id.clone(),
        for_seat: None,
        answer: Answer::Seats(vec![SeatId(0), SeatId(4)]),
    };
    a.answer(Viewer::Truth, &team).unwrap();
    a.submit(by(Actor::Facilitator, PROPOSALS, "close", Value::Unit))
        .unwrap();
    assert_eq!(leader(&a), 4, "it carries on after someone who left");
    turned_down(&mut a);
    assert_eq!(leader(&a), 0, "and comes round again");
    let badges = a.view(Viewer::Public).table.seats;
    let leads: Vec<u16> = badges
        .iter()
        .filter(|s| s.badges.iter().any(|b| b.key == "leads"))
        .map(|s| s.seat.0)
        .collect();
    assert_eq!(leads, [0], "the table shows who leads");
}

#[test]
fn a_leader_can_pick_the_next_and_then_the_round_carries_on() {
    // The leader picks each time, so the round is never moved on by a pick.
    let lead = json!({ "first": "first-seat", "next": "leader-chooses", "seconds": 30 });
    let game = game(
        &Rules {
            lead,
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    propose(&mut a, &[0, 1]);
    vote(&mut a, &[], 5);
    assert_eq!(phase(&a), Some("lead"));
    assert_eq!(prompts(&a, 0)[0].label.as_str(), "choose-leader");
    assert_eq!(prompts(&a, 1), []);
    let pick = |n, target: u16| {
        by(
            seat(n),
            LEADER_MODULE,
            "choose",
            Value::Seat(SeatId(target)),
        )
    };
    assert_eq!(refused(&mut a, pick(1, 2)), "not-allowed");
    assert_eq!(refused(&mut a, pick(0, 0)), "bad-target");
    a.submit(pick(0, 3)).unwrap();
    assert_eq!((leader(&a), phase(&a)), (3, Some("propose")));

    // Nobody picks in time, so someone else is picked.
    propose(&mut a, &[0, 1]);
    vote(&mut a, &[], 5);
    a.submit(Input::TimerFired {
        deadline: LEADER_TIMER,
    })
    .unwrap();
    assert_ne!(leader(&a), 3);
    assert_eq!(phase(&a), Some("propose"));
}

// Proposals -----------------------------------------------------------------------------------

#[test]
fn only_the_leader_proposes_and_only_a_team_of_the_right_size() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    let prompt = &prompts(&a, 0)[0];
    assert!(
        matches!(&prompt.kind, PromptKind::ChooseSeats { choices, least: 2, most: 2 } if choices.len() == 5)
    );
    assert_eq!(prompts(&a, 1), [], "nobody else is asked");
    let team = |by_seat, team| by(seat(by_seat), PROPOSALS, "propose", team);
    assert_eq!(refused(&mut a, team(1, seats(&[0, 1]))), "not-allowed");
    for bad in [
        seats(&[0]),
        seats(&[0, 0]),
        seats(&[0, 1, 2]),
        seats(&[0, 9]),
        Value::Unit,
    ] {
        assert_eq!(refused(&mut a, team(0, bad)), "bad-target");
    }
    let vote = by(seat(0), PROPOSALS, "vote", word("yes"));
    assert_eq!(refused(&mut a, vote), "not-now");
    propose(&mut a, &[4, 1]);
    assert_eq!(
        get(&last(&a, Viewer::Public, "team-proposed"), "team"),
        Some(seats(&[1, 4])),
        "in table order"
    );
    assert_eq!(refused(&mut a, team(0, seats(&[0, 1]))), "not-now");
}

#[test]
fn nobody_learns_a_vote_or_that_it_was_cast_until_every_vote_is_in() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    propose(&mut a, &[0, 1]);
    let votes = |n, v| by(seat(n), PROPOSALS, "vote", word(v));
    for n in 0..4 {
        seen_only_by(&mut a, n, |a| {
            a.submit(votes(n, "no")).unwrap();
            a.submit(votes(n, "yes")).unwrap();
        });
        assert_eq!(prompts(&a, n)[0].current, Some(Answer::YesNo(true)));
    }
    assert_eq!(check::problems(&a), Vec::<String>::new());
    a.submit(votes(4, "no")).unwrap();
    for viewer in viewers(5) {
        let closed = last(&a, viewer, "team-vote-closed");
        assert_eq!(get(&closed, "for"), Some(seats(&[0, 1, 2, 3])));
        assert_eq!(get(&closed, "against"), Some(seats(&[4])));
    }
    assert_eq!(phase(&a), Some("mission"));
}

#[test]
fn secret_ballots_are_never_shown_to_anyone_else() {
    let propose_rules = json!({ "size": 2, "ballots": "secret" });
    let game = game(
        &Rules {
            propose: propose_rules,
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    propose(&mut a, &[0, 1]);
    vote(&mut a, &[0, 1, 2], 5);
    for viewer in viewers(5) {
        let closed = last(&a, viewer, "team-vote-closed");
        assert_eq!(get(&closed, "yes"), Some(Value::Int(3)));
        assert_eq!((get(&closed, "for"), get(&closed, "against")), (None, None));
        for vote in all(&a, viewer, "team-vote") {
            let own = get(&vote, "seat")
                .and_then(|s| s.as_seat())
                .map(Viewer::Seat);
            assert_eq!(own, Some(viewer));
        }
    }
}

#[test]
fn a_tie_turns_a_team_down_unless_half_is_enough() {
    for (needed, then) in [("more-than-half", "propose"), ("at-least-half", "mission")] {
        let propose_rules = json!({ "size": 2, "needed": needed });
        let game = game(
            &Rules {
                propose: propose_rules,
                ..Rules::default()
            },
            6,
        );
        let mut a = started(&game, 6);
        propose(&mut a, &[0, 1]);
        vote(&mut a, &[0, 1, 2], 6);
        assert_eq!(phase(&a), Some(then), "{needed}");
    }
}

#[test]
fn too_many_teams_turned_down_in_a_row_fail_and_an_approved_one_starts_the_count_again() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    let down = |a: &mut Authority<'_>| {
        propose(a, &[0, 1]);
        vote(a, &[], 5);
    };
    down(&mut a);
    down(&mut a);
    let rejected = last(&a, Viewer::Public, "team-rejected");
    assert_eq!(get(&rejected, "rejections"), Some(Value::Int(2)));
    propose(&mut a, &[0, 1]);
    vote(&mut a, &[0, 1, 2], 5);
    contribute(&mut a, 0, "help");
    contribute(&mut a, 1, "help");
    down(&mut a);
    down(&mut a);
    assert_eq!(all(&a, Viewer::Public, "proposals-failed"), []);
    down(&mut a);
    let failed = last(&a, Viewer::Public, "proposals-failed");
    assert_eq!(get(&failed, "rejections"), Some(Value::Int(3)));
    assert_eq!(get(&failed, "round"), Some(Value::Int(2)));
    assert_eq!(a.state().phase, PhaseStatus::Ended);
}

#[test]
fn the_last_team_can_go_without_a_vote() {
    let propose_rules = json!({ "size": 2, "limit": 2, "at-limit": "approve" });
    let game = game(
        &Rules {
            propose: propose_rules,
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    propose(&mut a, &[0, 1]);
    vote(&mut a, &[], 5);
    propose(&mut a, &[2, 3]);
    assert_eq!(phase(&a), Some("mission"));
    assert_eq!(all(&a, Viewer::Public, "team-vote-closed").len(), 1);
}

#[test]
fn the_last_team_and_its_leader_can_have_to_sit_out() {
    let propose_rules =
        json!({ "size": 1, "leader-joins": false, "sits-out": "last-team-and-leader" });
    let game = game(
        &Rules {
            propose: propose_rules,
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    let can = |a: &Authority<'_>| get(&last(a, Viewer::Public, "proposal-opened"), "choices");
    assert_eq!(can(&a), Some(seats(&[1, 2, 3, 4])), "not the leader");
    propose(&mut a, &[3]);
    vote(&mut a, &[0, 1, 2], 5);
    contribute(&mut a, 3, "help");
    assert_eq!(leader(&a), 1);
    assert_eq!(can(&a), Some(seats(&[2, 4])));
    // Everyone who could be picked died, so anyone else can be.
    dies(&mut a, 2);
    dies(&mut a, 4);
    propose(&mut a, &[0]);
    a.submit(by(Actor::Facilitator, PROPOSALS, "close", Value::Unit))
        .unwrap();
    assert_eq!(leader(&a), 3);
    assert_eq!(
        can(&a),
        Some(seats(&[1])),
        "the last one approved still counts"
    );
}

#[test]
fn when_time_runs_out_a_team_is_picked_and_the_vote_is_counted_as_it_stands() {
    let propose_rules = json!({ "size": 2, "seconds": 30 });
    let game = game(
        &Rules {
            propose: propose_rules,
            ..Rules::default()
        },
        5,
    );
    let mut a = started(&game, 5);
    let time_up = Input::TimerFired {
        deadline: PROPOSAL_TIMER,
    };
    assert_eq!(prompts(&a, 0)[0].deadline, Some(PROPOSAL_TIMER));
    a.submit(time_up.clone()).unwrap();
    let team = get(&last(&a, Viewer::Public, "team-proposed"), "team").unwrap();
    assert_eq!(team.as_list().unwrap().len(), 2);
    a.submit(by(seat(3), PROPOSALS, "vote", word("yes")))
        .unwrap();
    a.submit(time_up).unwrap();
    let closed = last(&a, Viewer::Public, "team-vote-closed");
    assert_eq!(get(&closed, "passed"), Some(Value::Bool(false)));
    assert_eq!(get(&closed, "for"), Some(seats(&[3])));
}

#[test]
fn someone_who_died_or_left_cant_be_proposed() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    dies(&mut a, 2);
    a.submit(edit(Edit::Leave { seat: SeatId(3) })).unwrap();
    let kind = &prompts(&a, 0)[0].kind;
    assert!(
        matches!(kind, PromptKind::ChooseSeats { choices, .. } if *choices == [0, 1, 4].map(SeatId)),
        "{kind:?}"
    );
    for gone in [2, 3] {
        let team = by(seat(0), PROPOSALS, "propose", seats(&[0, gone]));
        assert_eq!(refused(&mut a, team), "bad-target");
    }
}

#[test]
fn a_vote_doesnt_wait_for_someone_who_died() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    propose(&mut a, &[0, 1]);
    for n in 0..4 {
        a.submit(by(seat(n), PROPOSALS, "vote", word("yes")))
            .unwrap();
    }
    assert_eq!(phase(&a), Some("propose"));
    dies(&mut a, 4);
    assert_eq!(phase(&a), Some("mission"));
}

// Contributions -------------------------------------------------------------------------------

/// A game at its first mission, with this team.
fn at_mission<'g>(game: &'g Game, team: &[u16]) -> Authority<'g> {
    let mut a = started(game, 5);
    propose(&mut a, team);
    vote(&mut a, &[0, 1, 2, 3, 4], 5);
    assert_eq!(phase(&a), Some("mission"));
    a
}

#[test]
fn only_the_totals_are_told_and_nobody_learns_who_harmed() {
    let game = game(&Rules::default(), 5);
    let mut a = at_mission(&game, &[1, 4]);
    assert_eq!(prompts(&a, 0), [], "only the team is asked");
    seen_only_by(&mut a, 4, |a| {
        contribute(a, 4, "help");
        contribute(a, 4, "harm");
    });
    assert_eq!(
        prompts(&a, 4)[0].current,
        Some(Answer::Options(vec![name!("harm")]))
    );
    contribute(&mut a, 1, "help");
    for viewer in viewers(5) {
        let failed = last(&a, viewer, "contributions-failed");
        let keys: Vec<String> = failed
            .as_map()
            .unwrap()
            .keys()
            .map(Name::to_string)
            .collect();
        assert_eq!(keys, ["harms", "helps", "round"], "{viewer:?}");
        assert_eq!(get(&failed, "harms"), Some(Value::Int(1)));
        assert_eq!(all(&a, viewer, "contributions-counted"), []);
        for chose in all(&a, viewer, "contributed") {
            let own = get(&chose, "seat")
                .and_then(|s| s.as_seat())
                .map(Viewer::Seat);
            assert_eq!(own, Some(viewer));
        }
    }
    let counted = last(&a, Viewer::Truth, "contributions-counted");
    assert_eq!(get(&counted, "harmed-by"), Some(seats(&[4])));
}

#[test]
fn a_team_doesnt_wait_for_someone_who_died() {
    let game = game(&Rules::default(), 5);
    let mut a = at_mission(&game, &[0, 1]);
    contribute(&mut a, 0, "help");
    assert_eq!(phase(&a), Some("mission"));
    dies(&mut a, 1);
    assert_eq!(all(&a, Viewer::Public, "contributions-passed").len(), 1);

    // Someone still in play but dead isn't asked, and the rest of the team still is.
    let mut a = at_mission(&game, &[0, 1]);
    dies(&mut a, 1);
    assert_eq!(prompts(&a, 1), []);
    assert_eq!(prompts(&a, 0).len(), 1);
}

#[test]
fn whoever_harms_the_table_is_shown_the_same() {
    // Two games that differ only in which of the two harmed.
    let game = game(&Rules::default(), 5);
    let [mut one, mut other] = [(); 2].map(|()| at_mission(&game, &[1, 4]));
    contribute(&mut one, 1, "harm");
    contribute(&mut one, 4, "help");
    contribute(&mut other, 1, "help");
    contribute(&mut other, 4, "harm");
    for viewer in [0, 2, 3].map(|n| Viewer::Seat(SeatId(n))) {
        assert_eq!(one.project(viewer), other.project(viewer));
        assert_eq!(one.view(viewer), other.view(viewer));
    }
    assert_eq!(one.project(Viewer::Public), other.project(Viewer::Public));
}

#[test]
fn a_team_that_cant_harm_isnt_offered_it_and_only_they_know() {
    let mission = json!({ "may-harm": ["wreckers"] });
    let game = game(
        &Rules {
            mission,
            ..Rules::default()
        },
        5,
    );
    let mut a = at_mission(&game, &[1, 4]);
    let offered = |a: &Authority<'_>, n| match &prompts(a, n)[0].kind {
        PromptKind::ChooseOptions { choices, .. } => choices.len(),
        other => panic!("{other:?}"),
    };
    assert_eq!((offered(&a, 1), offered(&a, 4)), (1, 2));
    let harm = by(seat(1), CONTRIBUTIONS, "contribute", word("harm"));
    assert_eq!(refused(&mut a, harm), "bad-answer");
    assert_eq!(
        all(&a, Viewer::Seat(SeatId(1)), "contribution-offered").len(),
        1
    );
    assert_eq!(all(&a, Viewer::Seat(SeatId(0)), "contribution-offered"), []);
    assert_eq!(all(&a, Viewer::Public, "contribution-offered"), []);
}

#[test]
fn a_round_can_need_more_than_one_to_harm_it_and_say_only_how_it_went() {
    let mission = json!({
        "needed": [{ "players": 5, "rounds": [2, 1] }], "reveal": "result", "seconds": 20,
    });
    let game = game(
        &Rules {
            mission,
            ..Rules::default()
        },
        5,
    );
    let mut a = at_mission(&game, &[3, 4]);
    contribute(&mut a, 4, "harm");
    // Seat 3 never answers, which counts as helping.
    a.submit(Input::TimerFired {
        deadline: CONTRIBUTION_TIMER,
    })
    .unwrap();
    let passed = last(&a, Viewer::Public, "contributions-passed");
    assert_eq!(
        passed.as_map().unwrap().len(),
        1,
        "only the round: {passed:?}"
    );
    propose(&mut a, &[3, 4]);
    vote(&mut a, &[0, 1, 2], 5);
    contribute(&mut a, 3, "help");
    contribute(&mut a, 4, "harm");
    assert_eq!(all(&a, Viewer::Public, "contributions-failed").len(), 1);
}

#[test]
fn who_harmed_is_revealed_only_once_the_game_is_over() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    for harms in ["harm", "help", "harm"] {
        propose(&mut a, &[0, 4]);
        vote(&mut a, &[0, 1, 2], 5);
        contribute(&mut a, 0, "help");
        contribute(&mut a, 4, harms);
        if a.state().phase != PhaseStatus::Ended {
            assert_eq!(a.view(Viewer::Public).reveal, None);
        }
    }
    assert_eq!(a.state().phase, PhaseStatus::Ended);
    if a.view(Viewer::Public).reveal.is_none() {
        a.submit(Input::Reveal {
            by: Actor::Facilitator,
        })
        .unwrap();
    }
    for viewer in check::viewers(&a) {
        let reveal = a.view(viewer).reveal.unwrap();
        for seat in reveal.seats {
            let did: Vec<_> = seat
                .did
                .iter()
                .map(|d| (d.when.number, d.what.key.as_str()))
                .collect();
            let harmed = "harmed-in-secret";
            let should = [(Some(1), harmed), (Some(3), harmed)];
            assert_eq!(
                did,
                if seat.seat == SeatId(4) {
                    &should[..]
                } else {
                    &[]
                }
            );
        }
    }
}

// Tracks --------------------------------------------------------------------------------------

#[test]
fn a_team_wins_when_its_track_gets_there() {
    let game = game(&Rules::default(), 5);
    let mut a = started(&game, 5);
    let drawn = |a: &Authority<'_>| -> Vec<(String, u32, Vec<u32>)> {
        let tracks = a.view(Viewer::Public).table.tracks;
        for seat in 0..5 {
            assert_eq!(a.view(Viewer::Seat(SeatId(seat))).table.tracks, tracks);
        }
        let drawn = |t: Track| (t.name.to_string(), t.at, t.steps);
        tracks.into_iter().map(drawn).collect()
    };
    let stand = |passed, failed| {
        let track = |name: &str, at| (name.to_owned(), at, vec![2]);
        vec![track("passed", passed), track("failed", failed)]
    };
    assert_eq!(drawn(&a), stand(0, 0), "drawn before anything is counted");
    for (round, harms) in ["help", "harm", "harm"].into_iter().enumerate() {
        assert_eq!(all(&a, Viewer::Public, "team-won"), [], "round {round}");
        propose(&mut a, &[0, 4]);
        vote(&mut a, &[0, 1, 2], 5);
        contribute(&mut a, 0, "help");
        contribute(&mut a, 4, harms);
    }
    let won = last(&a, Viewer::Public, "team-won");
    assert_eq!(get(&won, "team"), Some(word("wreckers")));
    assert_eq!(a.state().phase, PhaseStatus::Ended);
    assert_eq!(drawn(&a), stand(1, 2));
    let moved = last(&a, Viewer::Public, "track-moved");
    assert_eq!(
        (get(&moved, "track"), get(&moved, "at"), get(&moved, "end")),
        (
            Some(word("failed")),
            Some(Value::Int(2)),
            Some(Value::Int(2))
        )
    );
}

#[test]
fn a_track_can_go_back_to_nothing_and_forgets_what_was_undone() {
    let tracks = json!({ "tracks": [{
        "track": "unrest",
        "counts": [{ "module": "proposals", "event": "team-rejected" }],
        "resets": [{ "module": "contributions", "event": "contributions-failed" }],
    }] });
    let rules = Rules {
        tracks,
        end: json!({ "rules": [] }),
        ..Rules::default()
    };
    let game = game(&rules, 5);
    let mut a = started(&game, 5);
    let round = |a: &mut Authority<'_>, last: &str| {
        propose(a, &[0, 1]);
        vote(a, &[], 5);
        propose(a, &[0, 1]);
        vote(a, &[0, 1, 2], 5);
        contribute(a, 0, "help");
        contribute(a, 1, last);
    };
    let unrest = |a: &Authority<'_>| {
        let tracks = a.state().truth.get(Subject::Game, &missions::TRACKS);
        get(tracks.unwrap(), "unrest")
    };
    round(&mut a, "help");
    assert_eq!(unrest(&a), Some(Value::Int(1)));
    let before = BatchIndex(u64::try_from(a.log().batches().len()).unwrap());
    round(&mut a, "harm");
    assert_eq!(unrest(&a), Some(Value::Int(0)));
    a.submit(Input::Rewind {
        by: Actor::Facilitator,
        to: before,
    })
    .unwrap();
    assert_eq!(unrest(&a), Some(Value::Int(1)), "as it was");
    round(&mut a, "help");
    assert_eq!(unrest(&a), Some(Value::Int(2)));
}

#[test]
fn a_plan_that_waits_for_a_track_nothing_moves_is_wrong() {
    let modules: [&dyn Module; 5] = [
        &Leader,
        &Proposals::default(),
        &Contributions,
        &Tracks::default(),
        &EndCheck::default(),
    ];
    let problems = |rules: Rules| -> Vec<String> {
        let found = missions::problems(&plan(&rules), &modules);
        found.iter().map(ToString::to_string).collect()
    };
    assert_eq!(problems(Rules::default()), Vec::<String>::new());
    let end = json!({ "rules": [
        { "wins": "keepers", "when": "track-reaches", "track": "past", "count": 2 },
    ] });
    assert_eq!(
        problems(Rules {
            end,
            ..Rules::default()
        }),
        ["end-check's settings in phase count are wrong: nothing counts track past"]
    );
    let tracks = json!({ "tracks": [
        { "track": "passed", "counts": [{ "module": "contributions", "event": "past" }] },
        { "track": "failed", "counts": [{ "module": "contributions", "event": "contributions-failed" }] },
    ] });
    assert_eq!(
        problems(Rules {
            tracks,
            ..Rules::default()
        }),
        [
            "tracks's settings in phase count are wrong: track passed waits for contributions's past, \
          which it doesn't publish"
        ]
    );
}

// Settings and games without a Narrator -------------------------------------------------------

#[test]
fn settings_with_a_mistake_are_refused_in_words() {
    let wrong = |module: &dyn Module, settings: Json| {
        module.check_settings(&LEAD, &value(&settings)).unwrap_err()
    };
    assert_eq!(wrong(&Proposals::default(), json!({})), "size must be set");
    assert_eq!(
        wrong(
            &Proposals::default(),
            json!({ "size": 2, "at-limit": "approve" })
        ),
        "at-limit needs limit to be set too"
    );
    assert_eq!(
        wrong(&Leader, json!({ "seconds": 20 })),
        "seconds needs next to be set too"
    );
    assert_eq!(
        wrong(&Contributions, json!({ "may-harm": "wreckers" })),
        "may-harm must be a list of teams"
    );
    let same = json!({ "track": "a", "counts": [{ "module": "m", "event": "e" }] });
    assert_eq!(
        wrong(&Tracks::default(), json!({ "tracks": [same, same] })),
        "track must be a different name for each track"
    );
    let rule = |rule: Json| EndCheckSettings::parse(&value(&json!({ "rules": [rule] })));
    let track = rule(json!({ "wins": "a", "when": "track-reaches", "track": "b", "count": 1 }));
    assert!(track.is_ok());
    assert!(rule(json!({ "wins": "a", "when": "track-reaches", "count": 1 })).is_err());
    assert!(rule(json!({ "wins": "a", "when": "only-left", "track": "b" })).is_err());
}

#[test]
fn each_module_says_how_it_ends_without_a_narrator() {
    let ends = |module: &dyn Module, settings: Json| match module.unattended(&value(&settings)) {
        Unattended::Ends(events) => events.iter().map(Name::to_string).collect(),
        _ => Vec::new(),
    };
    assert_eq!(ends(&Leader, json!({})), ["leader-chosen"]);
    let waits: [String; 0] = [];
    assert_eq!(ends(&Leader, json!({ "next": "leader-chooses" })), waits);
    assert_eq!(ends(&Proposals::default(), json!({ "size": 2 })), waits);
    assert_eq!(
        ends(
            &Proposals::default(),
            json!({ "size": 2, "seconds": 30, "limit": 3 })
        ),
        ["team-approved", "team-rejected", "proposals-failed"]
    );
    assert_eq!(
        ends(
            &Proposals::default(),
            json!({ "size": 2, "seconds": 30, "limit": 1, "at-limit": "approve" })
        ),
        ["team-approved"]
    );
    assert_eq!(
        ends(&Contributions, json!({ "seconds": 30 })),
        ["contributions-passed", "contributions-failed"]
    );
    assert_eq!(
        ends(&Tracks::default(), json!({})),
        [TRACKS_COUNTED.as_str()]
    );
}

// Whole games ---------------------------------------------------------------------------------

/// What a pack would word.
const PACK_WORDING: &str = "
team-keepers = The keepers
team-wreckers = The wreckers
track-passed = Missions passed
track-failed = Missions failed
";

/// Every way of playing that changes what's asked or shown.
fn rules() -> impl Strategy<Value = Rules> {
    (
        0..3_usize,
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        0..3_usize,
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(next, joins, half, secret, out, approve, limited, result)| {
                let next = ["next-seat", "stays", "leader-chooses"][next];
                let out = ["nobody", "last-team", "last-team-and-leader"][out];
                let mut mission = json!({ "seconds": 30 });
                if limited {
                    mission["may-harm"] = json!(["wreckers"]);
                }
                if result {
                    mission["reveal"] = json!("result");
                }
                let seconds = if next == "leader-chooses" {
                    json!(30)
                } else {
                    Json::Null
                };
                Rules {
                    lead: json!({ "next": next, "seconds": seconds }),
                    propose: json!({
                        "size": [{ "players": 5, "rounds": [2, 3, 1] }],
                        "leader-joins": joins,
                        "needed": if half { "at-least-half" } else { "more-than-half" },
                        "ballots": if secret { "secret" } else { "open" },
                        "sits-out": out,
                        "limit": 3,
                        "at-limit": if approve { "approve" } else { "fail" },
                        "seconds": 30,
                    }),
                    mission,
                    ..Rules::default()
                }
            },
        )
}

/// Plays the game by picking among every answer anyone could give, with a timer now and then.
fn step(a: &mut Authority<'_>, pick: usize) -> bool {
    if pick.is_multiple_of(7)
        && let Some(deadline) = a.state().deadlines.keys().next().cloned()
    {
        a.submit(Input::TimerFired { deadline }).unwrap();
        return true;
    }
    let mut open: Vec<(Viewer, PromptAnswer)> = check::open_answers(a);
    open.retain(|(_, answer)| !answer.prompt.0.starts_with("declare-"));
    let Some(at) = pick.checked_rem(open.len()) else {
        return false;
    };
    let (by, answer) = open.swap_remove(at);
    a.answer(by, &answer).unwrap();
    true
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// However it's played, every prompt can be answered, everything shown is worded, nobody is
    /// shown another's vote or contribution, and the log replays and runs again the same.
    #[test]
    fn games_hold_together_however_they_are_played(
        rules in rules(),
        seed: u64,
        picks in prop::collection::vec(any::<usize>(), 1..90),
    ) {
        let game = game(&rules, 6);
        let words = check::messages(&[PACK_WORDING, ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        for pick in picks {
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            for viewer in check::viewers(&a) {
                for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            if !step(&mut a, pick) {
                break;
            }
        }
        for viewer in viewers(6) {
            for name in ["team-vote", "contributed"] {
                for private in all(&a, viewer, name) {
                    let whose = get(&private, "seat").and_then(|s| s.as_seat());
                    prop_assert_eq!(whose.map(Viewer::Seat), Some(viewer));
                }
            }
            prop_assert_eq!(all(&a, viewer, "contributions-counted"), Vec::<Value>::new());
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }

    /// A death nobody was told of changes nothing that anyone is shown (ADR 0040).
    #[test]
    fn a_death_nobody_was_told_of_changes_nothing(
        rules in rules(),
        seed: u64,
        hidden in 0..6_u16,
        picks in prop::collection::vec(any::<usize>(), 1..50),
    ) {
        let game = game(&rules, 6);
        let [mut living, mut dead] = ["unrelated", "alive"].map(|fact| {
            let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
            a.submit(Input::Start).unwrap();
            a.submit(edit(Edit::Truth {
                subject: Subject::Seat(SeatId(hidden)),
                fact: Fact(Name::new(fact).unwrap()),
                value: Value::Bool(false),
            })).unwrap();
            a
        });
        for pick in picks {
            prop_assert_eq!(step(&mut living, pick), step(&mut dead, pick));
            // The end of the game shows everyone how it really went, hidden deaths included.
            if living.state().phase == PhaseStatus::Ended {
                break;
            }
            for viewer in viewers(6) {
                prop_assert_eq!(living.project(viewer), dead.project(viewer));
                prop_assert_eq!(living.view(viewer), dead.view(viewer));
            }
        }
    }
}
