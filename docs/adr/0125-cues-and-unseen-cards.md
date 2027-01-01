# 0125. The plan can cue the pack's abilities, and cards can move unseen

- Status: Accepted
- Date: 2026-12-29

## Context

An ability acts in someone's turn, or when it hears an event. Some of what a game does belongs to neither
([game-coverage.md](../design/game-coverage.md), `FAM2`): drawing a secret word once everyone knows their role, laying cards in front of
each player, or working out who won from the cards people ended up with. A pack had to hang these on an event that happened to come at the
right moment, such as the end of setup, and there wasn't always one.

In games of one night, cards also change hands without their owners knowing. `move` showed a card face down to the seats it left and
reached, or face up to everyone, so whoever was swapped always learned of it.

## Decision

- **A module, `cues`, gives a cue when its phase starts.** Its one setting names the cue. The pack's abilities hear `cue-given` and check the
  name, and then `cue-done` ends the phase. Nothing waits, so it never needs a timer or a Narrator.
- **What abilities emit comes between the two events.** A plan can leave a cue's phase on one of those, and so go a different way depending on
  what's true.
- **Both events are public.** The plan is public already, so a cue tells nobody anything. What the abilities did keeps its own visibility.
- **`move` can have `face: unseen`.** Only viewers of the truth see it, which is the Narrator during play. Nobody who had or has the card is told.

## Consequences

- A cue's phase has a name, which players may see for a moment and the pack words.
- A cue can't ask anyone anything. A choice belongs in the night order, a day action or another module that waits.
- A player whose card moved unseen still sees what they were told before. The pack has to say in its rules that it may no longer be true.

## Alternatives considered

- **Let abilities hear a phase starting.** Every phase would raise an event for abilities, in every game, to serve a few. It would also run
  beside the phase's own modules, so what it changed might come too late for them.
- **Settings on `setup` that draw a word or deal cards.** That covers only the start of a game, and one kind of thing each.
- **A marker for "moved without knowing" instead of a face.** The event itself would still have told the owner.
