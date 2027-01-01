# 0033. Seats join, leave and move mid-game

- Status: Accepted
- Date: 2026-12-19

## Context

Some games change who sits at the table after the start:

- a traveller sits down between two players and leaves before the end;
- a player drops out;
- an ability swaps two players' places.

Game-model's drop-in roles need the same thing, and so do substitutes and replacements.

Until now the seats were fixed at the start: the log's header says how many there are, and each
seat's number was also its place in the order. The log refers to seats by number
([ADR 0014](0014-seats-and-retention.md)), so a seat's number can't change once anything has
happened to it. The rules language already walks the table through the state's list of seats, in
table order, for rings and neighbours, but that list was always the numbers in order.

## Decision

- **A seat's number is who it is, and its place in the list is where it sits.** The state's
  `seats` list is the table going clockwise. It starts as the numbers in order, and every ring,
  neighbour and view of the table follows the list, never the numbers.
- **Three public core events change the table.** Everyone sees who sits where:
  - `seat-joined`: a new seat sits after a given seat, or first. It takes the next number no seat
    has had, so no number is ever used twice.
  - `seat-left`: a seat leaves the table. It keeps its number. It can't act, and the Narrator
    can't change it or tell it anything. A module may still finish what it was doing with it,
    such as a night step it was woken for: those events apply, and never seat it again.
  - `seat-moved`: a seat sits after another, or first. A swap is two moves.
- **Only the Narrator changes the table,** with three edits: `join`, `leave` and `move`. A
  module can't raise these events. A rule that seats someone, such as a traveller arriving, asks
  the Narrator, who then seats them.
- **Who sits in a seat stays outside the log.** As with every seat, rooms and the board link a
  new seat to a person or a name, and the log holds only its number.
- **Every seat the game has had is a viewer.** A seat that left keeps its own view of what it
  learned, and the screen checks cover it. The Narrator's section lists only the seats at the
  table. A correction compares what every seat was told, including seats that joined or left.

## Consequences

- A screen lists the table in the order the projection gives it, never by seat number. The web
  app's table views already do.
- The board and rooms need a name for a new seat, and a way for the Narrator to seat someone. The
  board does this next; rooms follow once the room join path is free to change.
- A newcomer's role and side are set as for anyone: by the Narrator, or by a setup's pool of
  drop-in roles, which is a pack format change of its own.
- Exile, a vote that removes a player without executing them, is a separate question: the vote's
  outcome ([voting.md choice 3](../design/voting.md#choice-3-votes-that-dont-execute)).

## Alternatives considered

- **Renumber the seats when one joins.** The numbers would stay in table order, but every event
  that names a later seat would point at the wrong player.
- **Keep the order as a fact in the truth layer.** No new events, but who sits where is public,
  and the truth layer is secret. Each change would also need an announcement beside it.
- **Start a new game with more seats.** The log would stay simple, but the game's history would
  be split in two.
