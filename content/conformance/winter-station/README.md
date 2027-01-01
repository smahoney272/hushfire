# Winter Station

Conformance content for the light family of traitors in a cooperative game (`docs/design/game-
coverage.md`): a station crew tries to last the winter, and one of them isn't who they were. For 5
to 8 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Everyone who goes out on a repair helps or harms in secret, and only the totals are shown.
- After the first failure the hollow one turns another player to its side. The two learn of each
  other, and the table learns only that somebody was turned.
- The crew votes to examine someone. Only the players on either side of them learn which side
  they're on.
- A second loyalty card is dealt to everyone after the third repair, and one of the eight turns
  whoever gets it. With fewer than eight players it may turn nobody.

Its scenarios are in `crates/hushfire-scenario/games/winter-station-long-dark/`.

## Releases

### 0.1.0

- The first version.
