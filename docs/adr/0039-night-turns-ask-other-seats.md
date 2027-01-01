# 0039. Night turns ask other seats

- Status: Accepted
- Date: 2026-12-20

## Context

A night turn could ask only its holder, for one choice, and the Narrator, for any number. A pack
whose night ability asked anyone else was refused when it compiled ("asks someone other than its
holder or the Narrator").

_Long Night_'s Peddler needs more. Each night it chooses a player, and that player decides whether
to agree. Day actions already ask other seats, such as a target's consent: the seat asked
answers privately on its own screen, and the Narrator can answer for it (`day-asked`,
[`day::actions`](../../crates/hushfire-stdlib/src/day/actions/mod.rs)).

We chose to ask at night the same way. The player asked answers on their own screen, and the
Narrator can answer for them. Only that player and the Narrator learn they were asked. Release
points don't change ([ADR 0013](0013-release-points.md)).

## Decision

A night turn may ask other seats, one choice at a time, with `by: { seat: … }`. It still asks its
holder for one choice at most. It never asks a team, or every member of a set, at night.

- **The slot waits, as it does for the Narrator.** When a closing slot reaches the question,
  nothing in the slot resolves, and it waits for the answer.
- **Only the seat asked is told.** It gets a private `night-asked` event,
  `{by, seat, ability, ask}`, with `ask` as a `woken` event carries it. Its screen shows the
  question until it answers. Everyone else sees only that the slot hasn't moved on, as when the
  Narrator is deciding something. The holder isn't told either, though it chose that seat.
- **The seat answers with `answer`.** The Narrator can answer for it with `decide`, as for their
  own questions. Either way, the seat gets a private `night-answered`, `{seat, answer}`, and the
  slot closes again. Any other seat's `answer` is refused with `not-asked`, whether or not anyone
  was asked, so a refusal says nothing.
- **A seat is asked once.** Closing the slot again while it waits doesn't ask again.
- **A changed choice withdraws the question.** If the seat that chose changes its choice while
  the slot waits, the seat asked gets a private `night-ask-withdrawn`, `{seat}`. The next close
  asks whoever the new choice asks. This matches what a changed choice does to the Narrator's
  questions.
- **With or without a Narrator.** Seats are asked even when the Narrator's choices use their
  defaults (`narrator-choices: defaults`), as by day. Only the Narrator's own choices default.
- **Release points are unchanged.** What the ability does is held for its slot's end or dawn,
  as before.
- **Only seats' turns ask.** The game's own night rules ([ADR 0032](0032-the-night-runs-the-games-rules.md))
  still ask only the Narrator. A seat's choice in them uses its default, as before. Last shots
  ask nobody else, as before.

## Consequences

- A pack author learns one rule for asking another seat, by day or by night.
- Online, the player asked answers without the Narrator relaying by hand. In person, the Narrator
  can enter a nod for them.
- An answer, like the Narrator's decision, closes the slot in its own batch. The slot's wait is
  public already, so when it ends says nothing new about who was asked.
- A seat that never answers holds the night until the Narrator answers for it. With no Narrator,
  the table has to wait for that player.

## Alternatives considered

- **The Narrator always answers for the seat asked (option a).** This is a smaller change, but
  online the Narrator would have to reach the player some other way, and it differs from day
  consent.
- **Let the answer wait for another `close-slot`.** Results would arrive only on closes, but the
  Narrator would have to close the slot twice for every consent. The Narrator's own decisions
  already close the slot at once.
