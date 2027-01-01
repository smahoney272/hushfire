# 0185. Preparing the night

- Status: Accepted
- Date: 2026-12-31

## Context

[Engine section 4](../design/engine.md#4-when-information-arrives) promised Narrators two things that weren't built. They could prepare answers before anything is released, so that a night doesn't stop while they think. And each step of a night could run by itself, warn them first, or wait for them.

Most steps already can. Slots close by a timer or by hand, results wait for their release point, and whoever leads a room calls everyone back from side rooms. What was left was the Narrator's own answers, and how the table learns who died.

## Decision

- **The planning step asks what it already can.** It opens after nightfall and before anyone wakes. It lists the questions tonight's turns will ask the Narrator, as things stand, and the Narrator answers as many as they like. They can change an answer until they begin the night.
- **Only questions that depend on nobody else's choice are listed.** A turn that starts with a player's choice is asked when its turn comes, as before.
- **A prepared answer is used only for the question it was given to.** When the turn comes, the rules ask again. If the question or its choices have changed, because someone died or was poisoned, the Narrator is asked then. An answer is never fitted to a different question.
- **The Narrator can turn the step on or off during a game,** from the next night on. A pack or a setup says how it starts with `planning`.
- **Deaths in the night are told in one of three ways,** with the night's `deaths` setting, which the Narrator can also change during a game:
  - `told`: at dawn, by itself. This is the default, and the only one for a game the rules run.
  - `checked`: at dawn, once the Narrator has seen who died and said so. They can keep a death back.
  - `by-hand`: whenever the Narrator tells the table, from the player's place on the board.
- **Players see nothing of any of this.** A death that hasn't been told looks to every player as if the person is alive, that person included.
- **All of it is in the game's log,** so a replay comes out the same.

## Consequences

- A night with a planning step is quicker once it starts, and a little later to start.
- A Narrator who keeps deaths to themself has to remember to tell them. The board says who is dead and not announced yet.
- The rules treat someone as dead from when they die, told or not. Someone whose death is kept back can't use what only the living can, and may notice.

## Alternatives considered

- **Preparing during the day.** Most of what a night asks depends on the day's vote, so most answers would be thrown away, and nothing would show the Narrator which.
- **Using a prepared answer whenever it still fits.** An answer chosen for one reason would be given for another. Asking again costs one tap.
- **A mode for each kind of step.** Timers, release points and calling everyone back already have their own settings. A second way to say the same thing would let the two disagree.
