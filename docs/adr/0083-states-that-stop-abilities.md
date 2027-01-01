# 0083. States that stop abilities

- Status: Accepted
- Date: 2026-12-26

## Context

[ADR 0081](0081-player-states.md) lets a pack declare states such as silenced or jailed, which everyone is told about. [Game model section 7a](../design/game-model.md#7a-player-states-and-what-they-allow)
also wants a state to say whether someone's abilities still work, and whether they're still woken. The table knows who is jailed, but mustn't learn more than that. If the night skipped them,
or their role was called and nobody moved, it would learn their role.

## Decision

- **A state can withhold `abilities`.** None of that player's abilities has any effect while they're in it: ones they use, ones that react or turn something aside, and ones that are always on. A use they
  only have a few of isn't spent. This is firmer than a malfunction, which still gives a result that may be false.
- **They're still woken, and there's no state that stops waking.** The night is the same length with the same turns, and everyone else is told the same things, as when somebody with no ability is jailed. The
  player isn't asked to choose anything.
- **A group acts without them.** If one werewolf is jailed, the others still make the kill. If they all are, nothing happens.
- **Like any state, it counts from when the table is told.** One announced during a night is held back until the night releases it, so it can't stop an ability earlier that night. A pack that wants that
  blocks the ability with an effect instead.
- **Neither standard state does this.** Silenced and voteless are about talking and voting. A pack that wants a jail declares one.

## Consequences

- Effects an ability has already had stay. A guard jailed the day after protecting someone doesn't undo the protection.
- A win that is a role's ability, such as "you win if you're voted out", is stopped too. A pack that doesn't want that gives the rule to the game instead.
- In person, the Narrator calls the role as usual and the board shows the state beside the player's name.

## Alternatives considered

- **Skipping them at night.** It saves a moment, and tells the table which role they have.
- **Making their abilities malfunction.** They'd get results that might be false, but the player knows they're jailed, so they'd learn nothing from them, and always-on abilities would need a second rule.
- **Asking for a choice and ignoring it.** It would hide from the player that nothing happens, but everyone already knows about the state.
