# Claims and challenges

The `bluffs` module runs a turn where a player acts by claiming a role or card. Others can challenge the claim, or block the action with a
claim of their own. [ADR 0117](../adr/0117-claims-and-challenges.md) has the reasons behind it.

1. The player picks an action, and who it's aimed at if it needs someone.
2. If it claims something, anyone else can challenge that. If the claim was true, the challenger loses and the action goes on. If it was false,
   the player loses and the action is stopped.
3. If it can be blocked, its target or anyone can block it by claiming something.
4. Anyone else can challenge the block. If the block holds, the action is stopped.

## A plan

The [`leader`](missions.md#leader) module says whose turn it is.

```yaml
- id: lead
  modules: [{ module: leader }]
  exits:
    - when: { event: { module: leader, name: leader-chosen } }
      then: { to: turn }
- id: turn
  modules:
    - module: bluffs
      settings:
        actions:
          - action: wait
          - action: tax
            claims: steward
          - action: rob
            claims: thief
            target: true
            blocked-by: [thief, guard]
  exits:
    - when: { event: { module: bluffs, name: action-stood } }
      then: { to: count }
    - when: { event: { module: bluffs, name: action-stopped } }
      then: { to: count }
    - when: { event: { module: bluffs, name: turn-passed } }
      then: { to: count }
```

`count` can be an [`end-check`](missions.md#a-plan) that goes back to `lead`.

## Settings

| Setting   | Values                                                                                               | Usual    |
| --------- | ---------------------------------------------------------------------------------------------------- | -------- |
| `actions` | What a player can do. It has to be set                                                               |          |
| `proof`   | What makes a claim true: `role`, the player's true role, or `{ zone: hand }`, a card they have there | `role`   |
| `coins`   | `{ start: 2 }`, for a [game with coins](#coins)                                                      | no coins |
| `seconds` | How long each answer has. Then the turn passes, or whoever hasn't answered lets it happen            | no limit |

Each action has:

| Setting      | Values                                                       | Usual                                   |
| ------------ | ------------------------------------------------------------ | --------------------------------------- |
| `action`     | Its name. It has to be set                                   |                                         |
| `claims`     | The role or card it claims. Without it, nobody can challenge | nothing                                 |
| `target`     | Whether it's aimed at another player                         | `false`                                 |
| `blocked-by` | What can be claimed to block it                              | it can't be blocked                     |
| `who-blocks` | `target` or `anyone`                                         | the target if there is one, or `anyone` |

Word each action in your text as `action-tax`, and each claim as `claim-steward`.

## Coins

For a game with coins, say how many each player starts with, and what each action does with them:

```yaml
coins: { start: 2 }
actions:
  - { action: beg, gains: 1 }
  - { action: tax, claims: steward, gains: 3 }
  - { action: rob, claims: thief, target: true, takes: 2, blocked-by: [thief, guard] }
  - { action: oust, target: true, costs: 7, forced-at: 10 }
```

| Setting     | What it does                                                                   |
| ----------- | ------------------------------------------------------------------------------ |
| `costs`     | It's paid at once, and given back only if the claim is caught as false         |
| `gains`     | Coins the player gets if the action goes ahead                                 |
| `takes`     | Coins they take from the target if it goes ahead, or as many as the target has |
| `forced-at` | With this many coins, the player can do nothing else                           |

Nobody is offered an action they can't pay for. Everyone sees how many coins each player has. A role's abilities can read its player's coins as
`{ var: { name: coins, scope: player } }`. One that hears `action-stood` reads them as they were before the action's coins came in. [ADR 0119](../adr/0119-coins.md) has the reasons behind this.

## Making it matter

The module says what happened. Your abilities do the rest, by hearing these events:

| Event             | When                                 | Fields                            |
| ----------------- | ------------------------------------ | --------------------------------- |
| `action-stood`    | The action goes ahead                | `by`, `action`, `target`, `claim` |
| `action-stopped`  | It doesn't                           | `by`, `action`, `target`, `claim` |
| `challenge-lost`  | Someone lost a challenge, either way | `seat`                            |
| `claim-proved`    | A challenged claim was true          | `by`, `challenger`, `claim`       |
| `claim-disproved` | A challenged claim was false         | `by`, `challenger`, `claim`       |

To make them lose a card of their choice instead, see [decks and hands](cards.md#losing-a-card-of-your-choice). This puts whoever loses a
challenge out of the game:

```yaml
game-abilities:
  - ability:
      id: caught-out
      trigger: { event: { event: challenge-lost } }
      body:
        - kill: { target: { field: { of: event, field: seat } } }
```

## What players learn

- Nobody is told whether a claim was true unless it's challenged.
- Nobody is told who has let something pass until everyone has.
- A challenge goes by the player's true role. If they may be wrong about it, losing a challenge tells them.
