# 0179. When a game without a Narrator goes wrong

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0071](0071-rooms-without-a-narrator.md) lets the rules run a room's games, and left two things open. When a player has gone for good, the host has to notice and choose who takes their seat. And nobody can correct a mistake, because whoever hosts is playing. [Engine sections 6 and 7](../design/engine.md) want the seat offered after a time the setup sets, and a space's moderators to be able to correct a game, with the players told and an entry in the audit log.

## Decision

### A gone player's seat

- **It's offered to everyone who's waiting, and the first to take it has it.** They take over the seat as in [ADR 0067](0067-replacing-a-player.md), and nobody is put in one without choosing to be.
- **After two minutes, or as many as the setup says** with `offers-seats-after`. The host can still give it away sooner.
- **Not at night,** when nobody is shown as gone, and not if the player comes back first.
- **Only the seats of players the table sees as alive.** The host can still give away a dead player's.
- **Only in games the rules run.** A Narrator chooses, as before.

### Putting a game right

- **Anyone who can moderate the space or group the room is in can do it,** from inside the room, unless they've played in that game. A private room has no such moderators.
- **They're shown nothing hidden.** They see what anyone watching sees, so the promise that nobody has a Narrator's view of such a game still holds. That limits what they can do to going back to when a day or night began, and marking a player dead or alive.
- **They have to say why,** in up to 200 characters. Everyone in the room is told what was done, why, and that a moderator did it, but not which one. The space's audit log has who.
- **Not once the game is over.** Everyone has been shown everything by then.

## Consequences

- Players who go back to when a night began still know what they learned in it. The rules can't undo that, so the moderator has to judge whether going on is fair.
- A moderator can't correct a role or something a player was told, because they don't know either. Ending the game is the way out of that.
- What was last put right is shown until the game ends or the server restarts.
- Whoever can moderate can use this to help a friend win. The reason, the notice and the audit log are what stand against that.

## Alternatives considered

- **Offering the seat to one person at a time, in the order they came.** It's fairer, and slower while everyone else waits for a player.
- **Giving the seat to the first who waits without asking.** They may have walked away too.
- **Showing the moderator everything,** as a Narrator sees it. They could correct anything, but anyone in a space's team could then look into any game there.
- **A vote of the players to go back.** They'd have to agree on what went wrong while hiding what they know.
