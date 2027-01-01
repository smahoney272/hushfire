# 0084. Spreading teams around

- Status: Accepted
- Date: 2026-12-26

## Context

In a group that plays often, chance can put the same person on the same team several games running. [Game model section 7b](../design/game-model.md#7b-setups-and-dealing) lets a group lower that chance.
Remembering what team people were on is new, and any leaning in the deal could tell the table something, as [ADR 0082](0082-preferences-in-the-deal.md) covers for what players would rather be dealt.

## Decision

- **Whoever opens an online room chooses,** and it's off unless they do. Everyone in the lobby is told, because someone who knows could otherwise read more into the deal than the rest.
- **It uses the deal's own weighing from ADR 0082.** Of the ways to seat the roles already drawn, one is half as likely for every player it puts on the team they were last on. What a player would rather be
  dealt counts for twice as much. Which roles are in play has nothing to do with it.
- **Only the last game counts.** It's enough to break up a run, and a longer memory would make the next deal easier to guess.
- **"Last" is in this room, or, for someone signed in, in another room of the same space or group that also does this,** whichever was later. A group usually opens a new room each time it meets. A private room
  counts only its own games.
- **The team is kept only in rooms that do this, and only once the game is over.** It's deleted with the room and is in the player's data download. No screen shows it, and the Narrator isn't told of a repeat.
- **It's saved with the game,** like wishes, because the same seed and settings always have to give the same deal.

## Consequences

- Someone who remembers who was a werewolf last time knows those players are a little less likely to be one now. That's what the group has asked for, and it stays far from certain.
- A game that's ended early counts, since people had seen their roles.
- Teams are compared by identifier, so a different game with different teams changes nothing.
- An in-person game does it too, since `RUN7d`. The Narrator's device links players by the names typed in, and remembers their last teams only until the page is closed, so it's offered from
  the second game of an evening. The Narrator is asked to tell everyone, since no lobby does.

## Alternatives considered

- **On for every room.** Simpler, but it changes the odds for people who didn't ask, and keeps something about them.
- **Counting several games back.** Fairer over an evening, and easier to predict from.
- **Spreading roles as well as teams.** Most roles have one holder, so a repeat is already rare.
