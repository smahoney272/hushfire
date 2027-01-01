# 0119. Coins belong to the player, and actions price themselves

- Status: Accepted
- Date: 2026-12-29

## Context

Many bluffing games run on coins: an action brings some in, takes some from another player, or costs some, and whoever hoards too many has to
spend them. [ADR 0117](0117-claims-and-challenges.md) left prices out. Everyone sees how many coins each player has, and what a player can
afford decides which actions they're offered, so the module that offers actions has to know.

## Decision

- **Prices are settings on an action in `bluffs`:** `costs`, `gains`, `takes` from the target, and `forced-at`, the number of coins at which
  a player can do nothing else.
- **A player's coins are the variable `coins` that the ability language keeps for them.** Their own abilities can read and change it with no
  new part of the language.
- **An action is paid for when it's taken.** The price comes back only if the claim is caught as false. A block doesn't return it.
- **Coins come in after the action goes ahead,** once abilities have heard that it did.
- **Everyone sees every coin move,** and how many each player has. The table is told a fresh count at the start of each turn and after each move.
- **An action someone can't pay for isn't offered to them.** With nothing they can do, their turn passes.
- **`takes` takes what there is,** when the target has less.

## Consequences

- Role-hand bluffing with an economy can be written with no script.
- When an ability changes coins outside a turn, the table is told at the start of the next.
- A game rule, which belongs to no player, can't change a player's coins. That would need a change to the ability language.
- There's one kind of coin, with no limit to how many there are.

## Alternatives considered

- **A module of its own for coins.** Two modules would have to agree on what a player can afford while a turn is open, and plans would need an
  extra phase for each price.
- **Leaving coins to abilities.** They could move them, but the module couldn't then hold back an action that costs too much.
- **Giving the price back after a block.** Some games do. The usual rule is that a blocked action is still paid for, and it can be a setting
  later.
