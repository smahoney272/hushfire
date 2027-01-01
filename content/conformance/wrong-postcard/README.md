# Wrong Postcard

Conformance content for the secret word and questioning family (`docs/design/game-coverage.md`): everyone but one player has a card from the same place, and nobody may say where.
For 4 to 8 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Everyone but the stranger learns the place. The stranger learns only that their card is blank.
- Whoever was asked a question asks the next one.
- An accusation stops the questions for a poll, and they go on from where they were if it fails.
- The stranger can stop everything to say where the cards are from. Right or wrong, that ends the round.
- When the questions run out, a last vote picks somebody.
- Each round has a new place and a new stranger, and points add up over the match.

Its scenarios are in `crates/hushfire-scenario/games/wrong-postcard-letters/`.

## Releases

### 0.1.0

- The first version.
