# Scores over several rounds

The `scores` module gives players points after each round, and says who won the match. [ADR 0122](../adr/0122-scores-over-several-rounds.md) has
the reasons behind it.

## A plan

Where a one-round game would end, go to a phase with `scores`:

```yaml
- id: dusk
  modules:
    - module: end-check
      settings:
        rules:
          - { wins: wardens, when: none-left, of: smugglers }
          - { wins: smugglers, when: at-least-half }
  exits:
    - when: { event: { module: end-check, name: team-won } }
      then: { to: scores }
    - when: { event: { module: end-check, name: game-continues } }
      then: { to: day }
- id: scores
  modules:
    - module: scores
      settings:
        points: [{ to: winners, gives: 1 }]
        rounds: 3
  exits:
    - when: { event: { module: scores, name: match-won } }
      then: end
    - when: { event: { module: scores, name: next-round } }
      then: { to: deal }
```

Everyone who's out comes back in for the next round.

## New sides each round

Roles are dealt once a game, so the next round can't go back to `setup`. Give everyone the same role, and deal their sides as
[cards](cards.md#loyalty-dealt-in-stages) at the start of each round:

```yaml
- id: deal
  modules:
    - module: cards
      settings:
        kept-in: side
        seconds: 30
        steps:
          - { put: 1, who: everyone } # last round's card
          - fill: deck
            with: { warden: 4, smuggler: 1 }
          - deal: 1
          - turns: { warden: wardens, smuggler: smugglers }
```

Name every card in `turns`, so that a player who was a smuggler last round goes back to the wardens. Leave out `reveal: team` where players are
put out, because the table would go on seeing last round's side.

## Settings

It needs `points`, and `target`, `rounds` or both.

| Setting  | Values                                                           |
| -------- | ---------------------------------------------------------------- |
| `points` | A list of who gets points, how many and what for                 |
| `target` | The match is won once someone has this many                      |
| `rounds` | The match is won after this many rounds, by whoever has the most |

A tie is shared. Each entry in `points` has:

- `to`: who gets them.
  - `winners`: everyone on a team that an end check says won.
  - `everyone`, or `living` for whoever is shown alive when the points are given.
  - `leader`: whoever [leads](missions.md) then.
  - `{ team: smugglers }`: everyone on that team.
  - `{ seat-in: seat }`: whoever the event names in that field.
- `gives` or `takes`: how many points.
- `on`: the events they're for, written as a [track](missions.md)'s `counts` are. `winners` doesn't need it.

This takes a point from a player who was tried and let go:

```yaml
- to: { seat-in: seat }
  takes: 1
  on: [{ module: trial, event: acquitted }]
```

Points are public. Points for a team tell everyone who was on it, and points for an event tell everyone that it happened.

## What carries over

Markers, tracks, coins and cards stay from round to round unless your pack clears them. A track starts again with
`resets: [{ module: scores, event: round-scored }]`. In [missions](missions.md), sizes that depend on the round count every mission of the match.

An ability can hear `round-scored`, with its `round`, before anyone comes back in.
