# 0098. Rooms without aids

- Status: Accepted
- Date: 2026-12-27

## Context

[table.md section 6](../design/table.md#6-aids-for-narrators-and-players) makes every aid a setting, so that a group who'd rather
remember can play without notes. It also lets a player add their notes to the reveal, and
[ADR 0097](0097-notes-stay-on-the-device.md) keeps those notes off the server until they choose to.

## Decision

- **Whoever opens an online room chooses which aids its players do without:** their notes and marks, and the list of who claims
  what. All are on unless turned off. Like the room's rule changes, the choice is fixed when the room opens, and the lobby says so
  before anyone plays.
- **It's what the app offers, and not a rule.** The room tells each screen what to leave out. Nobody can be stopped from
  using paper.
- **What only the Narrator sees is the Narrator's choice,** kept on their device: whether hints about what doesn't agree are shown.
- **Notes are shared as a message in the room's chat,** once the game is over. The player reads and changes the words first. They go
  through the same checks, limits, reports and deletion as any message, and nothing new is stored.

## Consequences

- Someone who can't write in the room's chat can't share their notes.
- Notes longer than a message have to be cut down.
- Aids added later, such as a history of votes, join the same list.
- An in-person game's phones are told the same way, and the in-person setup offers the choice too.

## Alternatives considered

- **Part of the reveal itself.** It would need its own checks, storage, reports and removal, all of which chat has.
- **A setting each player makes.** They can already leave notes alone. The point is that nobody at the table has them.
- **Letting it change between games.** People agreed to join a room as it was, and notes taken in good faith would vanish.
