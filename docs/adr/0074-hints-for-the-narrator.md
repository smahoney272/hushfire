# 0074. Hints for the Narrator

- Status: Accepted
- Date: 2026-12-26

## Context

A Narrator choosing what a player is told has the true answer beside the question ([ADR 0072](0072-information-policies.md)). To choose well they
also need what has been said already: an answer that goes against something the whole table knows gives itself away, and so may one that
differs from what the same player heard last night. Finding that means reading back through the story in the middle of a night.
[Game-model section 5](../design/game-model.md#5-information-decisions) asks for hints that never block a choice.

## Decision

- **The question shows what was last said about the same thing:** to the whole table, and to the player about to be told. "The same
  thing" is the same fact about the same player, or about the game.
- **It gives the earlier answer, not a verdict on each choice.** Some facts change, such as how many of a team are left, so a different
  number isn't always a contradiction. The Narrator can tell which it is, and the app can't.
- **Nothing is blocked, reordered or suggested because of a hint.**
- **Hints are part of the Narrator's prompt** (`hints`), worded like any other text. Players' prompts never have any: one would say that
  the answer might be false.
- **The engine works them out as it asks,** from what players have been told, and keeps them with the question.

## Consequences

- Hints don't follow what one fact says about another. If the table was told that Ana is a villager, being told that Ana is a wolf
  through a different fact isn't noticed. Doing that needs packs to say how their facts relate, which can come later.
- In-person and online games show the same hints.

## Alternatives considered

- **Marking each choice as contradicting or not.** It would be wrong for facts that change, and a wrong warning is worse than none.
- **A separate panel for consistency.** The Narrator's attention is on the question, and `TBL2` covers checking what's been said as a whole.
