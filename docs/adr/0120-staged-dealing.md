# 0120. Dealing in stages is dealing cards again

- Status: Accepted
- Date: 2026-12-29

## Context

Some games with a hidden traitor deal loyalty more than once, so a player who has helped for half the game can learn they were a sleeper
([game-coverage.md](../design/game-coverage.md)). The `cards` module
([ADR 0118](0118-decks-and-hands.md)) already deals from a shuffled pile at any point in a plan.

## Decision

- **There's no module for stages.** A pack uses `cards` in each phase that deals, from a pile that lasts between them.
- **A step, `turns`, moves whoever holds a card to the team it names.** Only they are told, after they see the card.
- **`kept-in` keeps these cards apart from the hand,** so a game can have loyalty cards and cards to play. Players are told what's there under
  that name.
- **The table is told how many cards were dealt, and to whom, and nothing about who changed sides.**
- **The compiler refuses a card for a team the pack doesn't have.**

## Consequences

- When a stage comes is for the phase plan to say, such as a track that reaches a step.
- Cards change a player's team and not their role. Dealing whole roles later, with their abilities, isn't built.
- Players on a team aren't told who else joined it. A pack's abilities can do that.
- Taking a card away doesn't change the team back.

## Alternatives considered

- **A module that runs numbered stages,** started by an ability. Abilities can't start one yet, and the phase plan says the same thing in words a
  pack author already uses.
- **Changing the team whenever a card is in someone's hand.** It would need no step, but every zone would have to be watched, and a card
  borrowed for a moment would change sides.
