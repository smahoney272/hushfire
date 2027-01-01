# 0094. The Narrator's private talks with several players

- Status: Accepted
- Date: 2026-12-27

## Context

The [design](../design/table.md#2-rooms-whispers-and-private-wakes) has a Narrator take players aside, several at once if they like,
without anything on another player's screen showing it. Each player already has a line of their own with the Narrator
([ADR 0064](0064-chat-in-rooms.md)), so what's missing is a talk that several share.

## Decision

- **The Narrator starts a talk by choosing two players or more.** Those players see who else is in it, and everyone in it can write.
  It works in any game with a Narrator, by day or night, whether a player is alive or dead, and packs declare nothing for it.
- **A talk is a channel that only those in it and the Narrator are told of.** Nobody else is sent anything when it starts, is written
  in or ends. A test compares everything the others are sent before and after.
- **It's known by its players.** Choosing the same ones again goes on with the talk they had, with what was said in it.
- **The Narrator ends it and can go on with it.** Once it's over, those in it can still read it.
- **A muted player can't write in one,** as others read it. They still have their own line.
- **Blocks don't keep players out of one,** as in a team's channel: the Narrator chose them, and reads everything.

## Consequences

- When a room is opened again after a restart, its talks are over until the Narrator goes on with them. One that nothing was written
  in is forgotten.
- A player who's reading a talk may answer slowly in the square. The screen can't hide that, as a real table can't.

## Alternatives considered

- **Side rooms the others can't see.** Side rooms move a player out of the square and are made to be seen, so every rule about them
  would need an exception.
- **Sending the same words to each player's own line.** Players couldn't answer each other.
- **A number for each talk.** The numbers would tell a player how many other talks there had been.
