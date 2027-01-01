# 0035. A room keeps who holds each seat

- Status: Accepted
- Date: 2026-12-19

## Context

An online room seats its players when a game starts, in the order they sit in the lobby, and
works out who holds which seat from that order whenever it's opened again. The game's seats never
change, so that's enough.

Seats can now join, leave and move mid-game ([ADR 0033](0033-seats-join-leave-and-move.md)). A
seat that joins is numbered after every seat the game has had, and a seat that leaves keeps its
number unused, so seat numbers stop matching places at the table. Rooms refuse these changes
until they can seat a person mid-game. Here's how they do:

- Someone who follows the invite link while a game is played waits. They see the room's people
  and the public table, as a watcher does.
- The Narrator seats people from that waiting list, choosing where each sits.

A room that's opened again, on another server or after a restart, has to know who holds each seat,
and who's waiting.

## Decision

- **`room_people` gains a nullable `seat`:** the seat the person holds in the game being played.
  It's empty for the Narrator, for everyone in the lobby, and for anyone waiting to be seated. No
  two people in a room hold the same seat.
- **Starting a game writes everyone's seat,** in the order they sit, as seats are numbered now.
  Going back to the lobby clears them all.
- **A room that's opened again reads each seat from its row,** not from the order people sit in.
- **Rooms already playing when the migration runs are given seats** in the order their players
  sit, which is the order they were seated in.
- **It's deleted with the room,** like everything else in it
  ([ADR 0014](0014-seats-and-retention.md)). A seat number says nothing about a person that the
  room doesn't already hold.

Seating someone from the waiting list, and taking a seat away, come next, in their own change.

## Consequences

- Who holds a seat no longer depends on where people sit, so the Narrator can seat a newcomer
  anywhere, and a seat can be moved, without renumbering anyone.
- Someone can be in a room without a seat while a game is played. The room already treats a
  person without a seat as a watcher of the public table.
- Every query on `room_people` stays scoped to its tenant, and its row-level security covers the
  new column.

## Alternatives considered

- **Keeping seats in memory only.** A restart, or another server taking over the room, would lose
  who joined mid-game, and the log alone can't say which person holds a seat that joined.
- **A table of seats of its own.** That's one more table to delete with the room and to scope to
  a tenant, for one number per person.
