# Parted Decks

Conformance content for the split rooms family (`docs/design/game-coverage.md`): a night ferry whose two decks can't hear each other, and which swaps passengers as the storm comes in.
For 6 to 10 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Each deck has a text channel that only the players on it now can read. It follows them when they cross.
- Each deck has a helm. More than half of a deck can give it to somebody else at any time.
- After each hour the two helms pick somebody to send over, and neither learns the other's pick until both have chosen.
- Two players on a deck can show each other their side or their card, if the other agrees. Nobody else is told.
- The hours get shorter: three minutes, two, and then one.
- The gale wins if the storm-caller lands on the captain's deck, and the harbour wins if not.

Online voice doesn't follow the decks here: this pack tests the text channels.

Its scenarios are in `crates/hushfire-scenario/games/parted-decks-night-ferry/`.

## Releases

### 0.1.0

- The first version.
