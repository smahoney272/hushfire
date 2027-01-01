# 0086. Rules for a room's chat

- Status: Accepted
- Date: 2026-12-26

## Context

[Table section 3](../design/table.md#3-text-channels) wants slow mode, and a word filter that rooms only for adults can turn on.
[ADR 0064](0064-chat-in-rooms.md) has a fixed limit on how fast anyone writes, and checks words only where minors can join.

## Decision

- **Whoever leads the room chooses:** the Narrator, or the host where the rules run the game. A co-Narrator doesn't. The
  rules can change at any time, in the lobby or during a game, and last as long as the room.
- **Everyone in the room is told what's chosen,** beside the chat. Someone whose message isn't sent is told which rule stopped it.
- **Slow mode is a wait for each person,** from one second to an hour, between messages that other players can read, whichever
  channel they're in. The screen offers a few lengths.
  - What someone writes privately to the Narrator never waits, as with muting.
  - Whoever runs the room never waits.
  - The wait isn't kept when the server restarts.
- **The word filter is the same one names use.** Where minors can join it's always on, and nobody can turn it off. In a room
  only for adults it's off until it's chosen.

## Consequences

- Turning the filter on doesn't look back at what's already written.
- A game with a short discussion and a long wait could leave someone unable to answer. That's the Narrator's to judge, and turning
  slow mode off counts at once.

## Alternatives considered

- **A wait for each channel.** Someone in three channels could write three times as much as someone in one, and everyone can see
  only the square.
- **Setting it when the room opens.** Nobody knows how a table talks until it does.
- **Letting an instance turn the filter on everywhere.** It may come with the safety settings. This one is the table's choice.
