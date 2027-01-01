# 0012. Who runs the game, online and in person

- Status: Accepted
- Date: 2026-12-16

## Context

Online games need a referee no player controls. In-person games must survive a venue with no
internet. Details are in [engine section 2](../design/engine.md#2-who-runs-the-game).

## Decision

- **Online, the server is the authority.** Clients predict, and the server's result is final.
- **In person, the Narrator's device is the authority.** It runs the same engine, works offline,
  and uses the server only to reach players' phones and to back up the log.
- **There is one authority at a time,** recorded in the log with a number that rises at every
  handover. A replaced device becomes read-only.
- **A host in a game without a Narrator** sees only what a player sees.

## Consequences

- One engine serves both, so the rules can't differ between them.
- In person, the Narrator's device holds the whole truth. They already see all of it.
- If that device is lost, the game resumes from the last backup, so unsynced steps can be lost.

## Alternatives considered

- **The server always runs the game.** One path to build, but in-person games would stop when the
  connection does.
- **Devices agree between themselves.** No single point of failure, but players' devices would
  hold hidden information.
