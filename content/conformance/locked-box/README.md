# Locked Box

Conformance content for the restricted clue-giver family (`docs/design/game-coverage.md`): one player knows what's in the box, and may answer only yes, no, maybe or close.
For 4 to 8 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- The keeper can't write to the table. They have fifteen answers in all, and one “close”.
- The guessers have five minutes, or until the answers run out. If the box stays shut, nobody wins.
- The confidant knows the word too, and nobody else is told that they do.
- Once the box is open, a vote looks for the confidant. The guessers win if they find them, and the confidant wins if not.

Its scenarios are in `crates/hushfire-scenario/games/locked-box-attic/`.

## Releases

### 0.1.0

- The first version.
