# 0030. Modules hear their own timers

- Status: Accepted
- Date: 2026-12-18

## Context

The engine never reads a clock ([engine section 5](../design/engine.md#5-time)). A deadline is
data: an event says how long it runs, the authority (the server online, the Narrator's device in
person) holds the real timer, and it sends `TimerFired` when the time is up. Replays use the
recorded events, never the clock.

Until now only one kind of deadline could exist, and only one thing could happen when it ran out:

- **Only the day clock sets deadlines,** as events of its own. The board and the server
  recognise them by the day clock's name and follow one deadline at a time.
- **A fired timer only ends a phase.** `TimerFired` takes the current phase's exit on that
  deadline. A module never hears it, and with no such exit it's refused.
- **A resumed phase runs no entry steps,** so a timed interrupt phase can't do something on its
  way back.

E10's countdown pointing needs a timer that closes a round of choices inside a phase and reveals
it. More will follow. Milestone 2's layered automation (`AUT3`,
[game-model section 6](../design/game-model.md#6-automation-settings)) makes "every step's timer
and on-expiry action" a setting: night steps, votes, warnings and returning everyone to the circle
will all be timed by modules, with a choice of what happens when time runs out. We chose to give
modules timers of their own, over running countdowns as interrupt phases in each pack's plan or
leaving them to the Narrator.

## Decision

- **Deadlines are engine events,** not any one module's. A module sets, pauses, resumes, extends
  and ends a deadline with `Event::Deadline`, naming the deadline and the change. Setting one names
  the module it belongs to, and a module may only set its own. The day clock uses them too.
- **The game state holds every deadline that's set:** whose it is, how long it runs, extensions
  included, and whether it's paused. Entering a phase ends them all, as it did the day clock's: a
  deadline belongs to its phase.
- **A fired timer goes to the phase plan first, then to the deadline's module.** If the phase has
  an exit on the deadline, it's taken, as before. Otherwise, if the deadline is set and its module
  is running, the engine ends the deadline and calls the module's new `on_deadline`, whose events
  count like any of the module's. Otherwise the input is refused as not possible now, so a timer
  that fires after its round was closed by hand changes nothing.
- **Deadlines are public.** Every seat, spectator and the Narrator sees a deadline set, paused,
  extended and ended, and the public table lists the deadlines that are set. Setting one reveals
  only its name and length. What the module does when it fires keeps its own events' visibility.
- **The authority times every deadline,** not only the day clock's: the board lists them all, and
  the server fires each in turn. A deadline that ran out while the server was down still gets a
  minute's grace, and none is fired twice.
- **Old logs still replay,** because a replay applies the events recorded. A deadline in an older
  log was the day clock's own event, so a game saved mid-day before this change isn't timed after
  it. Nothing is released, so nothing is lost.

`AUT3` builds on this, not around it. A step's timer is a deadline its module sets, with a length
from the settings in force. Its on-expiry action is what the module's `on_deadline` does, chosen
by the same settings: act at once, act after a warning, hand it to the Narrator, or do nothing.
Warnings before a deadline are timers of their own, in the same way.

## Consequences

- E10 part 2 closes and reveals countdown pointing when its timer fires, and the Narrator can still
  close it early.
- Any module can be timed without new code in the board, the server or the screens. The engine
  stays a pure function of the log: time comes in only as `TimerFired`.
- The board and the server hold several timers at once. A screen still shows the next to end;
  showing several is a screen's choice.
- A deadline can't be private yet. A secret poll with a timer would tell the table a deadline is
  running. Private deadlines, such as extra time for one player's own choice
  ([engine section 5](../design/engine.md#5-time)), need a visibility on the event and a place in a
  seat's own view: a later change to the event and to the screen format.
- Modules and packs written for the day clock's own deadline events, of which there are none
  outside this repository, move to the engine's.

## Alternatives considered

- **Countdowns as timed interrupt phases in each pack's plan,** using the day clock. No engine
  change, but every pack repeats the plan, a resumed phase runs no entry steps so the reveal needs
  another phase or an engine change anyway, and `AUT3` would have to rebuild timers.
- **The Narrator closes every countdown by hand,** with a countdown shown on screen only. Nothing to
  build, but online games can't run a timed step without the Narrator, which `AUT3`'s automation
  needs.
- **Any module event with a well-known name counts as a deadline.** No new event, but the engine
  would read meaning into module event names, and nothing would stop a module setting another's
  deadline.
