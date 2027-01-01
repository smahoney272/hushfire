# 0070. Games without a Narrator

- Status: Accepted
- Date: 2026-12-26

## Context

Every game had a Narrator. [Engine section 2](../design/engine.md#2-who-runs-the-game) wants games the rules can run alone, where a
host looks after the table without seeing more than a player.

## Decision

- **A pack says who can run its games,** with `narrator: needed`, `optional` or `never`. `needed` is the default, and a setup can
  say otherwise for its own games.
- **A pack can give settings for games without a Narrator** in `without-narrator`, by phase and module. They go over the plan's
  settings, and a setup's go over the pack's.
- **The compiler refuses a game that could get stuck.** Where a setup allows games without a Narrator:
  - every phase has to have a way out that's sure to come: a day clock's deadline, or a module that always ends, with
    an exit for each way it can;
  - no module may wait for the Narrator, such as to review the deal;
  - no ability in play may need someone's judgement.
- **Each module says how it ends** (`Module::unattended`). One that says nothing counts as waiting for ever.
- **A game records who runs it,** and keeps it for good. A game without a Narrator has none of the Narrator's tools, and no
  private line to one.
- **A host can pause and carry on, give the day another minute, and take out a player who's gone.** Everyone sees each one. The
  board refuses everything else, so no one can correct such a game, or go back, or see the truth.

## Consequences

- Folk Werewolf can be played either way. With the wise woman it still needs a Narrator, who answers her question.
- Allowing a new way to play is a minor release of a pack. Taking one away is major, and so is changing the
  settings for games without a Narrator.
- An ability that draws a game needs an exit on `game-drawn`, as it always has. The compiler doesn't check that yet.
- Space moderators can't correct a game without a Narrator yet, though the design lets them.
- Online rooms with a host are in [ADR 0071](0071-rooms-without-a-narrator.md).

## Alternatives considered

- **A separate setup for games without a Narrator.** It would copy the roles and the counts, and people would have to know which of
  two games with the same name to pick.
- **Working it out from the pack, without it saying.** An author who forgot a timer would find that their game had quietly stopped
  offering it.
- **Letting a host skip a step.** It would hurry whoever is still choosing, and at night a host who's playing could use it.
