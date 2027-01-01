# Guild Hall

Conformance content for the secret government family (`docs/design/game-coverage.md`): a town
council passes decrees, some of them written by smugglers. For 5 to 10 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- The speaker's chair goes round, except for one special sitting where the speaker says who has it
  next.
- The speaker nominates a clerk, who can't be whoever just served. Everyone votes at once, and
  sees the votes together.
- Three clerks turned down in a row, and the top decree passes unread.
- The speaker draws three decrees and puts one aside, and the clerk passes one of the other two.
  Nobody else sees them.
- Crooked decrees give powers, which come sooner with more players: a look at someone's side, the
  next decree, the special sitting and banishing someone.
- After five crooked decrees the two can agree to throw both decrees out.
- A side wins by its decrees, by banishing the kingpin, or by making the kingpin clerk after three
  crooked ones.
- The kingpin knows the fixers only with six players or fewer.

The power to look ahead shows one decree, not three. A list that an ability tells drops repeats,
so three decrees with two the same would come out as two.

Its scenarios are in `crates/hushfire-scenario/games/guild-hall-council/`.

## Releases

### 0.1.0

- The first version.
