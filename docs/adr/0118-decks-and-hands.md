# 0118. One module deals, collects and counts cards

- Status: Accepted
- Date: 2026-12-29

## Context

[game-coverage.md](../design/game-coverage.md) wants games with decks and hands (`FAM1`): bluffing games where whoever loses a challenge
chooses which card to give up, and secret-government games where a leader draws from a deck, drops a card unseen and passes the rest on. The
ability language can move cards between zones, but an ability can't wait for a player in the middle of a phase like this, and nobody was
told what was in their hand. [ADR 0117](0117-claims-and-challenges.md) left both to a module.

## Decision

- **One module, `cards`, does a list of steps in order:** fill a deck, deal, have players put cards down, hand cards over, and put out
  whoever has none. It waits only where somebody has a choice.
- **Cards stay in the ability language's zones.** A player's are in their `hand`, and decks and discards belong to the game. So abilities can
  move them too, and a claim can be proved from a hand.
- **An ability says who owes a card by giving them a marker.** A step for `{ marked: owes }` asks for a card for each marker, and takes the
  markers away. Modules and abilities meet there with nothing new in the ability language.
- **A player is told their whole hand each time it changes,** and the app shows the latest. How many cards each has is public.
- **Which cards were put down unseen is told to nobody,** the refill of a deck included. Until everyone has picked, nobody is told who has.
- **Cards alike are picked by their place in the hand,** so a prompt can offer two of the same.
- **Out of time, the cards are picked at random.** Someone with no more cards than they owe isn't asked.
- **A track can count only some events,** with `where`, so that a card put down for all to see can move the track for its kind.

## Consequences

- Role-hand bluffing and policy decks can be written with no script.
- When an ability moves cards, their owner is told when the module next runs, and not at once.
- A player who proves a claim keeps the card that proved it. Swapping it for a new one needs a step that knows the claim.
- There are no rows of cards on the table, no order of play within a hand, and no pictures for cards yet.

## Alternatives considered

- **New effects in the ability language to deal and to ask for a card.** The language is frozen at version 1
  ([ADR 0007](0007-ability-language.md)), and an effect that waits for several players at once would be a large addition.
- **A module for each step.** Plans would be longer, and each hand-over between phases would be one more thing for a pack to get wrong.
- **Keeping hands in the module's own events.** Abilities couldn't see or move the cards.
