# 0079. The end-of-game reveal

- Status: Accepted
- Date: 2026-12-26

## Context

Once a game is over, people want to know how it really went: who was what, and why someone was told something that wasn't so. The design promises every player the chain behind
each piece of information. But players' screens are built only from what they know, and that rule protects every game
([ADR 0019](0019-screen-format.md)).

## Decision

- **An event opens the game up.** `Revealed` is public and can only follow the end of the game. A view has a `reveal` section only once it's in the log, so one check guards it.
- **The Narrator shows it when they're ready,** with a button that appears when the game ends. A game that ended by mistake can still be put right first. Where the rules run
  the game, it's shown the moment the game ends, as there's nobody to press anything.
- **Everyone sees the same:** each seat's role and side, when either changed, when they died and when the table was told, and everything they were told beside the truth and who or what chose it.
- **It lists what goes in, not what stays out.** Written words, extra time ([ADR 0076](0076-extra-time-for-a-player.md)) and what the Narrator noted about a player aren't in it. They're about
  the person, not the game.
- **People who left are in it,** since what they did still shaped the game.

## Consequences

- Whoever joins or opens the room after the reveal sees it too.
- Going back after the reveal goes back to before the end, and closes the game up again. What people have seen, they've seen.
- A new kind of fact that matters to a pack's players doesn't appear unless someone was told it. The list can grow.

## Alternatives considered

- **Giving everyone the Narrator's view once the game ends.** It would show things that were never meant for the table, and more with every feature added to the Narrator's screen.
- **Always showing it at once.** A Narrator who ended the game by mistake would have no way back.
