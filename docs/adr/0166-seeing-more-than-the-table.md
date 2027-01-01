# 0166. Seeing more than the table while watching

- Status: Accepted
- Date: 2026-12-31

## Context

[engine.md section 9](../design/engine.md#9-spectators) has four levels for people who watch. [ADR 0096](0096-watching-a-room.md) built the public one. The others are following a player, the truth on a delay, and the truth live for people the Narrator names. Following is delayed unless the game says otherwise, and rooms joined only by a link are watched with public facts only ([screen-format section 1](../design/screen-format.md#viewers-without-a-seat)).

## Decision

- **Only a room in a space or group, listed games included, has any of this,** and only while people can watch it.
- **Following takes the player's yes.** Whoever leads the room lets people ask. The player is told who's asking and can say no, say nothing, or stop them later, and nobody asks the same player again after a no. A yes lasts for one game, and ends if the delay is shortened or taken away.
- **What a follower sees is that player's view of the game,** and nothing of their messages, side rooms or notes. They can answer nothing.
- **The delay is five minutes, and whoever leads can choose another.** They can let followers see it live, which says why that's only for people they trust.
- **The truth is shown to one person at a time, by name,** on the delay or live. Everyone in the room is told that someone sees everything, but not who.
- **Nobody is shown the truth in a game that the rules run.** Whoever leads it is a player, and could be watching from another device.
- **The truth on a delay is for streams,** so it's closed while someone under 18 is in the game, as [broadcasting](0049-protections-for-minors.md) is.
- **The delayed game is built from the log up to then,** as a game of its own that never holds anything newer. Its timers are moved by the delay to match. Until the delay has passed, someone sees the public table.
- **Nothing is kept.** After a restart everyone watching is back to the public table until they're let in again.
- **An overlay shows roles only to someone shown the truth on a delay.** Someone shown it live gets the public one.

## Consequences

- A player's team doesn't agree to their being followed, and is told only that it's possible.
- The chat in the square, and who's connected, aren't delayed. They're public, and someone who sees the game late may read about something before they see it.
- Roles rarely change, so a delay protects what's happening and not who's who. Someone shown the truth has to be trusted with it.
- Someone refused the truth on a delay can work out that someone under 18 is in the game, as with any broadcast.
- Each new thing in the log is replayed once more while someone sees it late.

## Alternatives considered

- **Holding back live updates for five minutes.** A mistake in the timer would send the truth early.
- **A link of its own for the delayed truth.** Whoever had it could pass it to a player, and nobody would see who came.
- **Keeping it in the database.** It would outlast a yes that was given for one evening.
