# 0183. At the online table

- Status: Accepted
- Date: 2026-12-31

## Context

[table.md](../design/table.md) and [game-model.md](../design/game-model.md) left a few things for the online table: a shortcut out of a side room, a Narrator moving one player, seats that are shuffled or that players choose, and setups choosing where cameras are allowed.

## Decision

- **Alt and Q goes back to the square** from a side room, while typing as well. It goes by where the key is, and the button says so. It has a modifier key, so it isn't pressed by accident or by speech input (WCAG 2.1.4).
- **The Narrator sends one player back at once,** but only **asks** a player into a side room. The player chooses to go. They aren't told they were asked if they and anyone inside are kept apart, by a block, by their ages or because one has turned the other down. As with any such invitation, nothing says so, not even to the Narrator.
- **Whoever leads the room can shuffle the seats,** as often as they like, before the game starts.
- **They can let players choose where they sit.** Each player then moves themself, and nobody else. It's off to begin with.
- **A setup can say where cameras are off:** in the square, in side rooms, or both. It allows less than whoever leads the room chooses, never more, and the safety settings still come first. It doesn't stop someone who has been let sign ([ADR 0162](0162-signing-on-camera.md)).
- **A setup can pause every camera while the Narrator talks to a player in private,** in place of having those on camera write ([ADR 0157](0157-cameras.md)). Then they can talk aloud. Everyone knows that somebody is talking to the Narrator, and not who. Players are told so when they come into voice. Side rooms and the dead's talk pause nothing, since everyone knows who's there.

## Consequences

- A Narrator can't put two people together who don't want to be. They may wonder why someone doesn't come, as anyone who asks does.
- Where people choose their seats, friends can sit together, which matters in games about neighbours. That's why it's the Narrator's choice.
- A pause stops signing too, so someone signing at the table waits with everyone else.
- Whispers to a neighbour are still written. Two people who want to see each other go into a side room.

## Alternatives considered

- **Moving a player into a room without asking.** It would have to fail for people who are kept apart, which tells the Narrator about a block.
- **A single letter as the shortcut.** It would do nothing while typing, and speech input would press it.
- **A swap of seats that both players agree to.** It's fairer to whoever is moved along, and too much for a lobby.
