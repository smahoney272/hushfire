# Testing a game with scenarios

A scenario is a short file that plays part of a game and says what each person should, and
shouldn't, see. Scenarios sit beside the game they test, and you can write and run them without
knowing Rust.

```yaml
name: accusing the holder announces it and ends the game
game: toy
seats:
  Ana:
  Theo: holds the token
  Kofi:
steps:
  - do: Ana accuses Kofi
    expect:
      everyone:
        sees: [Ana accused Kofi, the search is on]
        not-sees: [the token was found]
  - Kofi accuses Theo
expect:
  everyone: [the token was found on Theo, the game is over]
  Ana: { not-sees: [whether Ana holds the token] }
```

This one plays the toy game the engine is tested with: one seat secretly holds a token and the
others try to find it. Its scenarios are in `crates/hushfire-scenario/games/toy/scenarios/`. For a
whole game, see Folk Werewolf's in `crates/hushfire-scenario/games/werewolf/scenarios/`.

## Running scenarios

```sh
cargo run -p hushfire-scenario -- path/to/scenarios/
```

Give files or folders. A folder runs every `.yaml` file in it except `vocabulary.yaml`. Each
scenario gets a line saying whether it passed and, if not, where and why:

```text
ok    games/toy/scenarios/refusals.yaml: the search refuses accusations that make no sense (seed 8, 4 actions, 8 checks)
FAIL  my-scenario.yaml: live play, step 2: Ana sees "Theo holds the token", which they must not
```

The built-in games' scenarios also run in CI with `cargo test`.

To test a pack of your own, or a change to a built-in one, name its folder or zip with `--pack`:

```sh
cargo run -p hushfire-scenario -- --pack my-pack/ my-pack-tests/
```

The pack is read and compiled as it is now, and its mistakes are reported with the file and line.
Each of its setups is a game called `<pack>-<setup>`, so the setup `vigil` of the pack `lantern` is
`game: lantern-vigil`. A pack with a built-in one's identifier takes its place. Its scenarios use the
[vocabulary](#a-games-vocabulary) in `vocabulary.yaml` beside them, or in the folder above. Keep both
outside the pack's own folder, which holds only the pack's files.

## How a scenario is checked

The runner plays every scenario three ways, and all three must agree:

1. **Live.** The game is dealt and each action is played in order. After every step, each
   person's view is checked against what the step expects.
2. **Rebuilt from the log.** The game's log is saved and loaded, and the game is rebuilt from it
   at every step. Everyone's view must be exactly what it was in live play.
3. **Inputs re-run.** Every action in the saved log is run again, and must give exactly the
   outcomes that were recorded.

So a scenario tests your rules, and also that a game survives a restart and gives the same
results every time it's run.

## The file

| Field    | Needed | What it is                                                              |
| -------- | ------ | ----------------------------------------------------------------------- |
| `name`   | yes    | What the scenario shows, as a sentence.                                 |
| `game`   | yes    | The game to play, such as `toy`.                                        |
| `seats`  | yes    | Who sits at the table, in order, and their setup.                       |
| `seed`   | no     | The seed to deal with. Usually left out: see [setup](#seats-and-setup). |
| `steps`  | no     | What happens, in order.                                                 |
| `expect` | no     | What each person should and shouldn't see at the end.                   |

A misspelt field is an error, so a typo can't make a check silently disappear.

### Seats and setup

Seats are listed in table order, as a list (`seats: [Ana, Theo, Kofi]`) or as a map from each
seat to what must be true of it once the game starts. Setup phrases are read with the seat's
name in front, so `Theo: holds the token` means "Theo holds the token". Give a list for several.

A seat's name is one word that starts with a capital letter, such as `Ana`, `Mary-Jo` or `Zoë`.
`Narrator` and `Host` are taken. Names stay in the scenario: the game itself only ever sees seat
numbers.

The game deals with a seed. Without a `seed` field, the runner tries seeds from 0 and uses the
first that deals your setup, so the same file always plays the same way. If none of the first
1024 seeds does, the scenario fails. With a `seed` field, that seed must deal the setup.

### Steps

Each step is one of these:

```yaml
steps:
  - Ana accuses Kofi # one action, which must be accepted
  - do: [Ana accuses Kofi, Kofi accuses Theo] # several actions
    expect: { Ana: [Ana accused Kofi] } # checked after the step
  - refused: Theo accuses Theo # an action that must be refused
    because: bad-target # optionally, the reason it must be refused for
  - expect: { everyone: [the search is on] } # only a check
```

An action that's refused when it should be accepted fails the scenario, and so does one that's
accepted when it should be refused.

Actions are numbered from 1 in the order they're written, refused ones included. A Narrator's
correction names one: `Narrator rewinds to action 2` replaces action 2 and everything after it,
and the actions that follow are played in their place.

Someone can join mid-game. `Narrator seats Zed after Ana` seats them with the next seat number,
and from then on `Zed` is a seat like any other: in phrases, and as a viewer in expectations,
`everyone` included. Before that, the scenario doesn't know the name. A newcomer's name can't be
one the scenario already uses. A scenario can't follow a seating that's refused or rewound, so it
fails if one is.

`Narrator gives Zed the drop-in role drifter on team seekers` does what the Narrator's board does
for a drop-in role ([ADR 0034](../adr/0034-drop-in-roles.md)). Zed's `role` and `team` become
true, Zed is told both, and the whole table is told Zed's `drop-in-role`. Their team stays secret,
so check that with `not-sees`.

The reasons a game refuses anything are `not-started`, `already-started`, `ended`,
`module-not-running` (that part of the game isn't running now), `not-allowed`, `no-such-exit`
(the phase can't end that way), `no-such-deadline` (a timer fired that no exit waits for and no
running part of the game has set) and `log-refused`. Each game adds its own, such as `bad-target`.

### Expectations

`expect`, at the end or in a step, maps each viewer to what they must see:

```yaml
expect:
  everyone: [the game is over] # every seat and the public view
  Theo: [Theo holds the token] # one seat
  public: { not-sees: [whether Theo holds the token] } # spectators
  Narrator: [Ana doesn't hold the token] # the whole truth
  Ana:
    sees: [the search is on]
    not-sees: [whether Theo holds the token]
```

A list is what they must see. A map has `sees` and `not-sees`. **Say what people must not see
as well as what they must.** A `not-sees` check is how a scenario catches a leak of hidden
information.

A seat or the public sees the current phase, what was announced, what they were told privately,
and the events they're allowed to see. The Narrator sees the truth and every event.

## Phrases

Steps and expectations are written in phrases. Every game understands **core syntax**, and adds
its own readable phrases in a vocabulary.

### Core syntax

| Action                                                        | Means                                        |
| ------------------------------------------------------------- | -------------------------------------------- |
| `Ana: token-search accuse Kofi`                               | a command, from a seat, `Narrator` or `Host` |
| `Narrator advances`                                           | the Narrator ends the current phase by hand  |
| `Host advances`                                               | the host ends the current phase by hand      |
| `timer search-timer fires`                                    | a deadline passes                            |
| `Narrator rewinds to action 2`                                | action 2 and everything after it is replaced |
| `Narrator seats Zed after Ana`                                | someone new sits after Ana, called Zed       |
| `Narrator seats Zed first`                                    | someone new sits first, called Zed           |
| `Narrator gives Zed the drop-in role drifter on team seekers` | Zed gets a drop-in role                      |

| Statement                                  | True when the viewer sees                           |
| ------------------------------------------ | --------------------------------------------------- |
| `phase is search`                          | the game in that phase                              |
| `game has ended`                           | the game over                                       |
| `Theo holds-token is true`                 | that fact about Theo, with that value               |
| `Theo holds-token`                         | that fact about Theo, with any value                |
| `game round is 2`                          | a fact about the game as a whole                    |
| `token-search: accused`                    | that event, with any details                        |
| `token-search: token-found Theo`           | that event, with exactly those details              |
| `token-search: accused by Ana target Kofi` | that event, with these details as `key value` pairs |

How a word is read depends on how it's written: a capitalised word is a seat, `true` and `false`
are yes and no, a whole number is a number, `text:` and a number, such as `text:1`, is something
someone wrote, and anything else is a name such as `wolf` or `search-timer`. Written words are kept
outside the game's log, which names them only by number, so that's all a scenario gives. Words joined by `+`, such as `Ana+Kofi`, are a list, and `Ana+` is a list of one.

### A game's vocabulary

A vocabulary turns readable phrases into core syntax. The toy game's is
`crates/hushfire-scenario/games/toy/vocabulary.yaml`:

```yaml
actions:
  "{by} accuses {target}": "{by}: token-search accuse {target}"
  "the search timer runs out": "timer search-timer fires"
statements:
  "{seat} holds the token": "{seat} holds-token is true"
  "whether {seat} holds the token": "{seat} holds-token"
  "the game is over": "game has ended"
```

A `{placeholder}` stands for one word, and every other word must match exactly. A phrase and
its meaning must use the same placeholders. If a phrase in a scenario matches two vocabulary
entries, the scenario fails and names both, so the order of entries never matters. Anything that
matches no entry is read as core syntax.

## Every game needs

- At least one scenario for every role, every rule about how abilities interact, and every
  pattern the game uses ([testing.md](../design/testing.md#scenario-files)).
- `not-sees` checks wherever hidden information is involved.
