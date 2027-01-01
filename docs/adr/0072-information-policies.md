# 0072. Information policies

- Status: Accepted
- Date: 2026-12-26

## Context

A malfunctioning ability tells its holder something false. The Narrator picks what, and with no Narrator a random draw did.
[Game-model section 5](../design/game-model.md#5-information-decisions) gives every piece of information a decision type, and wants
games without a Narrator to say plainly how they decide.

## Decision

- **A `tell` has one of six decision types,** in its `truth` field. `auto`, `true` and `false` mean what they did. The new ones are:

  | `truth`        | While the ability works | While it malfunctions   | Who decides              |
  | -------------- | ----------------------- | ----------------------- | ------------------------ |
  | `auto`         | The true answer         | Any answer but the true | The Narrator or policy   |
  | `may-be-false` | The true answer         | Any answer              | The Narrator or policy   |
  | `arbitrary`    | Any answer              | Any answer              | The Narrator or policy   |
  | `random`       | Any answer              | Any answer              | The seeded random source |

  A seat the game's rules lie to is never told the truth by any of these.

- **Three policies decide without a Narrator:**
  - `random`, the default, draws from the allowed answers;
  - `true-when-allowed` tells the truth wherever that's allowed, and draws from the false answers where it isn't;
  - `most-misleading` gives the false answer furthest from the truth: the most different number, or a player or role on another
    team. It looks only at the answers, never at how the game stands, and draws between equals.
- **A setup chooses,** with `information: { policy, abilities }`: one policy for its games, and others for particular abilities.
- **A pack can say which policies suit an ability,** in `decls.policies`, the usual one first. A setup can't choose an unsuitable
  one for that ability. When its choice for the whole game doesn't suit, the ability uses its usual one.
- **Both answers and who chose are recorded,** as before. A named policy is recorded by name, and a random draw as `random`.
- **The Narrator sees the true answer** in the prompt for any answer they give.

## Consequences

- Packs that don't use any of this play exactly as before, drawing the same random numbers.
- Changing a setup's policies is a major release, as other changes to how its games play are.
- No official game has information that can be false yet, so no screen shows a policy. `AUT3` puts the setup's choice, in plain
  words, with the other automation settings.
- Everyone in a game with `most-misleading` can work out what it does. That's the cost of saying plainly how a game decides.

## Alternatives considered

- **Judging "most misleading" from the state of the game.** It would mislead better, but nobody could say in plain words what
  it does, and what a player is told could depend on secrets in ways that leak them.
- **Recording every random draw as a policy.** It would change the log of existing games for no gain, since the default policy and
  a random answer mean the same to a reader.
- **Failing when a game's policy doesn't suit one ability.** A setup would then have to list exceptions for abilities that the
  pack already describes.
