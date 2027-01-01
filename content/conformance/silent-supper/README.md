# Silent Supper

Conformance content for the restricted communication family (`docs/design/game-coverage.md`): somebody spoiled the supper, and the only one who saw it is a mime.
For 6 to 8 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- The spoiler secretly picks a way and a trace from the cards in front of them. Only the mime learns which. The taster and the scullion learn only who.
- The mime can't write to the table or accuse anyone. They can place one marker on each of two tiles a course, and on the last course move an earlier one.
- Everyone else has one accusation for the whole game: a player, a way and a trace. A wrong one doesn't say which part was wrong.
- A spoiler who is found still wins by pointing out the scullion.
- The game ends after three courses, or once everyone has accused wrongly.

Its scenarios are in `crates/hushfire-scenario/games/silent-supper-three-courses/`.

## Releases

### 0.1.0

- The first version.
