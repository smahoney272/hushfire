# 0010. Truth, appearance and knowledge are separate

- Status: Accepted
- Date: 2026-12-16

## Context

These games depend on players being shown things that aren't true. If the real state and what
players are told live in the same place, leaks and wrong reveals are easy to write. Details are in
[game-model section 4](../design/game-model.md#4-truth-appearance-and-knowledge).

## Decision

- **Truth** is what is really so. Only the engine and the Narrator see all of it.
- **Appearance** is one shared step that every look at a player or thing passes through.
- **Knowledge** is what each player has been told or believes. A player's screen is built only
  from their own knowledge.
- **Inside an ability, reads use appearance. Rules that run the game, such as end checks and
  setup, read the truth.** A pack can override either for a single read.
- **Both the true answer and the shown answer are logged,** with who or what chose it.

## Consequences

- A new "registers as" role works with every existing ability without changing them.
- Visibility can be tested at one boundary, the knowledge layer.
- Every ability that reads a fact pays for the extra step, and authors must learn the difference.

## Alternatives considered

- **One state with hidden fields.** Simpler, but every ability would have to handle false
  appearances itself, and a forgotten filter would be a leak.
