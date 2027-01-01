# 0040. Shown alive, and hidden deaths

- Status: Accepted
- Date: 2026-12-20

## Context

This covers two Narrator-led mechanics: dead players woken to act, or acting when they learn they
died, and hidden deaths, where a dead player is shown to everyone as alive. The scope is in
[dead-at-night-and-two-narrators.md](../design/dead-at-night-and-two-narrators.md).

Part of N2 runs already. A seat killed earlier the same night still wakes, because its death
isn't public yet, and abilities can work while dead with the `dead-ok` flag. But the night never
wakes a seat whose death is public, and day actions offer nothing to a dead seat and refuse its
commands with `dead`.

Hidden deaths reach further. The table on every screen is built from the public projection, so a
death nobody was told about already shows as alive there. But every standard library module that
talks to the table decides from the truth's `alive`: who wakes and who is padded at night, which
day actions are offered and which refused, who may nominate, be nominated and vote, whose ballots
are spent, how many make "more than half of the living", who secret choices ask, and who end
checks count. Each of those would give a hidden death away.

The night already follows the rule that hidden deaths need. It checks targets against public facts
only, and accepts a choice of a seat killed tonight with nothing coming of it, because refusing it
would tell the chooser.

The owner took the scope's recommendations on 2026-12-20: a hidden death's victim isn't told by
default, end checks count the truth, and abilities and the Narrator can reveal a hidden death.

## Decision

**Modules decide public things from public facts, and rules from the truth.**

- Whatever a module tells the table, offers to a seat, or refuses a seat, it decides from who is
  **shown alive**: alive in the public projection. That covers waking and padding at night,
  offers and refusals by day, who may nominate, be nominated and vote, and the number that
  "more than half of the living" needs.
- Whatever the rules decide, they decide from the truth. A dead seat's abilities don't work unless
  they have `dead-ok`, whatever the table sees.
- Where the two differ, the module **accepts and lets nothing come of it,** as the night does for
  a seat killed tonight. A refusal or a missing option would tell someone.

**The dead at night and by day.**

- The night wakes a seat whose death is public in its role's step when the step's ability has
  `dead-ok`. Other dead seats stay asleep. No new step setting is added: `dead-ok` already says
  the holder may use the ability while dead.
- Day actions offer a dead seat, and let it use, the actions whose abilities have `dead-ok`.
- A new event, `death-told`, is raised when a seat's death becomes public, by whichever module
  releases it: the night at its release point, the vote at an execution, or the Narrator's
  correction. Abilities that act when their holder **learns** it died trigger on it, separately
  from `death`.

**Hidden deaths.**

- `kill` gains `hidden: true`. The truth records the death and its cause as usual. No module
  publishes it, the night's `reveal` skips it, and it raises no `death-told`.
- **The victim**, by a setting on the hidden kill, `victim: not-told | told`:
  - `not-told`, the default: the seat isn't told. It's woken and prompted as before, and its
    ability malfunctions, as a seat with a false belief about its role does.
  - `told`: the seat learns privately that it's dead and must act alive. It's still woken, so
    nobody sees it skipped, but its ability does nothing.
  - Either way, its public votes and nominations count, since a vote that didn't count would show
    in the tally. It can be nominated and executed. The execution is announced as usual, the truth
    keeps the first death, and the reveal shows both.
- **End checks count the truth.** A game can end while the table thinks more are alive. The end
  of the game reveals everything, so that's a surprise, not a leak.
- **Revealing:** an effect, `reveal-deaths`, announces some or all hidden deaths. The Narrator can
  reveal one from the corrections, as a public event, after a confirm step on the board. Any
  still hidden are shown at the end of the game. Each reveal raises `death-told`.
- **The Narrator's board** says "Dead, hidden from the table" in words for such a seat, where it
  says "Dead, not announced yet" for a death waiting for its release point. The hidden kill leaves
  a truth fact the Narrator's view already carries, so the screen format doesn't change.
- **The end-of-game reveal** shows when each hidden death happened, and when it was told.

## Consequences

- Every module that reads the truth's `alive` for something public changes, in one pull request,
  before hidden deaths exist, with a property test that a seat dead in the truth but shown alive
  is offered and refused exactly what a living seat is. This hardens invariant 1 for every game,
  whether or not it hides deaths.
- Every hidden-information risk listed in the scope's section 9 gets a visibility test in the
  pull request that could cause it.
- Pack authors learn one rule: `dead-ok` decides whether a dead holder acts, by night or by day.
- Player states as packs define them (`RUN1`) aren't built here. "Shown alive" is the visibility
  capability of one state, and `RUN1` generalises it later.
- Fenlight needs new characters to test these mechanics, since neither _Low Tide_ nor _Long
  Night_ uses them. They go on a third, small setup.

## Alternatives considered

- **Build player states (`RUN1`) first,** and hidden deaths as one capability of a state. It's
  the general answer, but a large item, and E8 needs only one visibility split.
- **A step setting for waking the dead,** such as `dead: wake`. It would say again what `dead-ok`
  already says, and the two could disagree.
- **Tell every victim** (option B alone). It relies on a player's poker face, and at a real table
  being told at night is a tell in itself. It's kept as the `told` setting.
- **End checks count who's shown alive.** No surprise endings, but the game could carry on after
  one side had truly won.
- **Only abilities reveal hidden deaths.** The rules stay in charge, but a Narrator who hid a death
  by mistake would have only a rewind.
