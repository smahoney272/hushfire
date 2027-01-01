# 0147. The rule builder makes rules from a short, fixed list of parts

- Status: Accepted
- Date: 2026-12-30

## Context

The [game model](../design/game-model.md#3-extending-four-levels-and-builders) promises a rule builder in milestone 3: "When … if … then …"
from a bounded vocabulary, which needs no review because what it makes provably finishes. [The role maker](0104-the-role-maker.md) already
turns a form into a pack, and each thing a role can do there is a pattern with a few settings.

## Decision

- **A rule is one more thing a role can do in the role maker,** not a builder of its own. It's the `rule` pattern in `hushfire-maker`, so it
  shares the form, the drafts, the pack and the checks.
- **Its parts are a fixed list.** _When_: the role dies, a neighbour dies, anyone else dies (each any way, voted out, or killed), night
  falls, or only so many are left. _If_, up to two of: whoever died was on a side, at most or at least so many are living. _Then_: learn
  the role of whoever died, learn a random living player's side, learn how many of a side are living, take the nearest living player each side
  with them, survive being attacked that night, change sides, or win or lose the game for their side.
- **It always finishes.** There are no loops, no variables and no rule that calls another. A rule can kill, and a death can set off another
  rule, but nobody dies twice and the engine stops any chain past its budget.
- **Only parts that go together are offered,** and the server refuses the rest: the dead learn nothing, a role can only be learned when
  someone else dies, and surviving is only for the night. A test makes a pack from every combination that's allowed and compiles it.
- **What a rule tells goes to whoever has the role, and nobody else.** Changing sides isn't shown to the new side either.
- **A role can have several different rules,** within the three things a role can do. One set off by night uses the role's one turn there.

## Consequences

- Nobody has to review a pack made this way.
- Many ideas don't fit, such as choosing someone when something happens. Those need a pattern, or a pack written by hand. The list can
  grow, one part at a time.
- The form repeats which parts go together, so that it can leave the others out. If the two ever differ, the server's answer counts, and
  the form says which role has the problem.
- "Learn the role of whoever died" is no use in a game that shows everyone the roles of the dead. The form says so.

## Alternatives considered

- **Any trigger, condition and effect the ability language has.** More could be made, but most combinations would be broken or
  meaningless, and the form would need to explain the language.
- **A sentence to type, turned into a rule.** Friendlier to start with, but a wrong guess would look like a rule that works.
- **A separate screen for rules.** Someone would have to choose between two builders before knowing what either can do.
