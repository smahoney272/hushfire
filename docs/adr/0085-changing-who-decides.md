# 0085. Changing who decides what players learn

- Status: Accepted
- Date: 2026-12-26

## Context

When an ability may give more than one answer, a Narrator is asked each time, and without one the setup's policy decides
([ADR 0072](0072-information-policies.md)). [Game-model section 6](../design/game-model.md#6-automation-settings) wants the Narrator to
see each automatic decision, where it comes from, and change it live, as they can with timers ([ADR 0073](0073-changing-timers.md)).

## Decision

- **For each ability, the Narrator chooses who picks:** themself, each time, or one of the policies that suit the ability. They can
  hand an ability over and take it back.
- **Only abilities that could need it are listed:** those whose answers are always open, and, where something in the setup can make
  abilities fail or lie to their holders, those that would then be false. A game where nothing can be false shows nothing.
- **A change holds for the rest of the game, from the next answer that's needed.** A question the Narrator has already been asked
  is still theirs to answer.
- **Nobody else is told.** A change made half-way through a night would say that an ability is failing. The log keeps it, and the
  reveal already says who or what chose each answer.
- **Only a Narrator can change it.** Without one, everyone was told how the game decides.
- **"Ask me each time" is offered only where the pack asks the Narrator,** with `narrator-choices: ask`. Elsewhere there's no point
  in the night at which to ask.

## Consequences

- No official game has information that can be false yet, so nothing shows in them. It's tested with the Fenlight pack.
- Whether a pack asks the Narrator is read from the whole plan. One that asks only at night is listed as asking by day too.
- What the reveal shows doesn't say when the Narrator changed their mind, only who chose each answer.

## Alternatives considered

- **Telling the table, as timers do.** Players can see a timer. They can't see this, and it would give away more than it explains.
- **One choice for the whole game.** Simpler, but a Narrator may want to pick one ability's answers with care and leave the rest.
- **Suggesting an answer and still asking.** The Narrator would save nothing on a busy night, and the prompt shows the truth already.
