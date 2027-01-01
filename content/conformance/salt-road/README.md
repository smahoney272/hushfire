# Salt Road

Conformance content for the team missions family (`docs/design/game-coverage.md`): a caravan
crosses the desert in five stages, and some of those on the road are raiders who want it to fail.
For 5 to 10 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- The lead goes round the table, and each stage's team has its own size, by how many are playing.
- Everyone votes on the team at once. Five teams turned down in a row lose the crossing.
- A team helps or harms in secret, and the table learns only how many did each. The fourth stage
  needs two harms to be lost with seven players or more.
- The star-reader knows the raiders, except the sand-ghost. After three safe stages the raiders
  name who they think the star-reader is, and win after all if they're right.
- A spyglass goes from player to player after some stages. Whoever holds it learns one player's
  side and hands it to them.

Its scenarios are in `crates/hushfire-scenario/games/salt-road-crossing/`.

## Releases

### 0.1.0

- The first version.
