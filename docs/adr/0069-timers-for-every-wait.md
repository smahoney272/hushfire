# 0069. Timers for every wait

- Status: Accepted
- Date: 2026-12-26

## Context

Only a day had a timer. Reading roles, a night's slots, votes and last shots waited until everyone had acted or the Narrator moved
on. Without a Narrator, one player who'd wandered off would hold up a game for good.

## Decision

- **Four modules take a setting `seconds`:** `setup`, `night-order`, `vote` and `last-shot`. It has no default, so games play as they
  did until a pack sets it. It can be from 1 second to 30 days, as the day's can.
- **Each sets a deadline of its own** ([ADR 0030](0030-module-timers.md)), which everyone sees. When it runs out:

  | What was waiting | What happens                                                |
  | ---------------- | ----------------------------------------------------------- |
  | Reading roles    | The game goes on. Nobody is told who hadn't read theirs     |
  | A night's slot   | It closes. Whoever hasn't chosen takes the step's `default` |
  | A vote, or exile | It's counted as it stands                                   |
  | A last shot      | It's passed up                                              |

- **A night's slots are all open for the same time,** whoever wakes and whatever they do. A shorter slot would show that nobody woke,
  or that they'd chosen.
- **A timed night can't have an ability that asks another player something,** such as for their consent. The slot would have to
  stay open longer for them, and everyone would see it. The compiler refuses it.
- **A slot for planning the night has no timer.** It's the Narrator's to close.
- **The Narrator can still move on sooner,** and pausing stops these timers too.

## Consequences

- A game can run without anyone moving it on ([ADR 0070](0070-games-without-a-narrator.md)), and a Narrator can have timers too.
- A timed night is as long as its slots, even when everyone has chosen. Packs should keep `seconds` short.
- A vote that everyone has voted in still ends at once, because everyone can see who has voted.
- The setting is the pack's. Hosts can't change it for a game yet.

## Alternatives considered

- **One timer over the whole phase.** A night has many slots, and the last ones would have no time left.
- **Closing a night's slot as soon as everyone has chosen.** It's quicker, but how long it took would tell the table whether anyone
  was awake.
- **Leaving it to the server.** It could close slots on its own clock, but then the engine's screens wouldn't show the time left,
  and in-person games would need it built again.
