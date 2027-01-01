# The pack format

A pack is a folder, zipped to share. Installing it compiles it into one canonical form with a
fingerprint, which is what games use. Your source files are never changed, so keep them: comments
in them don't survive compiling.

```text
my-pack/
  pack.yaml            # what the pack is, and how its game flows
  roles/<role>.yaml    # one file per role, named by the role
  setups/<setup>.yaml  # one file per setup, named by the setup
  modifiers/<id>.yaml  # optional: rule changes people can add to a whole game
  rules/<any>.yaml     # optional: rules of the game itself, channels, states and declarations
  scripts/<name>.rhai  # optional: calculations abilities use, which an operator reads first
  i18n/<language>.ftl  # text, in Fluent; the base language is complete
  art/<image>          # icons and images: .svg (preferred), .png, .webp or .jpg
  README.md            # notes for people; Markdown files and LICENSE aren't compiled
```

Any data file can be `.yaml`, `.yml` or `.json`. Names of roles, setups, teams, phases and images
use lower-case letters, digits and single hyphens: `night-watch`, `small-circle`.

A zip can hold the files themselves or one folder with them in it. Links aren't allowed, and hidden
files such as `.DS_Store` are left out.

Each setup is a game people can start. Its id is the pack's and the setup's, so `small-circle` in the
pack `lantern-vigil` is `lantern-vigil-small-circle`, at most 64 characters. An id never changes once
people play the game, so settle both names before the first release
([ADR 0043](../adr/0043-the-games-come-from-the-packs.md)). To play a pack, see
[testing a game with scenarios](scenarios.md#running-scenarios).

## Writing YAML

Packs use a strict form of YAML, so a file means one thing only:

- **The field decides the type.** `country: NO` is the text `NO`. A yes-or-no field takes only
  `true` or `false`, and a number field only a whole number such as `300`. Quoting a value always
  makes it text, so `count: '3'` is an error.
- **No anchors, aliases or tags** (`&name`, `*name`, `!!str`). Write values out in full.
- **No repeated keys** in a map, and one document per file.
- **Unknown fields are errors,** so a misspelt field is caught instead of ignored.

Where a field is open, as module settings are, plain `true` and `false` are yes-or-no values,
plain whole numbers are numbers, `~` is nothing, and other text must be a name. Words people read
always go in the text files, never in data.

### Help from your editor

There's a [JSON Schema](https://json-schema.org) for each kind of file, in
[packages/engine/src/generated/schema](../../packages/engine/src/generated/schema): `pack`, `role`, `setup`, `rules` and
`modifier`. An editor that knows them suggests fields, explains each one and marks mistakes as you type. In VS Code, install the
YAML extension and start a file with a line saying where its schema is:

```yaml
# yaml-language-server: $schema=../../schema/role.schema.json
```

A schema covers one file at a time. Only the compiler checks one file against another, such as whether a role's team exists.

## `pack.yaml`

```yaml
id: lantern-vigil
version: 1.0.0 # semantic version
licence: CC-BY-4.0 # SPDX expression; required
provenance: original # or `adapted:` with title, author, url and licence; required
rating: everyone # everyone, teen or adult
content-tags: [death] # optional; see below
base-language: en # its file, i18n/en.ftl, must name everything
teams: [keepers, shades]
categories: [wardens, strays, shadows] # optional: finer groups that setups count roles in
dependencies: # optional: packs this one builds on
  base-game: "^1.2"
table: circle # optional: circle, row, cards or sides
plan:
  start: night
  phases:
    - id: night
      modules:
        - module: night-order
          settings: { first-night: true }
      exits:
        - when: { event: { module: night-order, name: dawn } }
          then: { to: day }
    - id: day
      modules:
        - module: vote
      exits:
        - when: { event: { module: vote, name: team-won } }
          then: end
        - when: { event: { module: vote, name: executed } }
          then: { to: night }
        - when: { deadline: day-timer }
          then: { to: night }
        - when: advance # the Narrator moves on by hand
          then: { interrupt: pause }
    - id: pause
      exits:
        - when: advance
          then: resume # back to the phase it interrupted
```

An adapted pack says where its content comes from:

```yaml
provenance:
  adapted:
    title: Night Games
    author: A. Writer
    url: https://example.org/night-games
    licence: CC-BY-SA-4.0
```

Content tags are `death`, `violence`, `horror`, `alcohol-and-drugs`, `strong-language`, `romance`
and `religion`. The ratings and tags are a draft until the safety design settles them.

**The plan is checked.** Every phase must be reachable from the start, every phase must be able
to reach the end, each exit's event must come from a module running in that phase, and `resume`
only works in a phase that's entered as an interruption. An exit can also wait for an event the
pack's abilities raise, in any phase, under the module name `abilities`.

### The table's shape

`table` says how the app draws the seats, and a setup can choose its own:

| Shape    | Good for                                                     |
| -------- | ------------------------------------------------------------ |
| `circle` | Games where who sits next to whom matters. This is the usual |
| `row`    | A line of players                                            |
| `cards`  | Games where seating doesn't matter                           |
| `sides`  | Team games. Seats go down one side and back up the other     |

It changes only how the table looks. Neighbours are the same in all of them, and players can always switch to a list.

### Timers

These modules wait for players. With the setting `seconds`, they go on without whoever hasn't acted when the time runs out
([ADR 0069](../adr/0069-timers-for-every-wait.md)):

| Module                                 | What is timed                                                              | When it runs out                                   |
| -------------------------------------- | -------------------------------------------------------------------------- | -------------------------------------------------- |
| `setup`                                | Reading roles, once they're shown                                          | Everyone counts as having read theirs              |
| `night-order`                          | Each slot of the night, all the same                                       | Whoever hasn't chosen takes their step's `default` |
| `vote`                                 | Each vote, or call to exile someone                                        | It's counted as it stands                          |
| `last-shot`                            | The last shot                                                              | It's passed up                                     |
| `leader`, `proposals`, `contributions` | [Team missions](missions.md)                                               | Each says there                                    |
| `bluffs`                               | Each answer in a turn of [claims and challenges](claims-and-challenges.md) | The turn passes, or it happens unanswered          |
| `cards`                                | Each time players pick [cards](cards.md) to put down                       | They're picked at random                           |
| `trial`                                | The defence, and then the judgement, in a [trial](trials.md)               | Everyone judges, and then it's counted             |
| `polls`                                | How long everyone has to answer a [poll](polls.md)                         | It's counted without them                          |

Without `seconds` they wait, for the players or for the Narrator to move on. A night with a timer can't have an ability
that asks another player something.

### What a night leaves to the Narrator

With a Narrator, `night-order` has two more settings ([ADR 0185](../adr/0185-preparing-the-night.md)). The Narrator can change both during a game:

- `planning: true` opens each night with a step to prepare it. The Narrator can answer what they'll be asked before anyone wakes, and is asked
  again if things change.
- `deaths` says how everyone learns who died in the night: `told` at dawn (the default), `checked` once the Narrator has looked, or `by-hand` whenever
  the Narrator says.

### Games without a Narrator

A pack can let the rules run its games ([ADR 0070](../adr/0070-games-without-a-narrator.md)):

```yaml
narrator: optional # needed (the default), optional or never
without-narrator: # optional: settings for games without one, by phase, then module
  setup:
    setup: { deal: random, review: false, seconds: 60 }
  night:
    night-order: { seconds: 30 }
  day:
    vote: { seconds: 90 }
```

The settings go over the plan's own, key by key. A setup can have both keys too: its `narrator` counts instead of the pack's, and
its settings go over the pack's.

Nobody can move such a game on by hand, so the compiler checks that it can't get stuck. Every phase needs a way out that's
sure to come: a `day-clock` deadline it leaves on, or a module with a timer (or `end-check`) and an exit for each way
that module can end. The deal can't be reviewed, the night can't ask the Narrator to choose, and no role in the setup can have
an ability that needs someone's judgement.

## Roles and setups

```yaml
# roles/watcher.yaml
team: keepers # from pack.yaml or a dependency
category: strays # optional: from pack.yaml or a dependency; the team by default
icon: watcher.svg # optional, from art/
abilities: [] # optional: see the pattern library
```

A role's icon is on the role sheet and the tokens to print, once an operator has installed the pack for everyone. A pack a space adds for itself is
played without its pictures ([ADR 0109](../adr/0109-pack-pictures.md)).

A role's abilities are written in the ability language. [The pattern library](patterns.md) has examples to start from.

**Categories** are what a setup's count tables count. Without any, each role counts in its team.
A role's category and its team are separate, so a stray can play for the shades.

**Count changes.** A role can change the counts while it's in play. It lists every change it
allows; nothing else is possible. With one, that change always applies. With several, the Narrator
picks one when reviewing the deal, or the seeded random source picks one in games without a
Narrator. Each change names categories (or teams, for roles counted by team) and must add up to
zero, so the player count still fits.

```yaml
# roles/shade.yaml
team: shades
category: shadows
adjusts:
  - { strays: 1, wardens: -1 } # one more stray, one fewer warden
  - { strays: -1, wardens: 1 } # or the other way round
```

If a role asks more of whoever plays it, such as a choice every night, add `complex: true`. Dealing at random then gives it less
often to someone who'd rather have something simple ([ADR 0082](../adr/0082-preferences-in-the-deal.md)). Nobody is told which
roles are marked.

```yaml
# setups/small-circle.yaml
players: { min: 5, max: 7 }
roles: [lamplighter, watcher, shade] # from roles/ or a dependency
settings: # optional, for the setup module
  counts: { shade: 1 }
```

A setup can add phases of its own to the pack's plan, for its games only, and list the rules its
games show ([ADR 0031](../adr/0031-setups-add-to-the-plan.md)):

```yaml
# setups/long-watch.yaml
players: { min: 5, max: 7 }
roles: [lamplighter, watcher, shade]
plan: # optional
  phases: # its own phases, written as in pack.yaml
    - id: vigil
      exits:
        - when: advance
          then: { to: night }
  exits: # exits added to the pack's phases, tried before the pack's own
    day:
      - when: { event: { module: vote, name: executed } }
        then: { to: vigil }
rules: [ring-the-bell] # optional: game abilities whose rules everyone in its games is shown
```

A setup can also set module settings on the pack's phases, for its games only
([ADR 0036](../adr/0036-setup-phase-settings.md)). Each key it gives replaces the pack's for that
module in that phase, and the rest stay the pack's:

```yaml
plan:
  settings: # by phase, then module
    night:
      night-order: { first-night: false }
```

A setup can replace a pack phase's exits, for its games only
([ADR 0038](../adr/0038-setups-replace-exits.md)). The phase then has exactly the setup's exits,
in its order, so any of the pack's it still wants are written again. A phase's exits are added to
or replaced, not both:

```yaml
plan:
  replace-exits: # by phase: these exits instead of the pack's own
    day:
      - when: { event: { module: vote, name: team-won } }
        then: end
      - when: { event: { module: vote, name: voting-ended } }
        then: { to: night }
```

Otherwise a setup can't change or remove anything in the pack's plan: it can't add a module to the
pack's phases or set settings for one the phase doesn't run, and its phases can't share a name
with the pack's. The plan each setup makes is checked as the pack's is. A game ability works
whether or not a setup lists it: the list says which rules players are shown.

A setup can also say which roles go together, with `constraints` in its `settings`:

```yaml
settings:
  constraints:
    - required: watcher # always in play
    - excludes: [shade, wayfarer] # never both
    - needs: { role: apprentice, needs: watcher } # the first only with the second
    - clashes: [lamplighter, watcher] # both can be in play, but they work badly together
```

A random deal keeps to all of them, except that it uses two roles that clash when nothing else fits.
A Narrator dealing by hand is warned and can go ahead. To say why two roles clash, write a message
called `clash-<one>-<other>`, with the roles in the order the setup has them:
`clash-lamplighter-watcher = The lamp gives away everything the Watcher would learn.` If it's a rule
that needs settling, write an interaction rule instead.

A setup can also keep a pool of **drop-in roles** for players who join after the start, such as
travellers ([ADR 0034](../adr/0034-drop-in-roles.md)). None is dealt at the start, so a drop-in
role can't also be in `roles`. The Narrator gives a newcomer one of them and chooses their team:

```yaml
# setups/long-watch.yaml
players: { min: 5, max: 7 }
roles: [lamplighter, watcher, shade]
drop-ins: [wayfarer] # optional: roles for players who join mid-game
```

A setup can also turn the pack's channels on or off, and limit how players talk in private
([ADR 0095](../adr/0095-limits-on-private-talk.md)). Players are told about the limits before the game starts:

```yaml
channels: { side-rooms: true }
private-talk:
  side-rooms-a-day: 2 # how many side room talks each player can go into in a day
  side-room-seconds: 300 # how long one can last
  not-while-voting: true # nobody talks in private while a vote is open
  narrator-reads: true # the Narrator reads side rooms and whispers. They can't otherwise
```

A setup can say where players' cameras are off in online games, whatever whoever leads the room chooses
([ADR 0183](../adr/0183-at-the-online-table.md)):

```yaml
cameras:
  not-in-square: true # no cameras at the table
  not-in-side-rooms: true # none in side rooms
  paused-for-private-talk: true # every camera pauses while the Narrator talks to a player in private
```

In a game without a Narrator, the seat of a player who's gone is offered to whoever waits after two minutes. A setup can say how many
([ADR 0179](../adr/0179-when-a-game-without-a-narrator-goes-wrong.md)):

```yaml
offers-seats-after: 5
```

A pack that builds on another can use its teams and roles, but can't define a role with the same
name: changing another pack's roles has to be an explicit, visible rule.

## Modifiers

A modifier is a rule change for a whole game, which people can add when they start one
([ADR 0080](../adr/0080-game-modifiers.md)). It changes settings of modules the game's phases already run:

```yaml
# modifiers/secret-ballots.yaml
setups: [small-circle] # optional: the setups it's for. Every one by default
excludes: [open-hands] # optional: modifiers it can't be played with. Naming one in either file is enough
settings: # by phase, then module
  voting:
    vote: { ballots: secret }
```

- Its settings go over the plan's, the setup's and those for games without a Narrator.
- Two modifiers that change the same setting have to exclude each other.
- Each is checked with every setup it's for, alone and with each modifier it can be played with. In a game that can go
  without a Narrator, a modifier can't take away what ends a phase.
- Its `modifier-<id>` message names it, and that message's `.help` says what it does, for players to read before they agree to it.

## Text channels

In an online game, players can talk in text channels. A pack that declares none has a square for the living by day, one for
the dead, and a private line between each player and the Narrator. It also has side rooms and whispers,
turned off to start with. To choose your own, declare all of them in any file in
`rules/`:

```yaml
decls:
  channels:
    square: { who: [everyone], write: [the-living], when: day }
    keepers: { who: [{ team: keepers }], write: [the-living], when: night }
    dead: { who: [the-dead, { role: medium }] }
    narrator: { who: [everyone], private: true }
```

| Field       | What it says                                                                                           |
| ----------- | ------------------------------------------------------------------------------------------------------ |
| `who`       | Who reads it: any of `everyone`, `the-living`, `the-dead`, `{ team: … }` and `{ role: … }`             |
| `write`     | Which of them can write. All of them by default                                                        |
| `when`      | When they can write: `always` (the default), `day`, `night` or `{ phases: [ … ] }`                     |
| `anonymous` | `true` if they don't see who wrote what                                                                |
| `private`   | `true` if each of them has a line of their own with the Narrator                                       |
| `members`   | More people, as a set in the ability language. It reads the truth, so check that it gives nothing away |

- The Narrator reads and writes in all of them but side rooms and whispers, and the app tells players so.
- Nobody is told about a channel they aren't in.
- `kind: side-rooms` makes a channel of rooms that players go off to in twos and threes. Everyone sees who's in which, and only
  those inside read what's said, not the Narrator. `who`, `write` and `when` say who can be in one now. They can't be `private` or
  `anonymous`.
- `kind: whispers` lets a player write to whoever sits next to them, and only those two read it, not the Narrator. `who`, `write`
  and `when` say who can whisper now. With `whispering: { past-others: true }`, a whisper goes past anyone who can't, such as a
  dead player, to the next who can. The table is told who is whispering to whom, unless `whispering: { unnoticed: true }`. They
  can't be `private` or `anonymous`.
- The living and the dead are who the table has been told are alive or dead.
- **A player is in a team's or role's channel only once they've been told they have it, and only if it's true.** If your pack lets
  someone wrongly believe they're on a team, or changes someone's team without telling them, don't give that team a
  channel: being left out of it would tell them.

## Player states

A state is something that stops a player doing something for a while, such as being silenced
([ADR 0081](../adr/0081-player-states.md)). Everyone at the table is told who is in one. A pack that declares none has two:
`silenced`, who can't write in channels, and `voteless`, who can't vote or nominate. To choose your own, declare all of them in
any file in `rules/`:

```yaml
decls:
  states:
    hoarse: { withholds: [write, nominate] }
    sheltered: { withholds: [be-nominated] }
    jailed: { withholds: [vote, abilities] }
```

`withholds` takes any of `write`, `vote`, `nominate`, `be-nominated`, `hear` and `abilities`. `hear` keeps everything other players say
and write from them, in online games, but for the Narrator. `abilities` stops everything the player's abilities do. They're still woken, so the night doesn't show the table which role they have. The Narrator can put a player in a state or take them
out. An ability does it by announcing the fact `state-<id>`:

```yaml
- tell:
    {
      to: { players: null },
      about: { get: target },
      fact: state-hoarse,
      value: { lit: { bool: true } },
      kind: public,
    }
```

Announce it again with `false` to lift it. Each state needs two messages: `state-hoarse`, which names it (its `.help` says what it
does), and `announced-state-hoarse`, for the story:

```ftl
state-hoarse = Hoarse
    .help = Can't write in the game's channels or nominate anyone.
announced-state-hoarse = { $state-hoarse ->
    [yes] { $seat } has lost their voice.
   *[no] { $seat } has their voice back.
}
```

## Wills and notes

In an online game, players can write something to be read once someone is dead
([ADR 0186](../adr/0186-wills-and-deafening.md)). A pack that doesn't say so has none. Declare it in any file in `rules/`:

```yaml
decls:
  wills:
    who: [everyone]
    notes: [{ team: syndicate }]
    forgeries: [{ role: forger }]
```

| Field       | What it says                                                                      |
| ----------- | --------------------------------------------------------------------------------- |
| `who`       | Who can keep a will, with the same words as a channel's `who`                     |
| `notes`     | Who can leave a note, which is read out with whoever they kill. Nobody by default |
| `forgeries` | Who can write a will to be found in place of another's. Nobody by default         |

What's found is read out in the first channel that `everyone` is in, once the table is told of the death. It doesn't say who wrote it.
Abilities change what's found with the markers `will-lost`, which leaves nothing, and `will-forged`, which puts what the ability's
owner wrote in its place. Let them last until the table is told: a marker that ends at dawn is gone before the deaths are.

```yaml
- mark: { on: { get: player }, kind: will-forged }
```

## Text and art

Text lives in [Fluent](https://projectfluent.org/) files, one per language. The base language must
have:

| Message         | For                                                                    |
| --------------- | ---------------------------------------------------------------------- |
| `pack-name`     | the pack's name, with how its games are played in `.help`, if you like |
| `team-<team>`   | each team's name                                                       |
| `category-<id>` | each category `pack.yaml` declares                                     |
| `role-<role>`   | each role's name                                                       |
| `setup-<setup>` | each setup's name                                                      |
| `modifier-<id>` | each modifier's name, with what it does in `.help`                     |
| `channel-<id>`  | each channel's name. `square`, `dead` and `narrator` have one already  |
| `rule-<rule>`   | each rule a setup lists, worded for players                            |
| `art-<image>`   | a description of each image, without `.svg`                            |

Other languages can be partial. The compiler reports how complete each one is, and anything
missing falls back to the base language.

## Errors

The compiler reports every problem at once, with the file, line and column, and suggests a fix
when a name looks misspelt:

```text
error: team `keeprs` isn't defined in pack.yaml or a dependency; did you mean `keepers`?
  --> roles/watcher.yaml:1:7
  |
1 | team: keeprs
  |       ^
```

Warnings, such as a team no role plays for or an image nothing uses, don't stop a pack compiling.

## Versions

Each release must say how much changed. A new version is refused if its number understates it:

- **Patch** (1.0.1): wording, translations, art and details. Nothing plays differently.
- **Minor** (1.1.0): new roles, teams, categories or setups, or changed setups, including the
  rules and drop-in roles they list.
- **Major** (2.0.0): a role plays differently (its team, category, count changes or abilities) or
  is removed, a category is removed, the flow changes, including a setup's own phases, exits or
  settings,
  or a setup or dependency is removed or changed.

Before 1.0.0 the second number counts as major and the third as minor. Games in progress keep the
version they started with.

## Limits

A pack holds at most 500 files and 8 MB. Each data or text file is at most 256 KB, and each image
at most 512 KB. Operators can change these on their own instance. [Scripts](scripts.md#limits) have limits of their own.
