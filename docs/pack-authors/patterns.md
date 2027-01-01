# The pattern library

Most roles are a small change to one somebody has already written. This page has the common patterns, each taken from a pack that
Hushfire plays in its own tests. Find the nearest one, copy it, and change it.

Each example is an entry in a role's `abilities` list, unless it says otherwise. [The pack format](pack-format.md) has the files
around them. The full list of parts is in `crates/hushfire-engine/src/language/ast.rs`.

## Reading an ability

<!-- from: content/official/werewolf/roles/seer.yaml -->

```yaml
- ability:
    id: second-sight
    trigger: { act: { window: night } }
    body:
      - pick: { var: player, from: { players: null } }
      - tell:
          to: { of: [me] }
          about: { get: player }
          fact: team
          value: { attr: { of: { get: player }, facet: team } }
```

- **`id`** names the ability. The words players read for it are in your text files.
- **`trigger`** says when. `act: { window: night }` is the holder's own turn at night, and `day` is an action they can take by day.
- **`body`** is what happens, a step at a time. `pick` asks for a choice and keeps it under a name, and `tell` lets someone learn
  something.
- **`{ get: player }`** reads what was kept.

Some words come up everywhere:

| Written                   | Means                                                                                                 |
| ------------------------- | ----------------------------------------------------------------------------------------------------- |
| `me`                      | Whoever has the ability                                                                               |
| `it`                      | The player, or role, being looked at in a filter                                                      |
| `{ players: null }`       | Every player. Put a filter in place of `null` to narrow it                                            |
| `{ cmp: [it, ne, me] }`   | Anyone but me                                                                                         |
| `{ attr: { of, facet } }` | A fact about a player, such as their `role`, `team` or `category`, as it seems to this ability        |
| `lens: "true"`            | The real answer, however the player seems. Use it for the rules, and leave it out for what is learned |

## Learning something

### Look at one player

The ability above, second sight. Write `role` for both the fact and the facet, and it learns the role instead.

### Count neighbours

Finds the nearest living player on each side, then counts how many are on a team. `skip` passes over the dead.

<!-- from: content/conformance/fenlight/roles/reed-reader.yaml -->

```yaml
- let:
    var: near
    value:
      set:
        ring:
          from: me
          k: { int: 1 }
          skip: { not: { is: { of: it, facet: alive, value: { lit: { bool: true } } } } }
- let:
    var: count
    value:
      agg:
        agg: count
        set:
          where:
            - { value: { get: near } }
            - is: { of: it, facet: team, value: { name: mire }, lens: "true" }
```

Then `tell` gives the count, as in the first example. The wording for its fact is yours to write.

### Seem to be on another team

A role that gives the wrong answer to anyone who checks. Who wins isn't affected: that goes by the truth.

<!-- from: content/official/mafia/roles/drifter.yaml -->

```yaml
- ability:
    id: no-alibi
    trigger:
      static:
        query: registers
        filter:
          and:
            - { cmp: [{ field: { of: arg, field: "0" } }, eq, me] }
            - { cmp: [{ field: { of: arg, field: "1" } }, eq, { name: team }] }
        value: { name: mafia }
```

A `static` ability has no turn. It answers a question the rules ask, for as long as it's in play. Here the question is what a player
registers as: `arg` holds who's being looked at, then which fact.

## Killing and protecting

### Kill at night

<!-- from: content/official/werewolf/roles/werewolf.yaml -->

```yaml
- ability:
    id: hunt
    trigger: { act: { window: night } }
    body:
      - pick: { var: player, from: { players: null }, visit: true }
      - kill: { target: { get: player }, cause: werewolves }
```

`visit: true` says that the holder goes to them, for roles that watch who goes where. `cause` names the kind of death, so that other
abilities can tell one from another. The werewolves pick together because their step in the
plan's `night-order` has `acts: together`.

### Protect someone

This takes two parts. The role puts a mark on a player that lasts until dawn:

<!-- from: content/official/werewolf/roles/protector.yaml -->

```yaml
- ability:
    id: stand-guard
    trigger: { act: { window: night } }
    body:
      - pick: { var: player, from: { players: null }, visit: true }
      - mark: { on: { get: player }, kind: protected, until: dawn }
```

A rule in `rules/` says what the mark does, whoever put it there. This one belongs to the game, so it goes under `game-abilities`:

<!-- from: content/official/werewolf/rules/protection.yaml -->

```yaml
- ability:
    id: protection
    trigger:
      static:
        query: defence
        filter: { has: { on: { field: { of: arg, field: "0" } }, kind: protected } }
        value: { int: 1 }
```

### Survive one kind of attack

`intercept` steps in before something happens, and `cancel` stops it. This player can't be killed by one cause:

<!-- from: content/conformance/fenlight/roles/bog-oak.yaml -->

```yaml
- ability:
    id: deep-roots
    trigger:
      intercept:
        event: kill-attempt
        filter:
          and:
            - { cmp: [{ field: { of: event, field: cause } }, eq, { name: wisp }] }
            - { cmp: [{ field: { of: event, field: target } }, eq, me] }
    body:
      - cancel
```

### Stop what someone would do

An action that names its choice under `signature` can be stopped before anything comes of it. The role puts a mark on a player:

<!-- from: content/conformance/gaslight-row/roles/turnkey.yaml -->

```yaml
- ability:
    id: lock-in
    trigger: { act: { window: night } }
    signature:
      targets:
        - { var: player, from: { players: { cmp: [it, ne, me] } }, visit: true }
    body:
      - mark: { on: { get: player }, kind: locked-in, until: dawn }
```

A rule in `rules/` then cancels what a marked player does, with `intercept: { event: action-declared }`, where `me` in the event is who's acting.
It can also `rewrite` the event's `targets`, to send them to someone else. Nobody counts as visited until these rules have run, so an
action that was stopped visits nobody. `content/conformance/gaslight-row/rules/night.yaml` does both. Both work only on actions that have a
`signature`.

### A hidden death

<!-- from: content/conformance/fenlight/roles/mist-weaver.yaml -->

```yaml
- ability:
    id: smother
    trigger: { act: { window: night } }
    body:
      - pick: { var: target, from: { players: { cmp: [it, ne, me] } }, optional: true }
      - if:
          cond: { not: { cmp: [{ get: target }, eq, { lit: unit }] } }
          then:
            - kill: { target: { get: target }, cause: mist, hidden: true }
```

With `hidden: true` nobody is told, not even whoever died. With `optional: true` the holder can choose nobody, so the ability checks that
they chose someone.

## Limits and conditions

### Once a game

`options` holds the limits. `uses: 1` is once a game.

<!-- from: content/official/mafia/roles/vigilante.yaml -->

```yaml
- ability:
    id: rough-justice
    trigger: { act: { window: night } }
    options: { limit: { uses: 1 } }
    body:
      - pick: { var: player, from: { players: { cmp: [it, ne, me] } }, visit: true }
      - kill: { target: { get: player }, cause: vigilante }
```

### Act after dying

An ability stops when its holder dies. `dead-ok: true` keeps it going. This one waits for the holder to be told that they've died, and
marks them, and a second ability can then use the mark as its `guard`:

<!-- from: content/conformance/fenlight/roles/mudlark.yaml -->

```yaml
- ability:
    id: wake-in-the-mud
    trigger:
      event:
        event: death-told
        filter: { cmp: [{ field: { of: event, field: victim } }, eq, me] }
    options: { flags: { dead-ok: true } }
    body:
      - mark: { on: me, kind: mud-cry }
```

<!-- from: content/conformance/fenlight/roles/mudlark.yaml -->

```yaml
- ability:
    id: cry-from-the-mud
    trigger: { act: { window: day } }
    guard: { has: { on: me, kind: mud-cry } }
    options: { limit: { uses: 1 }, flags: { dead-ok: true } }
    body:
      - pick: { var: target, from: { players: { cmp: [it, ne, me] } } }
      - if:
          cond: { is: { of: { get: target }, facet: team, value: { name: mire }, lens: "true" } }
          then:
            - kill: { target: { get: target }, cause: mud-cry }
```

It offers the dead as well as the living, so the list of names tells the player nothing about a death they haven't heard of.

## Changing votes and wins

### Lose if you're voted out

<!-- from: content/conformance/fenlight/roles/fen-hermit.yaml -->

```yaml
- ability:
    id: hermits-curse
    trigger:
      event:
        event: death
        filter:
          and:
            - { cmp: [{ field: { of: event, field: victim } }, eq, me] }
            - { cmp: [{ field: { of: event, field: cause } }, eq, { name: execution }] }
    options: { flags: { dead-ok: true } }
    body:
      - win: { who: { of: [me] }, result: lose }
```

A vote's death is a `death` with the cause `execution`. `result: lose` hands the win to everyone else, and
`win: { who: { of: [{ name: keepers }] } }` gives it to a team.

### A vote that doesn't always count

<!-- from: content/conformance/fenlight/roles/hanger-on.yaml -->

```yaml
- ability:
    id: follow-the-patron
    trigger:
      static:
        query: vote-weight
        filter:
          and:
            - { cmp: [{ field: { of: arg, field: "0" } }, eq, me] }
            - not:
                qnt:
                  q: any
                  var: p
                  set: { players: { has: { on: it, kind: patron, owner: me } } }
                  test:
                    { cmp: [{ attr: { of: { get: p }, facet: vote-ballot } }, eq, { name: yes }] }
        value: { int: 0 }
```

`vote-weight` is how much a vote counts: `0` for nothing, `2` for double.

## Getting information wrong

### Make someone's ability fail

A mark of the kind `malfunction` makes a player's abilities do nothing, and what they learn may be false.

<!-- from: content/conformance/fenlight/roles/mire-brewer.yaml -->

```yaml
- ability:
    id: brew
    trigger: { act: { window: night } }
    body:
      - pick: { var: player, from: { players: null } }
      - mark: { on: { get: player }, kind: malfunction, until: dusk }
```

For a fact of your own, say what the wrong answers can be, in a file in `rules/`:

<!-- from: content/conformance/fenlight/rules/answers.yaml -->

```yaml
decls:
  falsifiers:
    bearing: { one-of: [{ name: clockwise }, { name: counter-clockwise }] }
    ahead: { one-of: [{ name: lantern }, { name: mire }, { name: neither }] }
```

## Leaving it to the Narrator

When no rule can settle something, `judge` shows the Narrator what the ability says and lets them carry it out. Its words, in your text
files, tell them what to do.

<!-- from: content/official/werewolf/roles/wise-woman.yaml -->

```yaml
- ability:
    id: one-true-answer
    trigger: { act: { window: night } }
    options: { limit: { uses: 1 } }
    body:
      - pick: { var: asking, from: { of: [{ name: ask }] } }
      - judge: { note: required }
```

A pack with a role like this needs a Narrator. The compiler won't let the rules run a setup that has one.

## Before you share it

- **Don't let the choices give something away.** A list that leaves out a player says something about them.
- **A mark needs an end.** `until: dawn` and `until: dusk` are the usual ones. Without it, a mark lasts all game.
- **Play it in a scenario,** and say what each player should and shouldn't see ([testing with scenarios](scenarios.md)).
- **Write your own names and words.** Rules can be shared by any game, but another game's names, text and art can't be used without
  a licence.
