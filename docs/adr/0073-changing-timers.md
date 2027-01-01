# 0073. Changing timers during a game

- Status: Accepted
- Date: 2026-12-26

## Context

Every wait can have a time limit ([ADR 0069](0069-timers-for-every-wait.md)), but only the pack or setup could set it. A Narrator with a
slow table had to add time again and again. [Game-model section 6](../design/game-model.md#6-automation-settings) wants the pack to set
defaults and limits, the setup to adjust them, and the Narrator to change them live and see where each came from.

## Decision

- **A pack lists the phases whose timers can change,** in `timers`: the module that's timed, the `least` and `most` seconds, and the
  `usual` number to suggest where there's none. A phase that isn't listed plays as the pack says.
- **A phase has a time limit or none, and says what happens when it runs out:** the game goes on by itself, or waits for the Narrator.
  That gives the three presets:

  | Preset            | Time limits   | When one runs out    |
  | ----------------- | ------------- | -------------------- |
  | Fully automated   | On every step | The game goes on     |
  | Narrator assisted | On every step | The Narrator goes on |
  | Fully manual      | None          | The Narrator goes on |

- **A change holds for the rest of the game,** and counts from the next time the timer is set. A timer that's already running stays
  as it is, and has its own controls.
- **Everyone sees a change,** in the story and so in the reveal. Timers are public, and a shorter vote nobody was told about
  wouldn't be fair.
- **The Narrator sees which layer each comes from:** the pack, the setup, or this game.
- **Only a Narrator can change timers.** In a game the rules run, nobody could go on by hand from a phase without a limit, and the
  host already has more time to give.
- **The compiler checks the limits:** the plan's own limit is within them, and a phase that ends on its deadline can also be ended by
  hand.

## Consequences

- The setting is the module's own `seconds`, so modules needed no change beyond taking "none" for it.
- Changing what's in `timers` is a minor release, because games play the same until someone changes one.
- The other automatic decisions, such as who chooses what a malfunctioning ability shows, still can't be changed live.

## Alternatives considered

- **Letting the Narrator change any setting of any module.** Most settings are rules, and changing one half-way through a vote could
  break the game.
- **Changing the running timer too.** Half-way through a night it would make one slot a different length from the others, which
  the table could read something into.
- **Telling only the Narrator.** The next timer would show it anyway.
