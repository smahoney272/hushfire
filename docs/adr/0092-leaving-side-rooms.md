# 0092. Calling people back from side rooms

- Status: Accepted
- Date: 2026-12-27

## Context

[ADR 0091](0091-side-rooms.md) gave games side rooms. The [design](../design/table.md#2-rooms-whispers-and-private-wakes) also asks
for a warning before everyone goes back, a record of who talked with whom, and a way for a player to turn someone down without
blocking them.

## Decision

- **Calling everyone back gives them ten seconds.** Everyone is told, and nobody can start a side room meanwhile. The Narrator can
  send them back at once.
- **Everyone can see who has talked with whom,** for how long and on which day. It holds only what everyone could see at the
  time, so there's no setting for it: a player who wrote it down would have the same list. A talk counts from when there are two
  people in a room until there's only one.
- **A player can turn someone down for the rest of the game.** They don't hear that player ask or knock, and the player is told
  nothing, as with a block. It ends with the game, and changes nothing else between them.
- **The list and who's been turned down are kept with the rooms,** outside the game's log, so a server that restarts forgets them.

## Consequences

- Someone who's been turned down can still walk through an open door, as someone who's blocked can.
- The list keeps the last hundred talks.
- Night still ends side rooms at once. The Narrator can call everyone back first.

## Alternatives considered

- **A setting to hide the list.** It would favour players with a good memory or a notepad, and hide nothing.
- **Telling someone they've been turned down.** It invites an argument, and people would put up with a talk they don't want instead.
