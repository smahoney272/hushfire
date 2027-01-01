# 0042. Modules hear each other and the Narrator's corrections

- Status: Accepted
- Date: 2026-12-21

## Context

A phase runs several modules side by side, such as the vote and day actions in a day. Until now a
module learned of another's events only by reading the state the next time it was asked
something: when its own command came, a deadline fired, or a phase started. The Narrator's
corrections (`Input::Edit`) reached no module at all.

E8 ([ADR 0040](0040-shown-alive-and-hidden-deaths.md)) found two gaps that come from this:

- **A seat executed mid-day** isn't offered its `dead-ok` day actions until day actions next run
  a command of their own or the phase starts again, because the execution is the vote's event.
- **The Narrator's reveal of a hidden death,** from the corrections, has to raise `death-told`,
  which only a module that runs abilities can do. An edit reaches none.

The owner was offered two fixes on 2026-12-21: modules hear each other's events, or day actions
refresh their offers whenever a phase resumes. The second fixes only the first gap, and leaves the
Narrator's reveal needing a command of its own on every module that runs abilities. The owner
chose the first.

## Decision

- **A module hears what the others in its phase commit.** The `Module` trait gains `on_heard`,
  which by default does nothing. When a command, a deadline or the Narrator's correction has
  committed events, and the phase goes on, each other module in the current phase is passed them,
  in the order the plan lists the modules, with who committed them: another module, or the
  Narrator. What it returns is committed and checked as any module's events are, and may end the
  phase like them.
- **Hearing goes round a fixed number of times.** What one module returns on hearing is heard in
  turn by the others, never by itself, for at most as many rounds as the phase has modules. Every
  input still finishes, as invariant 2 needs.
- **The Narrator's corrections are heard by every module in the phase,** with one of them, the
  first in the plan that runs abilities, marked as the one that answers for the game's rules. So a
  correction's consequences, such as `death-told` for a death the Narrator announces or reveals,
  run once however many modules run abilities.
- **Entering a phase isn't heard.** Every module enters in turn and reads the state as it stands,
  so hearing each other's entry adds nothing.
- **A module hears only what it may know.** It's passed the committed events, which truth
  viewers see, as it already reads the truth. What it then tells the table follows its own events'
  declared visibility, as everything else a module does.

## Consequences

- Day actions refresh every seat's offers whenever they hear anything, so a seat executed mid-day
  is offered its `dead-ok` actions at once.
- The Narrator reveals a hidden death by clearing its `hidden-death` fact with a correction. The
  answering module announces the death, raises `death-told` and runs what hears it, as any module
  telling a death does. A death the Narrator announces by hand raises `death-told` the same way.
- Modules can react to each other without a plan routing events through exits, which is more
  coupling. Each module's own tests cover what it does on hearing, and the engine bounds the rounds.
- Replay is unchanged: what modules do on hearing is committed in the same batch as what they
  heard, and rerunning an input runs the same hearing.

## Alternatives considered

- **Refresh offers when a phase resumes.** Smaller, but it fixes only offers after an execution
  that interrupts and resumes the day, and does nothing for the Narrator's reveal.
- **A reveal command on each module that runs abilities.** The board would have to know which
  module is running, and every new module would need the command.
- **The engine runs abilities itself for corrections.** The engine doesn't know which rules a
  game's abilities live in, or how its modules announce deaths. That's the standard library's.
