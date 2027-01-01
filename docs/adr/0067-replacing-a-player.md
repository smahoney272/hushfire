# 0067. Replacing a player who's gone

- Status: Accepted
- Date: 2026-12-26

## Context

When a player left for good, the Narrator could only take their seat out of the game or play on round it.
[Engine section 7](../design/engine.md#7-disconnects-pauses-and-handover) wants the seat offered to a replacement first, who takes
over what that player knew. Someone who joins during a game already waits for the Narrator to seat them
([ADR 0035](0035-room-seats.md)).

## Decision

- **The Narrator gives a seat to someone who's waiting,** and chooses who. Nothing happens by itself in a game a Narrator runs.
- **Only while the player in it isn't connected.** Nobody can be pushed out of a seat they're playing in.
- **The seat keeps everything:** its role, its votes, and all it's been told, which the new player now sees. The game itself doesn't
  change, so its log has nothing about it. Who holds a seat is the room's to know.
- **Whoever held it waits,** if they come back. They see only the public table, and the Narrator can seat them again.
- **A full room lets someone in to take a gone player's place.** The people who've gone are still kept, so there's a limit: twice
  as many players as the game takes.
- **The new player sees no chat from before they took the seat,** as with any channel someone joins
  ([ADR 0064](0064-chat-in-rooms.md)).

## Consequences

- Everyone sees the new name in the seat, and the story so far uses it for what the seat did before.
- Undo doesn't bring the old player back. The Narrator can give them the seat again once the new player has gone.
- At night nobody is shown as away, so that a wake never looks like a lost connection. The Narrator can't choose the seat until
  morning.
- Someone who's been replaced still knows what they knew. The Narrator should think twice before seating them again.

## Alternatives considered

- **Taking the seat out and adding a new one.** It works today, but the new player has none of what the old one
  knew, and rules that count seats see one leave and another join.
- **Recording it in the game's log.** Replays would show it, but the log holds no people, only seats, so that it can be kept after
  the people in it are forgotten ([ADR 0014](0014-seats-and-retention.md)).
