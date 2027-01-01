# 0117. Claims and challenges are one module

- Status: Accepted
- Date: 2026-12-29

## Context

[game-coverage.md](../design/game-coverage.md) wants bluffing games, where a player acts by claiming a role or card that nobody checks unless
someone challenges it, and where others can block the action with a claim of their own (`FAM1`). The answers come one window after another,
and what happens in one decides whether the next opens.

## Decision

- **One module, `bluffs`, runs a whole turn:** an action, challenges to its claim, a block, and challenges to the block. Whose turn it is
  comes from the `leader` module's fact.
- **The first challenge or block counts.** Everyone else is only asked to let it pass, and nobody is told who has until everyone has.
- **Challenges come before blocks,** so nobody has to give up a card to stop an action that was going to fail.
- **What proves a claim is a setting:** the player's true role, or a card they have in a zone the pack's abilities keep.
- **The table learns whether a challenged claim was true, and nothing else.** An unchallenged claim looks the same whether it was or not.
- **The module doesn't carry actions out or take anything from the loser.** It publishes what happened, and abilities hear it.
- **A claim goes with the player who made it.** If they die or leave while it can be answered, the action is stopped, or the block dropped.
- **The compiler refuses a claim that no role in the pack could prove.** It can't check cards, which abilities put there.

## Consequences

- A pack can be written for claiming roles with no script. For cards, its abilities have to deal the hands until there's a module that does.
- An ability that hears a lost challenge can't ask the loser which card to give up, so it takes one itself.
- An action can't have a price yet, or be offered only sometimes. That comes with coins.
- A challenge goes by the true role. In a game where players may be wrong about their own role, losing one tells them.
- The `claims` module stays as it is: the Narrator's record of what was said aloud
  ([ADR 0020](0020-abilities-in-packs.md)). So do claims in chat ([ADR 0089](0089-claiming-a-role.md)).

## Alternatives considered

- **A module for each window, joined by the phase plan.** A turn would take five phases, and every pack would have to join them correctly.
- **One window for challenges and blocks together.** It's quicker, but a block could arrive before a challenge that made it pointless.
- **Waiting for everyone and then picking among the challengers.** It's fairer to slow connections, but it holds up every challenge, and needs a
  rule for who goes first. A game can have it later as a setting.
