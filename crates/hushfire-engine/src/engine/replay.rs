//! Replaying a log to the state it recorded, and rerunning it to check the rules still agree.

use crate::id::EngineVersion;
use crate::log::{Batch, GameLog};
use crate::rng::Seed;
use crate::state::GameState;

use super::{Divergence, Game, ReplayError, RerunReport};

/// Rebuilds a game's state by applying the outcomes in its log. No rules run, so a later rules
/// fix can't change what happened in an old game ([ADR 0006](../../../../docs/adr/0006-game-log.md)).
///
/// # Errors
///
/// Returns a [`ReplayError`] if an outcome doesn't apply, which means the log is corrupt.
pub fn replay(log: &GameLog) -> Result<GameState, ReplayError> {
    let mut state = GameState::new(log.header.seat_count);
    for batch in log.effective() {
        apply_outcomes(&mut state, batch)?;
    }
    Ok(state)
}

/// Applies one batch's recorded outcomes, as [`replay`] and [`rerun`] both do.
pub(crate) fn apply_outcomes(state: &mut GameState, batch: &Batch) -> Result<(), ReplayError> {
    for event in &batch.outcomes {
        state
            .apply(event, batch.index)
            .map_err(|error| ReplayError {
                at: batch.index,
                error,
            })?;
    }
    Ok(())
}

/// Re-runs the inputs of a log's effective history and checks each gives exactly the recorded
/// outcomes. Batches from other engine versions are applied but not checked.
///
/// # Errors
///
/// Returns the first [`Divergence`].
pub fn rerun(game: &Game, log: &GameLog, seed: &Seed) -> Result<RerunReport, Divergence> {
    let current = EngineVersion::current();
    let mut report = RerunReport {
        checked: 0,
        skipped: 0,
    };
    let mut state = GameState::new(log.header.seat_count);
    let mut history = Vec::new();
    for batch in log.effective() {
        if batch.engine == current {
            let outcomes = game
                .decide(&state, &history, batch.index, &batch.input, seed)
                .map_err(|rejection| Divergence::Rejected {
                    at: batch.index,
                    rejection,
                })?;
            if outcomes != batch.outcomes {
                return Err(Divergence::Outcomes {
                    at: batch.index,
                    recorded: batch.outcomes.clone(),
                    rerun: outcomes,
                });
            }
            report.checked += 1;
        } else {
            report.skipped += 1;
        }
        apply_outcomes(&mut state, batch)?;
        history.extend(batch.outcomes.iter().cloned());
    }
    Ok(report)
}
