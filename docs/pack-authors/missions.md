# Team missions

Four modules make games where a leader picks a team, everyone votes on it, and the team helps or harms in secret. Use the ones you need.
[ADR 0115](../adr/0115-team-missions.md) has the reasons behind them.

| Module          | What it does                                   | Leave its phase on                                    |
| --------------- | ---------------------------------------------- | ----------------------------------------------------- |
| `leader`        | Says who leads                                 | `leader-chosen`                                       |
| `proposals`     | The leader proposes a team and everyone votes  | `team-approved`, `team-rejected`, `proposals-failed`  |
| `contributions` | The team helps or harms, and the total is told | `contributions-passed`, `contributions-failed`        |
| `tracks`        | Counts what happened                           | `tracks-counted`, or an `end-check` in the same phase |

## A plan

```yaml
plan:
  start: setup
  phases:
    # … setup, which goes to lead
    - id: lead
      modules: [{ module: leader }]
      exits:
        - when: { event: { module: leader, name: leader-chosen } }
          then: { to: propose }
    - id: propose
      modules:
        - module: proposals
          settings:
            size:
              - { players: 5, rounds: [2, 3, 2, 3, 3] }
              - { players: 7, rounds: [2, 3, 3, 4, 4] }
            limit: 5
      exits:
        - when: { event: { module: proposals, name: team-approved } }
          then: { to: mission }
        - when: { event: { module: proposals, name: team-rejected } }
          then: { to: lead }
        - when: { event: { module: proposals, name: proposals-failed } }
          then: { to: count }
    - id: mission
      modules:
        - module: contributions
          settings: { may-harm: [wreckers] }
      exits:
        - when: { event: { module: contributions, name: contributions-passed } }
          then: { to: count }
        - when: { event: { module: contributions, name: contributions-failed } }
          then: { to: count }
    - id: count
      modules:
        - module: tracks
          settings:
            tracks:
              - track: passed
                counts: [{ module: contributions, event: contributions-passed }]
                steps: [3]
              - track: failed
                counts: [{ module: contributions, event: contributions-failed }]
                steps: [3]
              - track: stalled
                counts: [{ module: proposals, event: proposals-failed }]
                steps: [1]
        - module: end-check
          settings:
            rules:
              - { wins: wreckers, when: track-reaches, track: stalled, count: 1 }
              - { wins: keepers, when: track-reaches, track: passed, count: 3 }
              - { wins: wreckers, when: track-reaches, track: failed, count: 3 }
      exits:
        - when: { event: { module: end-check, name: team-won } }
          then: end
        - when: { event: { module: end-check, name: game-continues } }
          then: { to: lead }
```

## Sizes by players and round

`size` and `needed` take a whole number, or a row for each number of players with a number for each round. A row is for that many seats and up,
and the last number goes on for every round after it.

## `leader`

| Setting   | Values                                                                                            | Usual       |
| --------- | ------------------------------------------------------------------------------------------------- | ----------- |
| `first`   | `random`, `first-seat`                                                                            | `random`    |
| `next`    | `next-seat`; `stays`; `leader-chooses`, after which `next-seat` carries on from whose turn it was | `next-seat` |
| `seconds` | With `leader-chooses`: how long they have, before someone is picked at random                     | no limit    |

## `proposals`

| Setting        | Values                                                                             | Usual            |
| -------------- | ---------------------------------------------------------------------------------- | ---------------- |
| `size`         | How many are on the team. It has to be set                                         |                  |
| `leader-joins` | Whether leaders can pick themselves                                                | `true`           |
| `sits-out`     | Who can't be picked after last time: `nobody`, `last-team`, `last-team-and-leader` | `nobody`         |
| `needed`       | `more-than-half` or `at-least-half` of the players. Not voting is like voting no   | `more-than-half` |
| `ballots`      | `open` shows who voted how once every vote is in, `secret` only the totals         | `open`           |
| `limit`        | How many teams in a row can be turned down                                         | no limit         |
| `at-limit`     | `fail` publishes `proposals-failed`; `approve` sends the last team without a vote  | `fail`           |
| `seconds`      | How long the leader has, and then the vote. A team is picked at random if none is  | no limit         |

Abilities hear how it ends. `team-approved` and `team-rejected` say who the `leader` was and who was on the `team`, so an ability can mark them
or act on them:

```yaml
trigger: { event: { event: team-approved } }
body:
  - mark: { on: { field: { of: event, field: leader } }, kind: has-served }
```

## `contributions`

| Setting    | Values                                                                                            | Usual    |
| ---------- | ------------------------------------------------------------------------------------------------- | -------- |
| `who`      | `team`, the last one approved, or `everyone`                                                      | `team`   |
| `needed`   | How many have to harm for it to fail                                                              | `1`      |
| `may-harm` | The teams who can harm. It tells players their true team, so leave it out if they may not know it | anyone   |
| `reveal`   | `totals`, or `result` for only whether it failed                                                  | `totals` |
| `seconds`  | How long they have. Whoever hasn't answered counts as helping                                     | no limit |

Nobody but the Narrator is told who harmed until the game is over. Then the reveal says so, beside each player.

## `tracks`

Each entry in `tracks` has a `track` name, the events it `counts`, and optionally the events that put it back to nothing (`resets`) and the `steps`
that mean something. Word each one in your text as `track-passed`, `track-failed` and so on. Count only events everyone sees. Every screen says where each track
stands from the start of the game, such as "Missions passed: 1 of 3", and draws those of up to 12 steps.
`where` counts an event only when it says so, such as [one kind of card](cards.md#cards-that-move-a-track).

An ability can hear a track reach a step, to give a power or do something at once:

```yaml
trigger:
  event:
    event: track-reached
    filter: { cmp: [{ field: { of: event, field: track } }, eq, { name: failed }] }
```
