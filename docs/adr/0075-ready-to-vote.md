# 0075. Ready to vote

- Status: Accepted
- Date: 2026-12-26

## Context

A discussion ends when the Narrator ends it or its timer runs out. In a game the rules run there's no Narrator, so a table that has made its
mind up waits. Playtesting asked for a way to say "we're done".

## Decision

- **A module, `ready`, that any phase can use.** Living players say they're ready, and can take it back until the phase ends. Once enough
  are, it publishes `enough-ready`, and the plan's exit says where that leads.
- **A pack or setup says how many it takes:** `off` (the default), `everyone` alive, `more-than-half`, or a number.
- **Everyone sees the count,** such as "3 of 4 ready". Who they are shows only if the pack says so (`names`), because being last to agree
  can feel like pressure.
- **The numbers come from who is shown alive** ([ADR 0040](0040-shown-alive-and-hidden-deaths.md)), so a hidden death changes nothing on screen. When someone's death is told,
  or they leave, those still here are counted again.
- **The Narrator can still end the phase,** and can answer for a player at a real table.
- **Folk Werewolf uses it without a Narrator,** where everyone alive has to be ready. With a Narrator it plays as before.

## Consequences

- `everyone` means one player who isn't paying attention holds the rest until the timer runs out, as they would without it. `more-than-half`
  would let most of the table cut the others off, so no official pack uses it.
- The room can't turn it on or off yet. That needs options chosen for one room, which don't exist.

## Alternatives considered

- **Part of the day clock.** It would tie it to phases with a deadline.
- **A new kind of prompt.** A single button does the job, so the screen format needed only the count.
