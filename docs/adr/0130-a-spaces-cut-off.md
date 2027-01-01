# 0130. Each space says when it's late to give up a seat

- Status: Accepted
- Date: 2026-12-30

## Context

Giving up a seat in the last day before a listed game goes on someone's record ([ADR 0127](0127-reliability-record.md)).
[community.md section 5](../design/community.md#5-trust-and-reputation) has each space set that time, with a day as the usual. A pub's game fills an empty chair in an hour. A convention's can't.

## Decision

- **A space chooses 2, 6, 12, 24 or 48 hours,** and it's 24 until someone who can change its settings does. The space's log says so. There's no "never" and no week: one would make the record
  mean nothing for games there, and the other would catch people who gave fair notice.
- **A game keeps what it was listed with.** It's on the listing's page before anyone takes a seat, so nobody is held to a change they weren't told of.
- **Only giving up a seat changes.** Not coming counts as before, and people are still asked in the last day whether they're coming.
- **Someone given a seat that late isn't held to it,** nor in the last day whatever the space chose, unless they say afterwards that they're coming.

## Consequences

- The same number on two people's records can mean different things. Whoever reads them sees "late" and not how late.
- A space that shortens it sees nothing change until the games already listed are over.

## Alternatives considered

- **Any number of hours.** Someone would choose 500 to keep people from leaving.
- **Letting whoever lists a game choose.** People would have to look for it each time, and the design has it belong to the space.
