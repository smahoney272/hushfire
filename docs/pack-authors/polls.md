# Polls

The `polls` module asks a question that isn't about a player, and the count decides what happens. To choose a player, use a `vote`.
[ADR 0124](../adr/0124-polls.md) has the reasons behind it.

## A plan

```yaml
- id: crossroads
  modules:
    - module: polls
      settings:
        question: cross-the-river
        answers: [yes, no]
        passes: yes
        seconds: 60
  exits:
    - when: { event: { module: polls, name: poll-passed } }
      then: { to: river }
    - when: { event: { module: polls, name: poll-failed } }
      then: { to: night }
```

Word the question in your text as `question-cross-the-river`, as a whole sentence. `answer-yes` and `answer-no` already have words. Word any
other answer as `answer-<name>`.

## Settings

| Setting    | Values                                                                                        | Usual      |
| ---------- | --------------------------------------------------------------------------------------------- | ---------- |
| `question` | The question's name                                                                           | needed     |
| `answers`  | From two to eight names                                                                       | needed     |
| `passes`   | The answer that makes the poll pass                                                           | none       |
| `needed`   | `most`, for the answer given most often, or `more-than-half` of everyone asked                | `most`     |
| `who`      | `everyone`, `leader`, or `team`, the last one approved in [missions](missions.md)             | `everyone` |
| `ballots`  | `shown`, for everyone to see who answered what once it's counted, or `secret` for only counts | `shown`    |
| `seconds`  | How long they have. Whoever hasn't answered isn't counted for any answer                      | no limit   |

A game without a Narrator needs `seconds`.

## How it ends

| With `passes`                                                 | Without                                          |
| ------------------------------------------------------------- | ------------------------------------------------ |
| `poll-passed`, if that answer wins                            | `poll-decided`, with the `answer`                |
| `poll-failed`, if another wins, or none does because of a tie | `poll-undecided`, if there's a tie or not enough |

Give the plan an exit for both. An ability can hear any of them. This one acts when the table chooses to hide:

```yaml
trigger:
  event:
    event: poll-decided
    filter: { cmp: [{ field: { of: event, field: answer } }, eq, { name: hide }] }
```
