# 0177. Choosing how long things are kept

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0014](0014-seats-and-retention.md) says that operators can change how long things are kept and spaces can shorten it. Operators could choose how long an unused room and the audit log are kept. Chat was always kept for 30 days, and how a game went for 90 days where anyone under 18 could be in it. A space could only turn looking back on its games off.

## Decision

- **Operators choose both numbers,** from 1 to 365 days, in the instance file: `[rooms] keep_chat_days` (30) and `keep_minors_games_days` (90). The first covers everything people write: chat, what's written during online games, direct messages, and what moderators and members write to each other. The app is told both, so what it says is what happens.
- **A space can keep things for less, never for more.** Whoever changes its settings chooses, for what's written in its rooms and between its members and moderators, and for how its games went. If the space asks for longer than the instance, the instance's number counts. Its groups go by the space's.
- **Direct messages between two members aren't the space's,** so its choice doesn't cover them.
- **Choosing less deletes what's older at once,** so the app asks again first. Choosing more brings nothing back. It's in the space's audit log with both numbers, and every member can see how long things are kept.
- **A game's summary stays:** what it was, when, who won and as what. That's each player's own record, which they can leave or stop keeping.
- **Chat that's too old isn't shown, even before it's deleted.** The server deletes what's too old once an hour, and when someone opens a room.
- **Reports aren't touched.** A report has its own copy of what it's about, and that goes with its case.
- **A new number for minors' games counts for games that end after it.** Each game is given its day when it ends, as people were told.

## Consequences

- Someone could shorten a space's time to get rid of what was said there. What was already reported is safe, and the change is on record. What nobody had reported is gone, as it would be by deleting the space.
- An operator who keeps chat for longer keeps more about people, and has to change their privacy notice.
- Words written in a game run in person are on its Narrator's device, which deletes them after 30 days whatever the server says.

## Alternatives considered

- **Letting a space keep things for longer.** The operator answers for what's on their server.
- **A time for each group.** Its members are the space's, and two numbers on one page are easier to know than one for each group.
- **Leaving what's already there until it's as old as was said.** Someone who shortens it wants it gone, and would think it was.
