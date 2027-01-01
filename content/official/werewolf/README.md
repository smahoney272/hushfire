# Folk Werewolf

The traditional party game of a village hunting the werewolves hidden among them, run by a
Narrator or by the rules. Five roles: villager, werewolf, seer, protector and hunter, and the optional wise woman.
All names and wording are original to Hushfire (see `CONTENT_POLICY.md`).

- `pack.yaml`: the teams and the phase plan: a hand-dealt setup, then nights and days until a
  team wins.
- `roles/`, `setups/`: the roles with their abilities, and two setups for 5 to 15 players:
  `village-green`, the usual game, and `wise-woman`, the same with the wise woman among the
  village's roles.
- `rules/`: what protection does, and where players talk online.
- `i18n/en.ftl`: every word players read.

Scenarios that play the pack are in `crates/hushfire-scenario/games/werewolf/scenarios/`.

## Releases

### 0.4.0

- Without a Narrator, players can end the discussion early once everyone alive says they're ready to vote.

### 0.3.0

- The Narrator can change how long each part of the game has while it's being played, within limits.

### 0.2.1

- The village green can be played without a Narrator: the app deals, and timers move on whatever waits for players. With
  a Narrator it plays exactly as before, and the wise woman's games still need one.

### 0.2.0

- Text channels for online games: the village square by day, the werewolves' own at night, the dead's,
  and a private line between each player and the Narrator. Nothing else plays differently.

### 0.1.1

- The wise woman, an optional village role. Once a game, at night, she may ask the Narrator one
  question that can be answered yes or no, which they answer truthfully. The Narrator writes down
  her question and their answer as they finish, and only they see it.
- The `wise-woman` setup: the village green with the wise woman among the village's roles. The
  `village-green` setup plays exactly as before.

### 0.1.0

- The first release: villager, werewolf, seer, protector and hunter, dealt by hand on the village
  green and led by a Narrator.
