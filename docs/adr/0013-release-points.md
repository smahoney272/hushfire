# 0013. Information is delivered at release points

- Status: Accepted
- Date: 2026-12-16

## Context

When a player receives something can reveal as much as what it says. A fast result suggests nobody
changed it, and an early wake suggests a role is in play. Details are in
[engine section 4](../design/engine.md#4-when-information-arrives).

## Decision

- **Results are held until a release point.** The schedule is built only from public facts: the
  role list, the setup and the number of seats.
- **Every player's night has the same shape,** with padded slots for players with nothing to do
  and for listed roles that aren't in play.
- **A property test** checks that the schedule is the same whatever the hidden state.

## Consequences

- The engine causes no timing leaks.
- Nights are longer than they strictly need to be.
- A Narrator who takes a long time over a decision can still make a night run long. Planning ahead
  and a minimum night length reduce this.

## Alternatives considered

- **Send results as soon as they're ready.** Faster nights, but timing becomes a way to read the
  game.
- **Add random delays.** Easy to build, but patterns still show over several nights.
