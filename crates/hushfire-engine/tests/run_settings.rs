//! What can change about how a game is run while it's played: its timers
//! ([ADR 0073](../../../docs/adr/0073-changing-timers.md)), longer for a player to answer
//! ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)), and who decides what abilities tell players
//! ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::deciding::{Decider, Decision};
use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, DeadlineId, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::timing::{
    Adjustable, LONGEST, Layer, MOST_EXTRA, PhaseTiming, SECONDS, TimeUp, Timing, longer,
    with_limit,
};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;

const TALK: PhaseId = PhaseId(name!("talk"));
const ANSWER: PhaseId = PhaseId(name!("answer"));
const NARRATOR: Actor = Actor::Facilitator;
const ANA: SeatId = SeatId(0);
const BO: SeatId = SeatId(1);

/// Sets a deadline as long as its settings say when its phase starts.
#[derive(Debug)]
struct Clock {
    id: ModuleId,
    /// Whether it's players' answers it times.
    answers: bool,
}

impl Module for Clock {
    fn id(&self) -> ModuleId {
        self.id.clone()
    }

    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        let seconds = ctx.settings.get(&SECONDS).and_then(Value::as_int);
        let set = |seconds| Event::Deadline {
            module: self.id.clone(),
            deadline: DeadlineId(self.id.0.clone()),
            change: DeadlineChange::Set { seconds },
        };
        let seconds = seconds.and_then(|s| u32::try_from(s).ok());
        seconds.map(set).into_iter().collect()
    }

    fn waits_for_answers(&self) -> bool {
        self.answers
    }
}

fn clock(id: Name, answers: bool) -> Box<dyn Module> {
    let id = ModuleId(id);
    Box::new(Clock { id, answers })
}

fn phase(id: PhaseId, to: PhaseId, modules: &[(Name, u32)]) -> Phase {
    let used = |(module, seconds): &(Name, u32)| ModuleUse {
        module: ModuleId(module.clone()),
        settings: with_limit(&Value::Unit, Some(*seconds)),
    };
    Phase {
        id,
        modules: modules.iter().map(used).collect(),
        exits: vec![
            Exit {
                when: Trigger::Advance,
                to: Transition::To(to),
            },
            // Every game has to be able to end, though none of these does.
            Exit {
                when: Trigger::Deadline(DeadlineId(name!("curfew"))),
                to: Transition::End,
            },
        ],
    }
}

/// People talk with two clocks running, then answer, then talk again. The Narrator can change the first clock and
/// the one for answers, whose length the setup chose, and who decides what the owl hears.
fn game() -> Game {
    let (first, second, answers) = (name!("first"), name!("second"), name!("answers"));
    let plan = PhasePlan {
        start: TALK,
        phases: vec![
            phase(TALK, ANSWER, &[(first.clone(), 60), (second.clone(), 20)]),
            phase(ANSWER, TALK, &[(answers.clone(), 40)]),
        ],
    };
    let modules = vec![
        clock(first.clone(), false),
        clock(second, false),
        clock(answers.clone(), true),
    ];
    let timer = |module| Adjustable {
        module: ModuleId(module),
        least: 30,
        most: 90,
        usual: 45,
    };
    let timers = [(TALK, timer(first)), (ANSWER, timer(answers))];
    Game::new(plan, modules, 3)
        .unwrap()
        .with_timers(timers.into(), [ANSWER].into())
        .with_decisions(vec![decision("owl"), decision("fox")])
}

fn decision(ability: &str) -> Decision {
    Decision {
        ability: Name::new(ability).unwrap(),
        roles: vec![name!("seer")],
        by: Decider::Random,
        from: Layer::Pack,
        choices: vec![Decider::Random, Decider::Narrator],
    }
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

/// Makes an edit, and says what came of it.
fn edit(a: &mut Authority<'_>, by: Actor, edit: Edit) -> Result<Vec<Event>, Rejection> {
    let input = Input::Edit {
        by,
        edit,
        reason: None,
    };
    a.submit(input).map(|batch| batch.outcomes.clone())
}

fn refused<T>(why: Name) -> Result<T, Rejection> {
    Err(Rejection::Refused(Refusal(why)))
}

/// Goes on to the next phase, and says how long each of its clocks has.
fn next(a: &mut Authority<'_>) -> BTreeMap<String, u32> {
    a.submit(Input::Advance { by: NARRATOR }).unwrap();
    clocks(a)
}

fn clocks(a: &Authority<'_>) -> BTreeMap<String, u32> {
    let set = a.state().deadlines.iter();
    set.map(|(id, set)| (id.0.to_string(), set.seconds))
        .collect()
}

fn are<const N: usize>(all: [(&str, u32); N]) -> BTreeMap<String, u32> {
    all.map(|(id, seconds)| (id.to_owned(), seconds)).into()
}

fn timing(seconds: Option<u32>) -> Timing {
    Timing {
        seconds,
        then: TimeUp::GoOn,
    }
}

fn timers(phase: PhaseId, seconds: Option<u32>) -> Edit {
    Edit::Timers([(phase, timing(seconds))].into())
}

#[test]
fn a_narrator_sees_every_timer_they_can_change_and_where_it_comes_from() {
    let game = game();
    let mut a = started(&game);
    let row = |phase, seconds, from| PhaseTiming {
        phase,
        timing: timing(seconds),
        from,
        least: 30,
        most: 90,
        usual: 45,
    };
    let seen = |a: &Authority<'_>| a.view(Viewer::Truth).narrator.unwrap().timers;
    let mut rows = vec![
        row(TALK, Some(60), Layer::Pack),
        row(ANSWER, Some(40), Layer::Setup),
    ];
    assert_eq!(seen(&a), rows);
    edit(&mut a, NARRATOR, timers(TALK, None)).unwrap();
    rows[0] = row(TALK, None, Layer::Game);
    assert_eq!(seen(&a), rows);
}

#[test]
fn a_changed_timer_counts_from_the_next_time_and_leaves_other_clocks_alone() {
    let game = game();
    let mut a = started(&game);
    assert_eq!(clocks(&a), are([("first", 60), ("second", 20)]));
    edit(&mut a, NARRATOR, timers(TALK, Some(90))).unwrap();
    assert_eq!(clocks(&a), are([("first", 60), ("second", 20)]));
    assert_eq!(next(&mut a), are([("answers", 40)]));
    assert_eq!(next(&mut a), are([("first", 90), ("second", 20)]));
}

#[test]
fn a_timer_stays_within_what_the_pack_allows() {
    let game = game();
    let mut a = started(&game);
    for seconds in [30, 90] {
        assert!(edit(&mut a, NARRATOR, timers(TALK, Some(seconds))).is_ok());
    }
    for seconds in [0, 29, 91] {
        let done = edit(&mut a, NARRATOR, timers(TALK, Some(seconds)));
        assert_eq!(done, refused(name!("bad-timer")), "{seconds}");
    }
}

#[test]
fn answers_wait_as_long_as_whoever_needs_longest() {
    let game = game();
    let mut a = started(&game);
    let extra = |seat, percent| Edit::ExtraTime { seat, percent };
    let set = |seat, percent| Ok(vec![Event::ExtraTimeSet { seat, percent }]);
    assert_eq!(edit(&mut a, NARRATOR, extra(ANA, 50)), set(ANA, 50));
    assert_eq!(edit(&mut a, Actor::Host, extra(BO, 25)), set(BO, 25));
    // Asking for what's so already says nothing.
    assert_eq!(edit(&mut a, NARRATOR, extra(ANA, 50)), Ok(Vec::new()));
    let given = |a: &Authority<'_>| -> Vec<u16> {
        let seats = a.view(Viewer::Truth).narrator.unwrap().seats;
        seats.iter().map(|seat| seat.extra_time).collect()
    };
    assert_eq!(given(&a), [50, 25, 0]);

    assert_eq!(next(&mut a), are([("answers", 60)]));
    // Only answers take longer.
    assert_eq!(next(&mut a), are([("first", 60), ("second", 20)]));
    assert_eq!(edit(&mut a, NARRATOR, extra(ANA, 0)), set(ANA, 0));
    assert_eq!(given(&a), [0, 25, 0]);
    assert_eq!(next(&mut a), are([("answers", 50)]));
}

#[test]
fn extra_time_is_for_someone_at_the_table_and_has_a_limit() {
    let game = game();
    let mut a = started(&game);
    let extra = |seat, percent| Edit::ExtraTime { seat, percent };
    let by_a_player = edit(&mut a, Actor::Seat(ANA), extra(ANA, 50));
    assert_eq!(by_a_player, Err(Rejection::NotAllowed));
    let nobody = edit(&mut a, NARRATOR, extra(SeatId(3), 50));
    assert_eq!(nobody, refused(name!("bad-seat")));
    let too_long = edit(&mut a, NARRATOR, extra(ANA, MOST_EXTRA + 1));
    assert_eq!(too_long, refused(name!("bad-timer")));
    assert!(edit(&mut a, NARRATOR, extra(ANA, MOST_EXTRA)).is_ok());
}

#[test]
fn longer_rounds_up_and_stops_at_the_longest_timer() {
    assert_eq!(MOST_EXTRA, 900);
    assert_eq!(LONGEST, 2_592_000);
    for (seconds, percent, expected) in [
        (40, 0, 40),
        (40, 50, 60),
        (45, 25, 57),
        (1, 1, 2),
        (30, MOST_EXTRA, 300),
        (LONGEST, 1, LONGEST),
        (u32::MAX, MOST_EXTRA, LONGEST),
    ] {
        assert_eq!(
            longer(seconds, percent),
            expected,
            "{seconds} and {percent}%"
        );
    }
}

#[test]
fn a_narrator_changes_who_decides_what_an_ability_tells() {
    let game = game();
    let mut a = started(&game);
    let seen = |a: &Authority<'_>| a.view(Viewer::Truth).narrator.unwrap().decisions;
    assert_eq!(seen(&a), [decision("owl"), decision("fox")]);

    let deciders = |ability: &str, by| Edit::Deciders([(Name::new(ability).unwrap(), by)].into());
    for by in [Actor::Host, Actor::Seat(ANA)] {
        let done = edit(&mut a, by, deciders("owl", Decider::Narrator));
        assert_eq!(done, Err(Rejection::NotAllowed));
    }
    // One that isn't among its choices, and one for no ability here.
    for (ability, by) in [("owl", Decider::MostMisleading), ("elk", Decider::Random)] {
        let done = edit(&mut a, NARRATOR, deciders(ability, by));
        assert_eq!(done, refused(name!("bad-decider")));
    }
    let same = edit(&mut a, NARRATOR, deciders("owl", Decider::Random));
    assert_eq!(same, Ok(Vec::new()), "it's so already");

    let done = edit(&mut a, NARRATOR, deciders("owl", Decider::Narrator));
    let set = Event::DeciderSet {
        ability: name!("owl"),
        by: Decider::Narrator,
    };
    assert_eq!(done, Ok(vec![set]));
    let changed = Decision {
        by: Decider::Narrator,
        from: Layer::Game,
        ..decision("owl")
    };
    assert_eq!(seen(&a), [changed, decision("fox")]);
    // Nobody else is told, since it would say an ability may be failing.
    assert!(a.view(Viewer::Seat(ANA)).narrator.is_none());
}
