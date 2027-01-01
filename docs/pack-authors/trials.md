# Trials

The `trial` module puts whoever the vote chose on trial. They defend themselves, and then everyone else says guilty, innocent or abstains. More
guilty than innocent convicts them. [ADR 0121](../adr/0121-trials.md) has the reasons behind it.

## A plan

The vote only chooses who is tried, with `outcome: announce`:

```yaml
- id: day
  modules:
    - module: vote
      settings: { outcome: announce }
  exits:
    - when: { event: { module: vote, name: chosen } }
      then: { to: trial }
    - when: { event: { module: vote, name: none-chosen } }
      then: { to: night }
- id: trial
  modules:
    - module: trial
      settings: { defence: 30, seconds: 30, reveal: role }
  exits:
    - when: { event: { module: trial, name: convicted } }
      then: { to: dusk }
    - when: { event: { module: trial, name: acquitted } }
      then: { to: day }
    - when: { event: { module: trial, name: trial-dropped } }
      then: { to: dusk }
```

Going back to `day` starts its vote again, so everyone can nominate afresh. For one trial a day, send `acquitted` to `dusk` instead.

## Settings

| Setting   | Values                                                                                        | Usual     |
| --------- | --------------------------------------------------------------------------------------------- | --------- |
| `defence` | How many seconds the accused has to speak. They can finish early                              | no limit  |
| `seconds` | How many seconds everyone has to judge. Whoever hasn't by then abstains                       | no limit  |
| `ballots` | `shown`, for everyone to see who said what once it's counted, or `secret` for only the totals | `shown`   |
| `outcome` | `execute` puts a convicted player to death. `announce` only says so                           | `execute` |
| `reveal`  | What everyone is told about someone executed, such as `role`                                  | nothing   |

A game without a Narrator needs both `defence` and `seconds`.

## What abilities hear

| Event           | When                                            | Fields                                  |
| --------------- | ----------------------------------------------- | --------------------------------------- |
| `trial-opened`  | Someone is put on trial                         | `seat`                                  |
| `trial-counted` | The verdicts are counted                        | `seat`, `guilty`, `innocent`, `abstain` |
| `convicted`     | They're found guilty, just before the execution | `seat`                                  |
| `acquitted`     | They're let go                                  | `seat`                                  |

A conviction with `outcome: execute` is an execution, so abilities that stop or react to one do.
