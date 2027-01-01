# Moonlit Ball

Conformance content for the secret swaps family (`docs/design/game-coverage.md`): everyone wears a mask, nobody is sure which, and claiming to be somebody pays only if nobody can prove otherwise.
For 4 to 6 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- A player can slip behind the curtain with somebody and swap masks, or only pretend to. The table sees the same thing either way, and neither player is told which mask they have now.
- A player can spend their turn looking at their own mask.
- A claim to be somebody pays if it stands. Anyone can doubt it, and whoever was wrong loses a point.
- A claim nobody doubts is paid without anyone learning whether it was true.
- The first to six points wins.

Its scenarios are in `crates/hushfire-scenario/games/moonlit-ball-midnight/`.

## Releases

### 0.1.0

- The first version.
