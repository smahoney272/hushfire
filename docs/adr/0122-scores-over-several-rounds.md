# 0122. Scores over several rounds are kept inside one game

- Status: Accepted
- Date: 2026-12-29

## Context

Some games are short, and are played for several rounds with points carried from one to the next, such as questioning games and word games
([game-coverage.md](../design/game-coverage.md), `FAM1`). A plan can already loop, but nothing kept points, brought back whoever was out, or said
when to stop.

## Decision

- **A module, `scores`, runs in a phase after each round.** It gives points for the events of that round, such as a team winning it, and
  publishes `match-won` or `next-round` for the plan to act on.
- **A match ends at a number of points, after a number of rounds, or at whichever comes first.** Whoever has the most wins, and a tie is shared.
- **Everyone who's out comes back for the next round.** It's a fresh start and not an ability, so abilities don't hear anyone come back to life.
- **Roles are dealt once a game.** A game that needs new sides each round deals them with the `cards` module, whose cards can move a player to a
  team ([ADR 0120](0120-staged-dealing.md)). The compiler refuses a next round that goes straight back to `setup`.
- **Points are public,** so a pack decides what they give away: points for a team say who was on it.
- **A result an ability declares counts for its round only,** and the table stops showing a round's winner once it's scored.

## Consequences

- A match is one game: one log, one room and one replay.
- Nothing else is reset. Markers, tracks and cards stay unless the pack clears them. A track can go back to nothing on `round-scored`.
- A table that wants new roles plays another game, and its points don't carry over.

## Alternatives considered

- **Going back to `setup` for each round.** Players and the table would keep what they learned about the last round's roles, and modules that read
  the whole game would mix the rounds up. Every module would need to know about rounds.
- **A match made of several games.** It would allow new roles, but the room would have to keep the points, and in-person play too. It can still
  come, and packs written for this module wouldn't change.
