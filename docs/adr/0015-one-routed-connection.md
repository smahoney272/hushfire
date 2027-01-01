# 0015. One routed connection per game

- Status: Accepted
- Date: 2026-12-16

## Context

Players move between the square, rooms, whispers and hidden wakes. Joining and leaving separate
calls is slow, and others can notice it. Details are in
[table section 1](../design/table.md#1-voice-text-and-routing).

## Decision

- **Everyone keeps one voice and text connection for the whole game.**
- **The engine builds the routing table** from game state: who hears, sees and reads whom. The
  server applies it. [ADR 0106](0106-two-tracks-each.md) says how, with LiveKit.
- **Routing has visibility tests like any projection,** and a routing bug is a security bug.

## Consequences

- Moving between rooms is instant and can't be detected by others.
- Each listener receives only the tracks they may hear, so bandwidth matches separate rooms.
- A voice provider must let the server control who receives what. Discord can't, so private things
  stay in text there.

## Alternatives considered

- **A separate call for each room.** Simpler routing, but reconnecting is slow and gives wakes
  away.
