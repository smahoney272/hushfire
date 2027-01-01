# Fenlight

Conformance content for the engine: a marsh village where lights lure people into the mire. It
isn't a game instances offer by default. Each character combines Narrator-led mechanics under
original names and wording (see `CONTENT_POLICY.md`).

It has three scripts, which are its setups: _Low Tide_, _Long Night_ and _Mistfall_. They share the teams, the
categories and one phase plan, to which _Long Night_ adds a phase of its own for the Powder-keg's
game. The night order lists every script's characters, and a step whose
character isn't on the script being played is left out, so each script's night has only its own
slots. Day actions are offered only to players who hold them.

- `pack.yaml`: the teams `lantern` and `mire`, the categories `warden`, `wanderer`, `thrall` and
  `wisp`, and the phase plan: a hand-dealt setup, then nights and days, with day actions, such as
  the Harpooner's, usable at any time by day. A death by day, or a day action that decides the
  game, such as calling out the mire, is checked at once. The vote counts what abilities grant
  the dead, so a tolled Tollbearer nominates and votes.
- `roles/`: every character of both scripts, _Long Night_'s two travellers, and their abilities.
- `rules/`: abilities nobody starts with, such as the thralls' guess at the stray; the false
  answers a poisoned compass-woman can be given; _Long Night_'s interaction rules, which the
  game holds and which do nothing unless the characters they name are in play; and what everyone
  is told of the Powder-keg's game.
- `setups/low-tide.yaml`: the _Low Tide_ script for 5 to 10 players, with what thralls and the
  wisp learn, the wisp's bluffs, the sleepwalker's belief and the lanternkeeper's decoy.
- `setups/long-night.yaml`: the _Long Night_ script, for 5 to 10 players, with what thralls and
  the wisp learn and the wisp's bluffs, its travellers, the phase where the Powder-keg's game is
  played, and the interaction rules its role sheet shows everyone.
- `setups/mistfall.yaml`: the _Mistfall_ script, for 5 to 7 players, where the dead keep watch
  and some deaths go unseen, with what thralls and the wisp learn and the wisp's bluffs.
- `i18n/en.ftl`: every word players read, with _Long Night_'s and _Mistfall_'s own wording in
  sections of their own.

## Registration

A character that "may register" as another kind doesn't change how it looks once for the game.
Each check that it can fool asks the Narrator, so the Narrator decides check by check. With no
Narrator choosing, the answer is the truth.

## What the Narrator keeps

Some of _Long Night_ is the Narrator's to say and decide, with the Narrator's tools to keep it: the
Understudy's and the Feverling's madness, in the madness ledger; the Well-speaker's statements and
advice, said aloud and kept with the statement verdicts; the thrall ability the Feverling's death
gives the Narrator, except the Powder-keg's, which the game asks the Narrator to give to a living
thrall or to nobody; and whatever the Bargainer's granted wish takes. The game records that the
Bargainer wished and whether it was granted. Once the Narrator has done what the wish takes, they
may write down the wish and what they did, a note only they see.

The Bargainer's secret votes are the game's, not the Narrator's. Each night it chooses whether the
next day's votes are secret, and as that day's voting starts everyone is told that they are. A
Bargainer that's drunk, poisoned or dead by then doesn't make them secret.

The Powder-keg's game is half the game's and half the Narrator's. When it's executed, it doesn't
die: everyone is told its fuse is lit, and _Long Night_ goes to a phase of its own, `powder`,
which _Low Tide_ doesn't have. There the Narrator starts a game of hands between it and whoever
nominated it, with the secret choices tool. Winning, it lives, and the day ends without an
execution. Losing, it dies, and so do all but three of the living. The Narrator chooses the three,
with three drawn at random filled in for them to keep or change; nobody dies until they do. The
Narrator then starts a countdown for those three, and whoever is pointed at most dies too, or
nobody on a tie. The game then goes on to dusk. A drunk or poisoned Powder-keg is executed like anyone.

## Travellers

_Long Night_ has two travellers, in the category `traveller`: drop-in roles the Narrator gives to
players who join mid-game, on the side the Narrator chooses. The table is told which traveller a
player is, never their side. A traveller's night turn starts from the next night, and its day
actions from the next day.

- The **Peddler** offers a player a trade each night. If they agree, it learns their role, and the
  Narrator decides whether both die. Once a day it may pick a living neighbour, who dies if its
  other living neighbour agrees.
- The **Hangman's mate** may nominate once more after the day's first execution. While it lives,
  nobody else living votes, and one vote is enough.

For them, _Long Night_ changes the shared plan in three ways. Anyone may call for a traveller's exile,
which passes with support from at least half the table. The end checks leave travellers out, so
they count towards neither side's win. And the day ends when the day's voting does, not at its
first execution. _Low Tide_ is unchanged.

Scenarios that play each script are in `crates/hushfire-scenario/games/low-tide/scenarios/` and
`crates/hushfire-scenario/games/long-night/scenarios/`.

## Mistfall: the dead, and deaths nobody sees

_Mistfall_ plays the dead at night and by day, and hidden deaths
([ADR 0040](../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)). The Vigil-keeper's ability
works while it's dead (`dead-ok`), so the night still wakes it once the table knows it died. The
Mudlark hears `death-told`, raised when it learns it died rather than when it did, and its cry is
a day action that works while dead. Anyone may be named, the living and the dead alike, so what
it's offered tells it nothing about deaths the table wasn't told of. The Mist-weaver's victims die
with `hidden: true`: the table and the victim go on seeing them alive, and their abilities fail.
Lifting the mist (`reveal-deaths`), drowning the victim or the end of the game tells everyone.

It also plays two Narrators, one who lies
([ADR 0041](../../../docs/adr/0041-two-narrators-as-a-game-rule.md)). The pack's night and day
have the `narrators` module with `in-play: false`, and _Mistfall_ turns it on for its games
(ADR 0036). Every player asks Narrator 1, who tells the truth, until they choose otherwise, at
night or by day, in front of everyone. What a player's character learns while they ask the liar is
false, and the Narrator picks the false answer. The Narrator may swap the two once, in secret.
