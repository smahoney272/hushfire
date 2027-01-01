# 0006. What the game log records

- Status: Accepted
- Date: 2026-12-16

## Context

A game's state is rebuilt from its event log, and the log is never edited or deleted
([engine.md](../design/engine.md)). Three needs pull in different directions:

- Old games must replay as they were played, even after the rules code changes.
- A Narrator must be able to rewind, correct a mistake and have everything after it worked out
  again.
- Chat and other free text must be deleted after a set time, which a permanent log can't do.

## Decision

- **The log records both inputs and outcomes, linked.** Inputs are accepted commands, decisions
  and timer events. Outcomes are the events the engine produced from them. Each batch names the
  engine version that produced it.
- **Loading and replaying apply outcomes.** Rewinding re-runs inputs.
- **Corrections only add to the log.** Replaced steps stay, marked as replaced.
- **Free text is stored outside the log,** which holds only a reference to it.
- **The random seed stays with the authority until the game ends.**

## Consequences

- A rules fix never changes the record of a finished game.
- Logs are larger than with either kind of entry alone.
- Inputs and outcomes could disagree, so a property test re-runs the inputs and compares.
- A rewind in a long game may re-run inputs on a newer engine than the one that first handled
  them. Any difference appears in the list of what players were told that has changed.
- Old replays show "message no longer available" where text has been deleted.

## Alternatives considered

- **Inputs only.** The smallest log, and rewinding is simple, but replaying an old game correctly
  would mean keeping every old engine version runnable.
- **Outcomes only.** Old games replay safely, but a rewind can't work out what would have happened
  after a correction.
