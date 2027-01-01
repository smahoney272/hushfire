# Gaslight Row

Conformance content for the automated priority resolution family (`docs/design/game-coverage.md`):
a foggy street where everyone acts at once by night, and the rules alone settle what came of it.
For 7 to 12 players.

It isn't a game instances offer by default. Names, wording and setting are original
(see `CONTENT_POLICY.md`).

## What it tests

- Every role chooses at the same time. What they do happens in order of priority, from the cabman
  to the watchman.
- Attacks have a strength and players a defence. The syndicate's attack is 1, a fire's 3, the
  ringleader's bodyguards 1, a physician's care 2 and the lock-up's walls 3.
- The turnkey stops whatever a player would do. The ringleader is immune to that, but not to being
  held by the constable.
- The cabman sends whoever comes for one player to another. They aren't told: the inspector still
  thinks they looked into the player they chose. The watchman sees who really came to a door.
- The constable talks all night with whoever they hold, without a name. The bell-ringer talks with
  the dead, and the syndicate and the chapel each among themselves. Everyone sees who whispers to
  whom.
- Trials have a defence and a judgement.
- The preacher wins others over, and the firebug and the mountebank each win alone: one by fire,
  the other by being convicted.
- Everyone can keep a will, which is read out once they're dead. The syndicate can leave a note on
  whoever they kill. The forger's papers put the forger's words in place of a player's will, and a
  fire burns it.
- The Narrator can deafen a player, who then hears and reads nothing the others say.

Its scenarios are in `crates/hushfire-scenario/games/gaslight-row-long-fog/`.

## Releases

### 0.2.0

- Wills, the syndicate's notes, and what the forger and the firebug do to a will.
- Players the Narrator deafens.

### 0.1.0

- The first version.
