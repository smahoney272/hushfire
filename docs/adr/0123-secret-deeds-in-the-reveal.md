# 0123. The end-of-game reveal says what players did in secret

- Status: Accepted
- Date: 2026-12-29

## Context

The reveal ([ADR 0079](0079-the-end-of-game-reveal.md)) says who each player was, when they died and what they were told. In a game of team missions,
what people ask first is who harmed which mission, and it couldn't say ([ADR 0115](0115-team-missions.md)). Only modules know which of their events
hold something a player did.

## Decision

- **Each module says which of its events hold a secret deed, and puts it in words.** By default none do, so nothing new is revealed by accident.
- **The engine asks only once the game is revealed,** behind the same check as the rest of the reveal, and keeps to the events that still stand after
  any correction.
- **Missions are the first to use it.** Whoever harmed one is named. The reveal doesn't list whoever helped, because everyone else did.
- **A deed never holds words that someone wrote,** as the rest of the reveal doesn't.

## Consequences

- The screen format has a new optional field, so its version stays the same.
- Other modules can add their own, such as who claimed a card they didn't have.
- What each player did comes after what happened to them, and not mixed in by time.

## Alternatives considered

- **Showing everyone the Narrator's story once the game ends.** ADR 0079 turned this down: it would show things that were never meant for the table.
- **Telling the table with an event at the end.** The module that knows isn't running then, and a game can end in any phase.
