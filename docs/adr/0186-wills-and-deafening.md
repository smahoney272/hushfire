# 0186. Wills, notes and deafening

- Status: Accepted
- Date: 2026-12-31

## Context

Three patterns in [pattern-coverage.md](../design/pattern-coverage.md) had no test because they
weren't built: a last will and a death note (`COMM-WILL-0`), tampering with a will (`COMM-WILL-1`),
and taking away a player's hearing or sight (`COMM-SENSE-1`).

All three are about words the engine never sees. Chat stays outside the game's log, so that it can be deleted, reported and taken
down on its own ([ADR 0064](0064-chat-in-rooms.md)).

## Decision

**Wills and notes**

- **A pack says who can write what**, with `decls.wills`: `who` can keep a will, `notes` who can leave a note on those they kill,
  and `forgeries` who can write a will to be found in place of another's. A pack without it has none.
- **The rules say only whose words are found.** Once the table is told that someone is dead, their own will is found, unless they
  have the marker `will-lost`, or `will-forged`, which puts the words of whoever placed it there. If they were killed by someone who can
  leave a note, that's found too. A death nobody has been told of gives nothing away.
- **Only its writer reads a page until it's found**, not even the Narrator. The room keeps it, and deletes it once the game is over or when
  chat of that age is.
- **Then it's a message in the open channel.** So the word list, reports, taking down, hiding and how long chat is kept all apply,
  with nothing of their own. It doesn't say who wrote it. The Narrator is told, and that it's a forgery.
- **It says what it did when it was found.** It can't be changed afterwards. Going back over the death doesn't take it back, since everyone
  has read it, and the same death reads nothing out twice.
- **Whoever is muted or silenced has nothing read out.** Otherwise a will would be a way round it.

**Deafening**

- **It's one more thing a player state can take away**
  ([ADR 0081](0081-player-states.md)): `withholds: [hear]`. The table is told, as with any state.
- **Someone deafened gets nothing other players say**: not their voices, cameras, messages, whispers or wills. They can still talk, so a pack
  that wants them silent too adds `write`. The Narrator still reaches them, or nobody could tell them what's happening.
- **What they missed stays missed.** It isn't there when they can hear again.

## Consequences

- Every pattern and hard interaction in the catalog has a passing test.
- Wills need an online game. At a real table they're on paper, and the Narrator asks someone to cover their ears.
- Someone who joins while a player is deafened doesn't see what was said before they came in.
- Channels kept on Discord ([ADR 0111](0111-discord-voice-bot.md)) don't deafen anyone. The Narrator has to ask them to.
- The marker has to last until the table is told, so a pack that tells deaths at dawn can't end it then.

## Alternatives considered

- **Keeping the words in the game's log.** They couldn't be deleted or taken down without breaking the game.
- **Showing a will on the dead player's seat.** It would need reports, filters and retention of its own.
- **Letting the Narrator read wills as they're written.** They don't need to, and players would write less.
- **Blinding as something separate.** What a player would lose is the same messages and cameras.
