# 0080. Game modifiers

- Status: Accepted
- Date: 2026-12-26

## Context

Groups play the same game with their own rules: votes in secret, or only the dead player's side told. Without support, each variant would be another setup, and every pair of variants one more. The
[game model](../design/game-model.md#7-special-cases) promises rule changes for the whole game that people turn on when they start it.

## Decision

- **A modifier is a file in a pack,** `modifiers/<id>.yaml`, that changes settings of the modules its phases already run. That's the way setups, and games without a Narrator
  ([ADR 0070](0070-games-without-a-narrator.md)), change them already. A modifier's settings go over all the others.
- **Each has a name and says what it does,** in the pack's text. A pack whose modifier has either missing doesn't compile.
- **Two that change the same setting have to exclude each other.** Otherwise the outcome would depend on an order nobody chose. A pack that leaves it out is refused.
- **Every modifier is checked with every setup it's for, alone and with each other one:** the modules accept the settings, and a game without a Narrator can still end each of its phases. Modifiers played
  together never share a setting, so pairs are enough.
- **They're chosen before the game starts, and stay.** They're saved with the game, and everyone can see them, on the role sheet and in the game.
- **Adding one is a minor release. Changing or removing one is major,** as it is for a setup's flow.

## Consequences

- Folk Werewolf and Folk Mafia offer secret ballots, telling only the side of the dead, and nights of a steady length. Werewolf can also ask for a clear majority.
- A pack without modifiers compiles to exactly what it did before, so recorded releases and saved games are unaffected.
- A modifier can't add a role, an ability or a phase. A setup can.

## Alternatives considered

- **A setup for every variant.** Four modifiers would already make sixteen setups.
- **Letting whoever starts a game edit any setting.** Most settings mean nothing to a player, and many combinations don't work.
- **Merging those that clash in the order they're chosen.** The same two could then make two different games.
