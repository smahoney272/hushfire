//! Playing a scenario and checking it three ways.
//!
//! 1. **Live play.** An [`Authority`] deals with the scenario's seed and plays each action. After
//!    every step, each viewer's [`Projection`] is checked against the step's expectations.
//! 2. **Rebuilt from the log.** The log is stored and loaded as JSON, and at every step the state
//!    is rebuilt from the batches so far with [`replay`]. Every viewer's projection must equal the
//!    live one, and the expectations are checked again.
//! 3. **Inputs re-run.** The stored log's inputs are run again with [`rerun`], which must give
//!    exactly the recorded outcomes for every batch.
//!
//! All three must agree ([testing.md](../../../docs/design/testing.md#scenario-files)).

use std::fmt;

use hushfire_engine::engine::{
    Authority, Divergence, Fault, Game, GameError, Rejection, ReplayError, replay, rerun,
};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, BatchIndex};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::log::{Batch, GameLog, LogError};
use hushfire_engine::projection::{Projection, SeenKnown, project};
use hushfire_engine::rng::Seed;
use hushfire_engine::state::{GameState, PhaseStatus};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::BuildError;
use thiserror::Error;

use crate::format::{Act, Expect, FormatError, Scenario};
use crate::game::GameDef;
use crate::phrase::{self, Action, PhraseError, SeatTable, Statement};

/// How many seeds the runner tries, from 0, when a scenario gives a setup but no seed.
pub const SEED_SEARCH_LIMIT: u64 = 1024;

/// Where in a scenario something happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The seats and their setup.
    Setup,
    /// A step, counted from 1.
    Step(usize),
    /// The expectations at the end.
    Final,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup => f.write_str("setup"),
            Self::Step(n) => write!(f, "step {n}"),
            Self::Final => f.write_str("final expectations"),
        }
    }
}

/// One of the three ways a scenario is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Played live by an authority.
    Live,
    /// Rebuilt from the stored log.
    Rebuilt,
}

impl fmt::Display for Way {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Live => "live play",
            Self::Rebuilt => "rebuilt from the log",
        })
    }
}

/// Why a scenario failed. The message says where, and is meant for the scenario's author.
#[derive(Debug, Error)]
pub enum RunError {
    /// The file doesn't fit the format.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// The scenario names a game the runner doesn't have.
    #[error("there's no game called {0}")]
    UnknownGame(String),
    /// The seats aren't valid.
    #[error("{0}")]
    Seats(PhraseError),
    /// A phrase couldn't be understood.
    #[error("{place}: {error}")]
    Phrase {
        /// Where.
        place: Place,
        /// What's wrong.
        error: PhraseError,
    },
    /// An expectation names someone who isn't a viewer.
    #[error("{place}: {viewer} isn't a seat, everyone, public or Narrator")]
    UnknownViewer {
        /// Where.
        place: Place,
        /// The name given.
        viewer: String,
    },
    /// A setup phrase isn't a fact about the seat.
    #[error("setup: \"{0}\" isn't a fact about a seat")]
    SetupNotAFact(String),
    /// The game couldn't be built.
    #[error("the game can't be set up for {seats} seats: {error}")]
    Game {
        /// How many seats.
        seats: usize,
        /// Why.
        error: BuildError,
    },
    /// The game refused to start.
    #[error("setup: the game refused to start: {0}")]
    Start(Rejection),
    /// No seed the runner tried deals the setup.
    #[error("setup: none of the first {SEED_SEARCH_LIMIT} seeds deals this setup")]
    NoSeed,
    /// The scenario's seed doesn't deal its setup.
    #[error("setup: seed {seed} doesn't deal \"{statement}\"")]
    WrongDeal {
        /// The seed.
        seed: u64,
        /// The setup phrase that isn't true.
        statement: String,
    },
    /// An action was refused that should have been accepted.
    #[error("{place}: \"{action}\" was refused: {rejection}")]
    Refused {
        /// Where.
        place: Place,
        /// The action.
        action: String,
        /// Why it was refused.
        rejection: Rejection,
    },
    /// An action was accepted that should have been refused.
    #[error("{place}: \"{action}\" was accepted, but the scenario expects it to be refused")]
    Accepted {
        /// Where.
        place: Place,
        /// The action.
        action: String,
    },
    /// An action was refused for another reason than the one expected.
    #[error("{place}: \"{action}\" was refused with {got}, not {expected}")]
    WrongReason {
        /// Where.
        place: Place,
        /// The action.
        action: String,
        /// The reason expected.
        expected: String,
        /// The reason given.
        got: String,
    },
    /// A module broke the module interface while handling an action.
    #[error("{place}: \"{action}\" broke the module interface: {fault}")]
    Fault {
        /// Where.
        place: Place,
        /// The action.
        action: String,
        /// What the module did wrong.
        fault: Fault,
    },
    /// A rewind names an action that comes later.
    #[error("{place}: action {number} hasn't happened yet")]
    FutureAction {
        /// Where.
        place: Place,
        /// The action number.
        number: usize,
    },
    /// The game doesn't have the seats the scenario has seated, because a seating was refused or
    /// rewound.
    #[error(
        "{place}: the game has {game} seats, but the scenario has seated {scenario}: a scenario \
         can't follow a seating that's refused or rewound"
    )]
    Seating {
        /// Where.
        place: Place,
        /// The seats the game has had.
        game: usize,
        /// The seats the scenario has named so far.
        scenario: usize,
    },
    /// A rewind names an action that was refused, so it has no batch.
    #[error("{place}: action {number} was refused, so there's nothing to rewind to")]
    RefusedAction {
        /// Where.
        place: Place,
        /// The action number.
        number: usize,
    },
    /// A viewer doesn't see something they should.
    #[error("{way}, {place}: {viewer} doesn't see \"{statement}\"")]
    Missing {
        /// Which check.
        way: Way,
        /// Where.
        place: Place,
        /// Who.
        viewer: String,
        /// What they should see.
        statement: String,
    },
    /// A viewer sees something they must not.
    #[error("{way}, {place}: {viewer} sees \"{statement}\", which they must not")]
    Leaked {
        /// Which check.
        way: Way,
        /// Where.
        place: Place,
        /// Who.
        viewer: String,
        /// What they must not see.
        statement: String,
    },
    /// A viewer's projection rebuilt from the log differs from the live one.
    #[error("rebuilt from the log, {place}: {viewer}'s view differs from live play")]
    Disagree {
        /// Where.
        place: Place,
        /// Whose view.
        viewer: String,
    },
    /// The log didn't survive being stored and loaded.
    #[error("the log doesn't survive storage: {0}")]
    Storage(#[from] serde_json::Error),
    /// The stored log's batches couldn't be read back.
    #[error("rebuilt from the log: {0}")]
    Log(#[from] LogError),
    /// The log couldn't be replayed.
    #[error("rebuilt from the log: {0}")]
    Replay(#[from] ReplayError),
    /// The state rebuilt from the whole log differs from live play.
    #[error("rebuilt from the log, the final state differs from live play")]
    FinalState,
    /// Re-running the inputs gave different outcomes.
    #[error("inputs re-run: {0}")]
    Rerun(#[from] Divergence),
    /// Some batches weren't re-run.
    #[error("inputs re-run: only {checked} of {expected} batches were checked")]
    RerunIncomplete {
        /// Batches checked.
        checked: usize,
        /// Batches in the effective history.
        expected: usize,
    },
}

/// What a passing scenario did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The scenario's name.
    pub name: String,
    /// The seed it was dealt with.
    pub seed: u64,
    /// Actions played, refused ones included.
    pub actions: usize,
    /// Expectations checked, each counted once per viewer.
    pub checks: usize,
    /// Batches in the log, replaced ones included.
    pub batches: usize,
}

/// Reads a scenario from YAML and runs it.
///
/// # Errors
///
/// Returns a [`RunError`] if the file can't be read or the scenario fails.
pub fn run_text(text: &str, games: &[GameDef]) -> Result<Report, RunError> {
    run(&Scenario::from_yaml(text)?, games)
}

/// Runs a scenario against one of `games`.
///
/// # Errors
///
/// Returns the first [`RunError`]: a phrase that can't be understood, an action accepted or
/// refused against the scenario's word, an expectation that doesn't hold, or a disagreement
/// between the three ways of checking.
pub fn run(scenario: &Scenario, games: &[GameDef]) -> Result<Report, RunError> {
    let def = games
        .iter()
        .find(|g| g.name == scenario.game)
        .ok_or_else(|| RunError::UnknownGame(scenario.game.clone()))?;
    let plan = Plan::compile(scenario, def)?;
    let seat_count = u16::try_from(plan.starting).map_err(|_| RunError::Game {
        seats: plan.starting,
        error: GameError::Plan(Vec::new()).into(),
    })?;
    let game = (def.build)(seat_count).map_err(|error| RunError::Game {
        seats: plan.starting,
        error,
    })?;

    let (seed, mut authority) = deal(&game, scenario.seed, &plan.setup)?;

    // 1. Live play.
    let mut played: Vec<Option<BatchIndex>> = Vec::new();
    let mut checkpoints = Vec::new();
    for step in &plan.steps {
        for act in &step.acts {
            let batch = play(&mut authority, step.place, act, &played)?;
            played.push(batch);
            let game = seated(authority.state());
            if game != act.seated {
                return Err(RunError::Seating {
                    place: step.place,
                    game,
                    scenario: act.seated,
                });
            }
        }
        let viewers = viewers(&plan.seats, seated(authority.state()));
        let live = projections(&authority, &viewers);
        verify(Way::Live, step.place, &step.checks, &live)?;
        checkpoints.push((
            step.place,
            authority.log().batches().len(),
            &step.checks,
            live,
            viewers,
        ));
    }

    // 2. Rebuilt from the stored log.
    let stored = serde_json::to_string(authority.log())?;
    let loaded: GameLog = serde_json::from_str(&stored)?;
    for (place, batches, checks, live, viewers) in &checkpoints {
        let prefix = prefix(&loaded, *batches)?;
        let state = replay(&prefix)?;
        let rebuilt: Vec<(String, Viewer, Projection)> = viewers
            .iter()
            .map(|(name, viewer)| (name.clone(), *viewer, project(&prefix, &state, *viewer)))
            .collect();
        if let Some((name, ..)) = rebuilt
            .iter()
            .zip(live)
            .find(|((.., rebuilt), (.., live))| rebuilt != live)
            .map(|(rebuilt, _)| rebuilt)
        {
            return Err(RunError::Disagree {
                place: *place,
                viewer: name.clone(),
            });
        }
        verify(Way::Rebuilt, *place, checks, &rebuilt)?;
    }
    if &replay(&loaded)? != authority.state() {
        return Err(RunError::FinalState);
    }

    // 3. Inputs re-run.
    let report = rerun(&game, &loaded, &Seed::from_u64(seed))?;
    let expected = loaded.effective().len();
    if report.checked != expected {
        return Err(RunError::RerunIncomplete {
            checked: report.checked,
            expected,
        });
    }

    Ok(Report {
        name: scenario.name.clone(),
        seed,
        actions: played.len(),
        checks: checkpoints
            .iter()
            .map(|(_, _, checks, ..)| checks.len())
            .sum(),
        batches: loaded.batches().len(),
    })
}

/// How many seats the game has had: those at the table and those that left.
fn seated(state: &GameState) -> usize {
    state.seats.len() + state.gone.len()
}

/// Who a scenario checks when the game has had `seated` seats: those seats, the public and the
/// Narrator. A newcomer is checked once they're seated.
fn viewers(seats: &SeatTable, seated: usize) -> Vec<(String, Viewer)> {
    seats
        .iter()
        .take(seated)
        .map(|(seat, name)| (name.to_owned(), Viewer::Seat(seat)))
        .chain([
            ("public".to_owned(), Viewer::Public),
            ("Narrator".to_owned(), Viewer::Truth),
        ])
        .collect()
}

/// A scenario with every phrase understood, ready to play.
struct Plan {
    /// Every seat, newcomers included, numbered as the game numbers them.
    seats: SeatTable,
    /// How many seats the game starts with.
    starting: usize,
    setup: Vec<(String, Statement)>,
    steps: Vec<PlannedStep>,
}

struct PlannedStep {
    place: Place,
    acts: Vec<PlannedAct>,
    checks: Vec<Check>,
}

struct PlannedAct {
    text: String,
    action: Action,
    outcome: Outcome,
    /// How many seats the game should have had once this action is played.
    seated: usize,
}

/// What must happen to an action.
enum Outcome {
    Accepted,
    /// Refused, for the given reason if there is one.
    Refused(Option<String>),
}

/// One expectation for one viewer.
struct Check {
    viewer: String,
    target: Viewer,
    text: String,
    statement: Statement,
    must_see: bool,
}

impl Plan {
    /// Understands every phrase before anything is played, so a typo is reported before a long
    /// scenario runs.
    fn compile(scenario: &Scenario, def: &GameDef) -> Result<Self, RunError> {
        let mut seats = SeatTable::new(scenario.seats.0.iter().map(|s| s.name.as_str()))
            .map_err(RunError::Seats)?;
        let starting = seats.len();
        let vocabulary = &def.vocabulary;

        let mut setup = Vec::new();
        for entry in &scenario.seats.0 {
            for phrase in &entry.setup {
                let text = format!("{} {phrase}", entry.name);
                let statement = phrase::statement(&text, vocabulary, &seats).map_err(|error| {
                    RunError::Phrase {
                        place: Place::Setup,
                        error,
                    }
                })?;
                if !matches!(statement, Statement::Fact { .. }) {
                    return Err(RunError::SetupNotAFact(text));
                }
                setup.push((text, statement));
            }
        }

        let mut steps = Vec::new();
        for (i, step) in scenario.steps.iter().enumerate() {
            let place = Place::Step(i + 1);
            let phrase_error = |error| RunError::Phrase { place, error };
            let mut acts = Vec::new();
            for act in &step.acts {
                let action =
                    phrase::action(act.text(), vocabulary, &seats).map_err(phrase_error)?;
                if let Action::Seat { name, .. } = &action {
                    seats.join(name).map_err(phrase_error)?;
                }
                acts.push(PlannedAct {
                    text: act.text().to_owned(),
                    action,
                    outcome: match act {
                        Act::Do(_) => Outcome::Accepted,
                        Act::Refused { because, .. } => Outcome::Refused(because.clone()),
                    },
                    seated: seats.len(),
                });
            }
            steps.push(PlannedStep {
                place,
                acts,
                checks: checks(place, &step.expect, def, &seats)?,
            });
        }
        steps.push(PlannedStep {
            place: Place::Final,
            acts: Vec::new(),
            checks: checks(Place::Final, &scenario.expect, def, &seats)?,
        });

        Ok(Self {
            seats,
            starting,
            setup,
            steps,
        })
    }
}

/// Turns expectations into checks, one per viewer, so `everyone` becomes every seat and the
/// public view.
fn checks(
    place: Place,
    expect: &Expect,
    def: &GameDef,
    seats: &SeatTable,
) -> Result<Vec<Check>, RunError> {
    let mut checks = Vec::new();
    for (who, expected) in &expect.0 {
        let targets: Vec<(String, Viewer)> = match who.as_str() {
            "everyone" => seats
                .iter()
                .map(|(seat, name)| (name.to_owned(), Viewer::Seat(seat)))
                .chain([("public".to_owned(), Viewer::Public)])
                .collect(),
            "public" => vec![(who.clone(), Viewer::Public)],
            "Narrator" => vec![(who.clone(), Viewer::Truth)],
            name => match seats.seat(name) {
                Some(seat) => vec![(who.clone(), Viewer::Seat(seat))],
                None => {
                    return Err(RunError::UnknownViewer {
                        place,
                        viewer: who.clone(),
                    });
                }
            },
        };
        let phrases = expected
            .sees
            .iter()
            .map(|p| (p, true))
            .chain(expected.not_sees.iter().map(|p| (p, false)));
        for (text, must_see) in phrases {
            let statement = phrase::statement(text, &def.vocabulary, seats)
                .map_err(|error| RunError::Phrase { place, error })?;
            for (viewer, target) in &targets {
                checks.push(Check {
                    viewer: viewer.clone(),
                    target: *target,
                    text: text.clone(),
                    statement: statement.clone(),
                    must_see,
                });
            }
        }
    }
    Ok(checks)
}

/// Starts the game with the scenario's seed, or the first seed that deals its setup.
fn deal<'g>(
    game: &'g Game,
    fixed: Option<u64>,
    setup: &[(String, Statement)],
) -> Result<(u64, Authority<'g>), RunError> {
    let seeds = match fixed {
        Some(seed) => seed..=seed,
        None => 0..=SEED_SEARCH_LIMIT - 1,
    };
    for seed in seeds {
        let mut authority = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        authority.submit(Input::Start).map_err(RunError::Start)?;
        let state = authority.state();
        match setup.iter().find(|(_, s)| !in_truth(s, state, &[])) {
            None => return Ok((seed, authority)),
            Some((text, _)) if fixed.is_some() => {
                return Err(RunError::WrongDeal {
                    seed,
                    statement: text.clone(),
                });
            }
            Some(_) => {}
        }
    }
    Err(RunError::NoSeed)
}

/// Plays one action, returning its batch, or `None` if it was refused as expected.
fn play(
    authority: &mut Authority<'_>,
    place: Place,
    act: &PlannedAct,
    played: &[Option<BatchIndex>],
) -> Result<Option<BatchIndex>, RunError> {
    let inputs = match &act.action {
        Action::Input(input) => vec![input.clone()],
        Action::Inputs(inputs) => inputs.clone(),
        Action::Seat { after, .. } => vec![Input::Edit {
            by: Actor::Facilitator,
            edit: Edit::Join { after: *after },
            reason: None,
        }],
        Action::RewindTo(number) => match number.checked_sub(1).and_then(|i| played.get(i)) {
            None => {
                return Err(RunError::FutureAction {
                    place,
                    number: *number,
                });
            }
            Some(None) => {
                return Err(RunError::RefusedAction {
                    place,
                    number: *number,
                });
            }
            Some(Some(to)) => vec![Input::Rewind {
                by: Actor::Facilitator,
                to: *to,
            }],
        },
    };
    let action = act.text.clone();
    // An action of several inputs is accepted whole, or refused at its first.
    let mut first = None;
    for input in inputs {
        match (authority.submit(input), &act.outcome) {
            (Ok(batch), Outcome::Accepted) => {
                first.get_or_insert(batch.index);
            }
            (Ok(_), Outcome::Refused(_)) => return Err(RunError::Accepted { place, action }),
            (Err(Rejection::Fault(fault)), _) => {
                return Err(RunError::Fault {
                    place,
                    action,
                    fault,
                });
            }
            (Err(rejection), Outcome::Accepted) => {
                return Err(RunError::Refused {
                    place,
                    action,
                    rejection,
                });
            }
            (Err(rejection), Outcome::Refused(because)) => {
                let got = reason(&rejection);
                return match because {
                    Some(expected) if *expected != got => Err(RunError::WrongReason {
                        place,
                        action,
                        expected: expected.clone(),
                        got,
                    }),
                    _ => Ok(None),
                };
            }
        }
    }
    Ok(first)
}

/// The name a scenario uses for why an input was refused.
fn reason(rejection: &Rejection) -> String {
    match rejection {
        Rejection::Paused => "paused".to_owned(),
        Rejection::NotPaused => "not-paused".to_owned(),
        Rejection::Refused(refusal) => refusal.0.to_string(),
        Rejection::NotStarted => "not-started".to_owned(),
        Rejection::AlreadyStarted => "already-started".to_owned(),
        Rejection::Ended => "ended".to_owned(),
        Rejection::ModuleNotRunning(_) => "module-not-running".to_owned(),
        Rejection::NotAllowed => "not-allowed".to_owned(),
        Rejection::NeedsConfirmation => "needs-confirmation".to_owned(),
        Rejection::NoSuchExit => "no-such-exit".to_owned(),
        Rejection::NoSuchDeadline => "no-such-deadline".to_owned(),
        Rejection::Log(_) => "log-refused".to_owned(),
        Rejection::Fault(_) => "fault".to_owned(),
    }
}

fn projections(
    authority: &Authority<'_>,
    viewers: &[(String, Viewer)],
) -> Vec<(String, Viewer, Projection)> {
    viewers
        .iter()
        .map(|(name, viewer)| (name.clone(), *viewer, authority.project(*viewer)))
        .collect()
}

/// The log's first `batches` batches, as the log stood then.
fn prefix(log: &GameLog, batches: usize) -> Result<GameLog, LogError> {
    let mut prefix = GameLog::new(log.header.seat_count, log.header.pack.clone());
    for batch in log.batches().iter().take(batches) {
        prefix.push(batch.clone())?;
    }
    Ok(prefix)
}

fn verify(
    way: Way,
    place: Place,
    checks: &[Check],
    seen: &[(String, Viewer, Projection)],
) -> Result<(), RunError> {
    for check in checks {
        let holds = seen
            .iter()
            .find(|(_, viewer, _)| *viewer == check.target)
            .is_some_and(|(.., projection)| holds(&check.statement, projection));
        let error = |leaked: bool| {
            let (viewer, statement) = (check.viewer.clone(), check.text.clone());
            if leaked {
                RunError::Leaked {
                    way,
                    place,
                    viewer,
                    statement,
                }
            } else {
                RunError::Missing {
                    way,
                    place,
                    viewer,
                    statement,
                }
            }
        };
        match (check.must_see, holds) {
            (true, false) => return Err(error(false)),
            (false, true) => return Err(error(true)),
            _ => {}
        }
    }
    Ok(())
}

/// Whether `statement` is true in what a viewer sees.
fn holds(statement: &Statement, projection: &Projection) -> bool {
    match projection {
        Projection::Seat(view) => in_view(statement, &view.phase, &view.known, &view.events),
        Projection::Public(view) => in_view(statement, &view.phase, &view.known, &view.events),
        Projection::Truth(view) => in_truth(statement, &view.state, &view.batches),
    }
}

fn phase_holds(statement: &Statement, phase: &PhaseStatus) -> Option<bool> {
    match statement {
        Statement::Phase(expected) => Some(phase.current() == Some(expected)),
        Statement::Ended => Some(*phase == PhaseStatus::Ended),
        Statement::Fact { .. } | Statement::Event { .. } => None,
    }
}

fn matches_value(expected: Option<&Value>, actual: &Value) -> bool {
    expected.is_none_or(|e| e == actual)
}

/// A player's or the public view: phases, what they know and the events they saw.
fn in_view(
    statement: &Statement,
    phase: &PhaseStatus,
    known: &[SeenKnown],
    events: &[PlayerEvent],
) -> bool {
    if let Some(holds) = phase_holds(statement, phase) {
        return holds;
    }
    match statement {
        Statement::Fact { about, fact, value } => known.iter().any(|k| {
            k.about == *about && k.fact == *fact && matches_value(value.as_ref(), &k.value)
        }),
        Statement::Event { module, name, data } => events.iter().any(|e| {
            matches!(e, PlayerEvent::Module { module: m, name: n, data: d }
                if m == module && n == name && matches_value(data.as_ref(), d))
        }),
        Statement::Phase(_) | Statement::Ended => false,
    }
}

/// The Narrator's view: the truth layer and every event in the effective history.
fn in_truth(statement: &Statement, state: &GameState, batches: &[Batch]) -> bool {
    if let Some(holds) = phase_holds(statement, &state.phase) {
        return holds;
    }
    match statement {
        Statement::Fact { about, fact, value } => state
            .truth
            .get(*about, fact)
            .is_some_and(|actual| matches_value(value.as_ref(), actual)),
        Statement::Event { module, name, data } => {
            batches.iter().flat_map(|b| &b.outcomes).any(|e| {
                matches!(e, Event::Module { module: m, name: n, data: d, .. }
                    if m == module && n == name && matches_value(data.as_ref(), d))
            })
        }
        Statement::Phase(_) | Statement::Ended => false,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, Ordering};

    use hushfire_engine::event::Event;
    use hushfire_engine::id::{ModuleId, PhaseId};
    use hushfire_engine::input::Command;
    use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
    use hushfire_engine::name;
    use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
    use hushfire_engine::rng::DetRng;
    use hushfire_engine::visibility::{Visibility, VisibilityClass};

    use super::*;
    use crate::phrase::Vocabulary;

    const COUNTER: ModuleId = ModuleId(name!("counter"));

    /// A module that breaks the purity rule: it counts how often it has run, so re-running its
    /// inputs gives different outcomes.
    #[derive(Debug, Default)]
    struct Impure {
        runs: AtomicI64,
    }

    impl Module for Impure {
        fn id(&self) -> ModuleId {
            COUNTER
        }

        fn events(&self) -> Vec<EventDecl> {
            vec![EventDecl::new(name!("counted"), VisibilityClass::Public)]
        }

        fn handle(
            &self,
            _ctx: &ModuleContext<'_>,
            _command: &Command,
            _rng: &mut DetRng,
        ) -> Result<Vec<Event>, Refusal> {
            let runs = self.runs.fetch_add(1, Ordering::Relaxed) + 1;
            Ok(vec![Event::Module {
                module: COUNTER,
                name: name!("counted"),
                data: Value::Int(runs),
                visibility: Visibility::Public,
            }])
        }
    }

    fn impure_game(seats: u16) -> Result<Game, BuildError> {
        let only = PhaseId(name!("only"));
        let plan = PhasePlan {
            start: only.clone(),
            phases: vec![Phase {
                id: only,
                modules: vec![ModuleUse {
                    module: COUNTER,
                    settings: Value::Unit,
                }],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::End,
                }],
            }],
        };
        Ok(Game::new(plan, vec![Box::new(Impure::default())], seats)?)
    }

    #[test]
    fn a_game_whose_inputs_rerun_differently_fails() {
        let games = [GameDef {
            name: "impure".to_owned(),
            build: std::sync::Arc::new(impure_game),
            vocabulary: Vocabulary::default(),
        }];
        let text = "name: n\ngame: impure\nseats: [Ana]\nsteps:\n  - do: \"Ana: counter count\"\n    expect: { Ana: [\"counter: counted 1\"] }\n";
        let error = run_text(text, &games).unwrap_err();
        assert!(
            matches!(error, RunError::Rerun(Divergence::Outcomes { .. })),
            "{error}"
        );
    }

    #[test]
    fn a_passing_scenario_reports_what_it_checked() {
        let games = crate::game::builtin().unwrap();
        let text = "name: n\ngame: toy\nseats:\n  Ana: holds the token\n  Theo:\nsteps:\n  - Theo accuses Ana\nexpect:\n  everyone: [the game is over]\n";
        let report = run_text(text, &games).unwrap();
        assert_eq!(report.actions, 1);
        assert_eq!(report.checks, 3, "two seats and the public view");
        assert_eq!(report.batches, 2, "the start and the accusation");
    }

    #[test]
    fn the_seed_search_is_deterministic() {
        let games = crate::game::builtin().unwrap();
        let text = "name: n\ngame: toy\nseats:\n  Ana:\n  Theo:\n  Kofi: holds the token\n";
        let first = run_text(text, &games).unwrap().seed;
        assert_eq!(run_text(text, &games).unwrap().seed, first);
        let fixed = format!("{text}seed: {first}\n");
        assert_eq!(run_text(&fixed, &games).unwrap().seed, first);
    }

    #[test]
    fn every_refusal_has_a_name_a_scenario_can_use() {
        assert_eq!(reason(&Rejection::Ended), "ended");
        assert_eq!(
            reason(&Rejection::Refused(Refusal(name!("bad-target")))),
            "bad-target"
        );
        assert_eq!(
            reason(&Rejection::ModuleNotRunning(COUNTER)),
            "module-not-running"
        );
    }
}
