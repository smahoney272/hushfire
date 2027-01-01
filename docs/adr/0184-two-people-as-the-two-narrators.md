# 0184. Two people as the two Narrators

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0041](0041-two-narrators-as-a-game-rule.md) made two Narrators, one who lies, a rule that one person runs, and left two people playing them until a room could have co-Narrators ([ADR 0068](0068-co-narrators-and-handover.md)). It can now.

## Decision

- **Online, once two people run a game with two Narrators, each is one of them.** Whoever leads is Narrator 1 and the first to help is Narrator 2, and a third or fourth helper is neither. The person who leads can change who's which at any time, and the two swap places.
- **Everyone is told who's which.** Players see "Narrator 2 (Bo)" wherever the game names a Narrator, including where they choose whom to ask.
- **Each Narrator sees whose questions are theirs.** A question about what a player learns says that the player asks you, or names the Narrator they ask. The section on the two Narrators lists who asks you.
- **Either can still answer anything.** Someone may lose their connection in the middle of the night, and both see everything already.
- **It's kept with the room, not in the game's log.** Which person speaks for a Narrator changes no rule, so the engine knows nothing of it and replays don't show it.
- **With one person, nothing changes.** They play both, as before. If one of two leaves or stops helping, the other plays both until someone else helps.

## Consequences

- The Narrator who lies is a person, so they can play the part. They know they lie, and the table knows only what the game lets it.
- Someone who helps can answer a question meant for the other. The words ask them to leave it, and nothing stops them.
- At a real table, one device holds the game, so the two share it and the app names neither.

## Alternatives considered

- **Sending each question only to the Narrator who was asked.** It's stricter, but a lost connection would stop the night, and both see every role in any case.
- **Recording it in the game's log.** A replay could then name them, at the cost of an engine rule about people, which it has none of.
- **Each person choosing for themself.** Two people could want the same one, and someone has to settle it.
