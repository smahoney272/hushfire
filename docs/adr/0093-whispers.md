# 0093. Whispers to a neighbour

- Status: Accepted
- Date: 2026-12-27

## Context

The [design](../design/table.md#2-rooms-whispers-and-private-wakes) has players whisper to whoever sits next to them, as they'd lean
over at a real table, while they stay in the square. Whispers come first in writing.

## Decision

- **Whispers are a kind of channel** that a pack declares with `kind: whispers`. Who can whisper, and when, is in the words packs
  already use. Setups and the Narrator turn them on and off as they do any channel
  ([ADR 0090](0090-turning-channels-off.md)). The usual channels have them, for the living by day, turned off.
- **A neighbour is the next seat round the circle.** With `whispering: { past-others: true }`, a whisper goes past anyone who can't be in it, such as a
  dead player, to the next who can. The usual channel does that.
- **It goes by what everyone knows.** Someone who has secretly been kept from writing is still offered to their neighbours,
  because leaving them out would show it.
- **The table is told that someone is whispering, and to whom,** as it would see at a real one, unless the pack says `whispering: { unnoticed: true }`. It's
  told once a minute at most for each pair, and never what was said.
- **Only the two of them read it, and the Narrator isn't one of them,** as in side rooms ([ADR 0091](0091-side-rooms.md)).
- **All of someone's whispers are in one channel on their screen,** each with who it was with. Nobody is chosen for them when they
  could mean either neighbour, so a whisper doesn't go the wrong way.
- **A block or a refusal isn't shown.** The whisper looks sent, and whoever it was for isn't sent it or told of it. Turning
  someone down for the game ([ADR 0092](0092-leaving-side-rooms.md)) counts for whispers too, even in a game without side rooms.

## Consequences

- When a whisper is kept from someone, everyone else is still told of it. Were they not, its writer could learn of the block by asking.
- Someone who's been blocked may notice that they never get an answer.

## Alternatives considered

- **Side rooms for two.** They take a player out of the square, and either could be asked by anyone.
- **A channel for each neighbour.** Neighbours change as players die, so channels would come and go by day, with what was said in
  them.
- **Refusing a whisper to someone who has blocked its writer.** It would tell them.
