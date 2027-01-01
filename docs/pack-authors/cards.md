# Decks and hands

The `cards` module deals cards, and has players choose which ones to give up. [ADR 0118](../adr/0118-decks-and-hands.md) has the reasons
behind it. It does a list of steps in order, and waits only where somebody has a choice.

```yaml
- id: deal
  modules:
    - module: cards
      settings:
        steps:
          - fill: deck
            with: { steward: 3, thief: 3, guard: 3 }
          - deal: 2
  exits:
    - when: { event: { module: cards, name: cards-done } }
      then: { to: lead }
```

Word each card in your text as `card-steward`. The piles called `deck` and `discard` already have words. Word any others as `zone-<name>`.

## Steps

| Step                           | What it does                                                             | It can also have                                |
| ------------------------------ | ------------------------------------------------------------------------ | ----------------------------------------------- |
| `fill: deck`                   | Makes a shuffled pile, in place of what was there. It needs `with`       |                                                 |
| `deal: 2`                      | Gives each player that many from the top of the deck                     | `who`, `from`, `up-to`, `refill`                |
| `put: 1`                       | Each player picks that many cards from their hand to put down            | `who`, `to`, `shown`, `shuffle`                 |
| `hand-to: team`                | Gives one player's whole hand to another                                 | `who`, which it needs: whoever gives their hand |
| `turns: { turncoat: raiders }` | Whoever holds that card joins that team, and only they are told          |                                                 |
| `out: empty-handed`            | Whoever has no cards left is out. Abilities hear the cause as `no-cards` |                                                 |

| Setting   | Values                                                                                              | Usual      |
| --------- | --------------------------------------------------------------------------------------------------- | ---------- |
| `who`     | `everyone`, `leader`, `team` (the last one approved), or `{ marked: owes }`                         | `everyone` |
| `from`    | The pile to deal from                                                                               | `deck`     |
| `up-to`   | Whether to deal only as many as they're short of                                                    | `false`    |
| `refill`  | A pile to shuffle into the deck when it runs short                                                  | nothing    |
| `to`      | The pile to put cards on                                                                            | `discard`  |
| `shown`   | Whether everyone sees which cards were put down. Then abilities hear `card-played` (`seat`, `card`) | `false`    |
| `shuffle` | Whether to shuffle the pile afterwards, such as when cards go back in the deck                      | `false`    |

Beside `steps`, `seconds` is how long each choice has. Then the cards are picked at random. `kept-in` names another place to keep these cards,
apart from the hand.

## Losing a card of your choice

An ability says who owes a card by giving them a marker, and a later phase collects. This goes with
[claims and challenges](claims-and-challenges.md) proved from a hand, with `proof: { zone: hand }`:

```yaml
decls:
  markers:
    owes: { stacks: true } # so that someone can owe two
game-abilities:
  - ability:
      id: caught-out
      trigger: { event: { event: challenge-lost } }
      body:
        - mark: { on: { field: { of: event, field: seat } }, kind: owes }
```

```yaml
- id: pay
  modules:
    - module: cards
      settings:
        steps:
          - { put: 1, who: { marked: owes }, shown: true }
          - out: empty-handed
```

## Swapping a card that was shown

A player who proves a claim has shown everyone that card, so many games let them swap it. An ability puts it back in the deck, and a marker says
who's owed a new one:

```yaml
- ability:
    id: swap-the-card
    trigger: { event: { event: claim-proved } }
    body:
      - move:
          items: { of: [{ field: { of: event, field: claim } }] }
          from: { zone: hand, owner: { field: { of: event, field: by } } }
          to: { zone: deck }
          shuffle: true
      - mark: { on: { field: { of: event, field: by } }, kind: owed-a-card }
```

Then the phase that collects cards starts with `{ deal: 1, who: { marked: owed-a-card } }`. The pack in `content/conformance/velvet-court` does this.

## Loyalty dealt in stages

Some games deal loyalty at the start and again later, so that a player who began loyal can find out they aren't. Use the module in each phase that
deals, with the cards kept apart from the hand:

```yaml
- id: sleepers-wake
  modules:
    - module: cards
      settings:
        kept-in: loyalty
        steps:
          - { deal: 1, from: loyalties }
          - turns: { turncoat: raiders }
```

The table is told that cards were dealt, and not who changed sides. Players are told their loyalty cards by the name you keep them in, so word it as
`told-own-loyalty = Your loyalty: { $loyalty }`, and word each card as `loyalty-turncoat`. A side stays changed if the card is taken
away later. [ADR 0120](../adr/0120-staged-dealing.md) has the reasons.

## Cards that move a track

A [track](missions.md) can count one kind of card, once it's put down for all to see:

```yaml
- track: locks
  counts:
    - { module: cards, event: card-played, where: { card: lock } }
```

## What players learn

- Each player knows their own hand, and is told it again whenever it changes.
- Everyone sees how many cards each player has.
- Nobody is told which cards were put down unseen, or who has picked until everyone has.
- When an ability moves cards, their owner is told when this module next runs.
