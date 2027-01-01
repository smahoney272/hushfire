# 0034. Drop-in roles

- Status: Accepted
- Date: 2026-12-19
- Amended: 2026-12-20 (a drop-in role is told to the whole table, and only its side is secret)

## Context

Seats can join a game after it starts ([ADR 0033](0033-seats-join-leave-and-move.md)), so a
newcomer needs a role. Game-model gives a setup "a separate pool" of **drop-in roles** for them,
and says "the Narrator or a rule chooses the newcomer's team"
([game-model section 7](../design/game-model.md#7-special-cases)). Travellers are the best-known
example: they join part way through, the Narrator sets which side they're on, and they get a
first night of their own.

The setup file has no place for that pool. It lists only the roles the deal draws from.

## Decision

- **A setup lists its drop-in roles** in an optional `drop-ins` list, beside `roles`:

  ```yaml
  # setups/long-night.yaml
  roles: [...]
  drop-ins: [wayfarer]
  ```

- **A drop-in role is never dealt at the start.** It can't also be in `roles`, and count tables
  don't count it. Each one is a known role, listed once, in the order the setup gives.
- **The Narrator gives a newcomer a drop-in role and chooses their team.** The role's own team
  is the default. A rule can set the team instead, with the facts abilities already set.
- **A drop-in role's first night is owed to it**, as for any role that enters play part way
  through. That's already the rules language's default.
- **The table is told a drop-in role (amended 2026-12-20).** When the Narrator gives a seat a
  drop-in role, everyone is told the role, as the public seat fact `drop-in-role`, and the side
  stays secret. A seat the table was told this about is a **traveller**. Travellers change the
  game for everyone, such as asking a neighbour's consent or changing who votes, so the table
  needs to know what each can do. Exile reads the fact to limit who can be called
  ([voting.md section 3](../design/voting.md#3-how-a-vote-runs)), and because it reads only what
  the table was told, refusing anyone else says nothing about their role. A role the Narrator
  gives that isn't a drop-in role is told to nobody else, as before.
- **The canonical form goes to version 6.** A setup's `drop-ins` is left out when empty, so
  setups without them compile as before, apart from the version.
- **Changing a setup's drop-in roles is a minor release,** like changing the roles it deals.

## Consequences

- The board can offer the Narrator the setup's drop-in roles, with a choice of team, when giving
  a newcomer a role. That comes next, in its own change.
- The role sheet can show a setup's drop-in roles in a group of their own, since they're public
  facts of the setup, like its other roles.
- Whether end checks count drop-in players, such as "the living" in a parity check, is left to
  the end-check settings. _Long Night_'s travellers (`NL3`) decide it for that setup. Since
  2026-12-20, the end check's `travellers: leave-out` setting leaves out every seat whose drop-in
  role the table was told.

## Alternatives considered

- **Mark a role as a drop-in in its own file.** Simpler to write, but every setup in the pack
  would then share one pool, and game-model gives each setup its own.
- **Let the pool include roles the setup also deals.** More flexible, but the deal could then
  hand out a role meant for latecomers, and the role sheet couldn't say which is which.
- **Fix a drop-in role's team in the pack.** Nothing for the Narrator to choose, but the best-known
  drop-ins take whichever side the Narrator gives them.
