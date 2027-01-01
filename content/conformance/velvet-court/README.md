# Velvet Court

Conformance content for the bluff and challenge family (`docs/design/game-coverage.md`): guests at
a masked court say which masks they hold, truly or not, and try to be the last with one left. For
3 to 6 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Two hidden masks each, from a deck that masks go back into.
- A claim that anyone can challenge, a block that claims a mask of its own, and a challenge to the
  block.
- Whoever loses a challenge turns a mask of their choice face up. Whoever proves a claim swaps the
  mask they showed for a new one.
- Coins that actions gain, take and cost, and an action you have to take once you have ten.
- Drawing two masks and putting two back, and a look at one of another player's masks.

Everyone is on one team, `guests`, and the point given at the end says which of them won.

Ten turns in a row that nobody takes end the party with no winner, so a game everyone has left
doesn't go on for ever.

Its scenarios are in `crates/hushfire-scenario/games/velvet-court-soiree/`.

## Releases

### 0.1.0

- The first version.
