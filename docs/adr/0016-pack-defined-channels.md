# 0016. Channels are defined by packs

- Status: Accepted
- Date: 2026-12-16

## Context

Games differ in who can talk to whom and when: team chats, dead chats, a role that bridges the
two. Details are in [table section 3](../design/table.md#3-text-channels).

## Decision

- **Packs define channels:** their members, when each can read and write, whether they're
  anonymous, and whether others can see that they exist.
- **The setup and the live game adjust them** only where the pack allows it, and never give one
  team's private channel to another.
- **The standard library ships** square, team, dead and room channels.
- **Every game can be played in text alone.**

## Consequences

- New communication rules don't need new code in the server or client.
- Membership follows game state, so channels need visibility tests for every change of state.

## Alternatives considered

- **A fixed set of channels.** Less to build, but games with unusual communication would need a
  release.
